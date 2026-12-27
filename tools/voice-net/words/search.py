"""Searches the numbers of the consonants' table: every consonant by a small CMA of its own, all tried in one singing.

    search.py OUT --voice PLAIN.pt --performer RUN --shared SHARED --ipa ipa.toml --sung sung.npz --women women.npz [--seed 1] [--rounds 60]

The score is `near.py`'s distance to the sung takes, between vowels and at a word's end alike, and a price for leaving
the table's numbers, by the square of the way. How long a consonant is is neither searched nor counted: that is read off the takes. ɹ and j are not here either.
OUT.json: each consonant's row before and after, and its distance on the songs it was tuned on and on others.
"""
import argparse, collections, copy, json, multiprocessing, sys, time
from pathlib import Path
import numpy as np
import torch
HERE = Path(__file__).resolve().parent
# Both halves of the voice net have a `measure`: colour's is the curves' one, words' the singer's.
sys.path.insert(1, str(HERE.parent / "curves"))
from colour import study
del sys.modules["measure"]
sys.path.insert(1, str(HERE.parent / "singer"))
import lean, mouth, signs, words
from cma import Cma, fold
from near import Sung

TUNE = [("ɑ", "E4"), ("o", "A4"), ("i", "D5")]
OTHER = [("ɛ", "A4"), ("i", "E4"), ("o", "D5"), ("u", "A4")]
PRICE = 0.3  # for every number at the end of its way
NEVER_LAST = "h w".split()
# Which numbers of a row move, and how far either way: a factor (x) or a sum (+).
HISS = {("noise", 0): ("x", 1.25), ("noise", 2): ("+", 12), ("noise", 3): ("x", 1.8)}
TIMES = {("into",): ("x", 2.0), ("out",): ("x", 2.0), ("shut",): ("x", 2.0)}
PLACES = {("mouth", k, 0): ("x", 1.18) for k in range(3)}
LOSSES = {("mouth", k, 2): ("+", 12) for k in range(5)}
BURST = {("burst",): ("x", 2.0)}
MOVES = {
    **{p: HISS | TIMES for p in "s ʃ f θ".split()},
    **{p: HISS | TIMES | LOSSES for p in "z v ð".split()},
    **{p: HISS | BURST | TIMES for p in "p t k".split()},
    **{p: HISS | BURST | TIMES | {("mouth", 0, 2): ("+", 12)} for p in "b d ɡ".split()},
    **{p: PLACES | LOSSES | TIMES for p in "l w".split()},
    **{p: PLACES | LOSSES | TIMES | {("nose", 1): ("+", 10)} for p in "m n ŋ".split()},
    "h": {("breath", 0): ("+", 12), ("breath", 1): ("+", 0.4)} | TIMES,
}


def moved(row, moves, at):
    """`row` with its numbers so far on their ways, -1 to 1."""
    row = copy.deepcopy(row)
    for (path, (how, far)), x in zip(moves.items(), at):
        *way, last = path
        place = row
        for k in way:
            place = place[k]
        old = place[last]
        place[last] = float(old * far**x if how == "x" else old + far * x)
    if "breath" in row:
        row["breath"][1] = min(max(row["breath"][1], 0.0), 1.0)
    return row


class Songs:
    """The songs with all that stays the same worked out, to be sung again and again with other rows."""

    def __init__(self, name, ask, singer, net, table, where):
        self.name = name
        lines = ["tempo 72"]
        for vowel, note in where:
            for p in MOVES:
                end = "" if p in NEVER_LAST else p
                lines.append(f"{note}:1={vowel} {note}:1={p}{vowel}{end} z:.5")
        self.breaths, self.usual = [], {p: s["consonant"] for p, s in table.signs.items() if "consonant" in s}
        for k, laid in enumerate(signs.lay(signs.read("\n".join(lines)), table)):
            begin, *given = words.curves(laid, net, ask.who, "vibrato", 1 + k)
            self.breaths.append((laid, begin, {k: v.cpu() for k, v in singer.numbers(*given).items()}))
        self.short = singer.short

    def jobs(self, rows, seed):
        rows = self.usual | rows
        return [(self.name, k, {h.ipa: rows[h.ipa] for h in laid.held}, 1000 * seed + k) for k, (laid, _, _) in enumerate(self.breaths)]


def sing(job):
    """One breath with other rows, in a process of its own: [((consonant, where), features)]."""
    name, k, rows, seed = job
    laid, begin, p = SONGS[name].breaths[k]
    for h in laid.held:
        h.row = rows[h.ipa]
    with torch.no_grad():
        x = mouth.render(p, laid, begin, words.RATE, words.HOP, short=SONGS[name].short, usual=words.BESIDE, seed=seed)
    x = np.pad(x.numpy().astype(float), (0, words.RATE))
    out = []
    for h in laid.held:
        a, b = h.at - begin, h.to - begin
        if h.final and h.ipa in "bdɡptk":
            b += 0.06  # as in colour.py
        key = next(n[2] for n in reversed(laid.notes) if n[0] <= h.at or n is laid.notes[0])
        out.append(((h.ipa, "final" if h.final else "inside"), (study(x, a - 0.3, a, b, None if h.final else b + 0.3), key)))
    return out


def all_heard(pool, asked):
    """For each of `asked` (songs, rows, seed): {(consonant, where): [features]}."""
    jobs = [songs.jobs(rows, seed) for songs, rows, seed in asked]
    done = iter(pool.map(sing, [j for each in jobs for j in each], chunksize=4))
    out = []
    for each in jobs:
        found = collections.defaultdict(list)
        for _ in each:
            for what, x in next(done):
                found[what].append(x)
        out.append(found)
    return out


SONGS = {}


def scores(sung, heard):
    """{consonant: distance}, both places alike."""
    out = collections.defaultdict(list)
    for (p, where), xs in heard.items():
        if p in sung[where].rows:
            out[p].append(np.mean([sung[where].far(p, x, key, length=False) for x, key in xs]))
    return {p: float(np.mean(v)) for p, v in out.items()}


def main():
    lean.on()
    ask = argparse.ArgumentParser()
    ask.add_argument("out", type=Path)
    for name in ("voice", "performer", "shared", "ipa", "sung", "women"):
        ask.add_argument(f"--{name}", required=True)
    ask.add_argument("--trial")
    ask.add_argument("--who", default=words.SOPRANOS), ask.add_argument("--seed", type=int, default=1), ask.add_argument("--rounds", type=int, default=60)
    ask.add_argument("--memory", type=float, default=2.0), ask.add_argument("--threads", type=int, default=12), ask.add_argument("--crowd", type=int, default=12)
    ask = ask.parse_args()
    torch.cuda.set_per_process_memory_fraction(ask.memory / 16)
    sung = {w: Sung(ask.sung, w, women=ask.women) for w in ("inside", "final")}
    held = {w: Sung(ask.sung, w, True, ask.women) for w in ("inside", "final")}
    for name, by in (("taught by", sung), ("judged by", held)):
        print(name, *(f"{w}: " + ", ".join(f"{p} {who}" for p, who in s.whose.items() if p in MOVES) for w, s in by.items()), sep="\n  ")
    for p in [p for p in MOVES if not any(p in s.rows for s in sung.values())]:
        print("no reference:", p)
        del MOVES[p]
    table = signs.Table(ask.ipa, ask.trial)
    singer = words.Singer(ask.voice, ask.shared, ask.who)
    net = words.open_net(ask.performer, len(words.knows(np.array([[0, 50, 60.0]]), 50, "ah", "vibrato")[0][0]), "cpu")
    for name, where in (("tune", TUNE), ("other", OTHER)):
        SONGS[name] = Songs(name, ask, singer, net, table, where)
    tune, other = SONGS["tune"], SONGS["other"]
    rows = {p: table.signs[p]["consonant"] for p in MOVES}
    torch.set_num_threads(1)
    pool = multiprocessing.get_context("fork").Pool(ask.threads)
    begin = time.time()
    all_heard(pool, [(tune, rows, 1)])
    print(f"one singing: {time.time() - begin:.1f} s", flush=True)

    def judged(rows):
        heard = all_heard(pool, [(songs, rows, s) for songs in (tune, other) for s in (1, 2)])
        def far(which, by):
            each = [scores(by, h) for h in which]
            return {p: float(np.mean([e.get(p, np.nan) for e in each])) for p in MOVES}
        return {"tuned": far(heard[:2], sung), "other songs": far(heard[2:], sung), "other songs and words": far(heard[2:], held)}

    before = judged(rows)
    dice = np.random.default_rng(ask.seed)
    each = {p: Cma(np.zeros(len(m)), 0.3, ask.crowd, dice) for p, m in MOVES.items()}
    log = [{"round": 0, **{p: before["tuned"][p] for p in MOVES}}]
    for round_ in range(1, ask.rounds + 1):
        tried = {p: c.ask() for p, c in each.items()}
        rows_ = [{p: moved(rows[p], MOVES[p], fold(tried[p][k])) for p in MOVES} for k in range(ask.crowd)]
        far = [scores(sung, h) for h in all_heard(pool, [(tune, r, 100 * ask.seed + round_) for r in rows_])]
        found = {p: [far[k][p] + PRICE * np.mean(tried[p][k] ** 2) for k in range(ask.crowd)] for p in MOVES}
        for p, c in each.items():
            c.tell(found[p])
        if round_ % 5 == 0:
            now = {p: moved(rows[p], MOVES[p], fold(c.mean)) for p, c in each.items()}
            far = [scores(sung, h) for h in all_heard(pool, [(tune, now, s) for s in (1, 2)])]
            log.append({"round": round_, **{p: float(np.mean([f[p] for f in far])) for p in MOVES}})
            print(f"{round_:4} {time.time() - begin:6.0f} s  mean {np.mean([log[-1][p] for p in MOVES]):.3f}  " + " ".join(f"{p} {log[-1][p]:.2f}" for p in MOVES), flush=True)
            Path(f"{ask.out}.log.json").write_text(json.dumps(log, ensure_ascii=False))
    now = {p: moved(rows[p], MOVES[p], fold(c.mean)) for p, c in each.items()}
    after = judged(now)
    Path(f"{ask.out}.json").write_text(json.dumps({p: {"before": rows[p], "after": now[p], "at": fold(each[p].mean).round(2).tolist(), "moves": ["/".join(map(str, m)) for m in MOVES[p]], "step": each[p].sigma, **{k: [before[k][p], after[k][p]] for k in before}} for p in MOVES}, ensure_ascii=False, indent=1))
    for k in before:
        print(f"{k:22}", " ".join(f"{p} {before[k][p]:.2f}>{after[k][p]:.2f}" for p in MOVES))


if __name__ == "__main__":
    main()
