"""Consonants' numbers searched on what a recogniser that spells makes of our words.

    search_words.py OUT --voice .. --performer .. --shared .. --ipa .. --sung .. --women .. --ear .. --texts tune_soft.txt [--trial trial.toml] [--only w,l,ɹ,m,h] [--seed 1] [--rounds 40]

Every consonant has its own small CMA and is judged by its own letters: how probable they are where they are sung, with half a weight
on the letters beside. All are tried in one singing of TEXTS. The price: straying from the table, and lying further from the sung
consonants (`near.py`) than the table does, by more than the noise of that. What is found is judged elsewhere, by another recogniser on other sentences.
"""
import argparse, collections, json, multiprocessing, sys, time
from pathlib import Path
import numpy as np
import torch
from scipy.signal import resample_poly
import search as base
from search import HISS, LOSSES, PLACES, TIMES, Sung, lean, mouth, moved, signs, words
from cma import Cma, fold

LETTERS = {"w": "W U", "l": "L LL", "ɹ": "R RR WR", "m": "M MM", "h": "H WH", "n": "N NN KN", "ŋ": "NG N", "v": "V F", "f": "F FF PH GH", "θ": "TH", "ð": "TH",
           "s": "S SS C CE", "z": "S Z ES", "ʃ": "SH CH", "ʒ": "S G", "p": "P PP", "b": "B BB", "t": "T TT D", "d": "D DD ED", "k": "C K CK CH QU Q", "ɡ": "G GG", "j": "Y U E", "ç": "CH", "x": "CH", "ʊ": "OO U OU O"}
MOVES = {
    **{p: PLACES | LOSSES | TIMES for p in "l ɹ w".split()},
    "m": PLACES | LOSSES | TIMES | {("nose", 1): ("+", 10)},
    **{p: PLACES | LOSSES | TIMES | {("nose", 1): ("+", 10)} for p in "n ŋ".split()},
    "h": {("breath", 0): ("+", 15), ("breath", 1): ("+", 0.4)} | TIMES,
    **{p: HISS | TIMES | LOSSES for p in "v ð z".split()},
    **{p: HISS | TIMES for p in "f θ s ʃ".split()},
    **{p: HISS | TIMES | PLACES | {("burst",): ("x", 2.0), ("mouth", 0, 2): ("+", 12)} for p in "b d ɡ".split()},
}
# In l, ɹ, w, m and n the high resonances lie 10 to 50 dB under real ones (paths.py): their loss may go to nothing.
DEAD = {("mouth", k, 2): ("+", far) for k, far in enumerate((10, 12, 18, 20, 20))}
for p in "lɹwmnŋ":
    MOVES[p] = MOVES[p] | DEAD
STRAY, FURTHER, FLOOR = 0.15, 2.0, -6.0
INSIDE = 0.05  # the price begins this far within the bound, so that what is found keeps to it


def owners(text, table, sung):
    """For each consonant of the sung line, which letters of the text are its own: `[(sound, first, end)]`, by the cheapest
    alignment of sounds to letters (a silent letter costs, so does a sound with none)."""
    text = "".join(c for c in text.upper() if c in "ABCDEFGHIJKLMNOPQRSTUVWXYZ ")
    sounds = [s for syllable in sung.split() for s in table.read(syllable)[0]]
    n, m = len(sounds), len(text)
    cost, back = np.full((n + 1, m + 1), 1e9), {}
    cost[0, 0] = 0
    for i in range(n + 1):
        for j in range(m + 1):
            c = cost[i, j]
            if c > 1e8:
                continue
            steps = []
            if j < m:
                steps.append((i, j + 1, c + (0.0 if text[j] == " " else 0.6 if text[j] in "AEIOUYHRG" else 1.2)))
            if i < n:
                s = sounds[i]
                steps.append((i + 1, j, c + 1.0 + (s in LETTERS) - 1.0 * (s == "ʰ")))
                for k in (1, 2, 3):
                    piece = text[j : j + k]
                    if len(piece) < k or " " in piece:
                        break
                    if s in LETTERS:
                        if piece in LETTERS[s].split():
                            steps.append((i + 1, j + k, c + 0.05 * (k == 1)))
                    elif s != "ʰ" and all(x in "AEIOUYWHGR" for x in piece) and piece[0] in "AEIOUY":
                        steps.append((i + 1, j + k, c + 0.1))
            for a, b, x in steps:
                if x < cost[a, b]:
                    cost[a, b], back[a, b] = x, (i, j)
    out, at = [], (n, m)
    while at != (0, 0):
        was = back[at]
        if at[0] > was[0] and at[1] > was[1]:
            out.append((sounds[was[0]], was[1], at[1]))
        at = was
    return text, [o for o in reversed(out) if o[0] in LETTERS]


class Lines(base.Songs):
    """The sentences, everything worked out that stays the same."""

    def __init__(self, name, ask, singer, net, table, scores, seed):
        self.name, self.breaths, self.usual = name, [], {p: s["consonant"] for p, s in table.signs.items() if "consonant" in s}
        for k, text in enumerate(scores):
            (laid,) = signs.lay(signs.read(text), table)
            begin, *given = words.curves(laid, net, ask.who, "vibrato", seed)
            torch.manual_seed(seed)
            self.breaths.append((laid, begin, {q: v.cpu() for q, v in singer.numbers(*given).items()}))
        self.short = singer.short


def sing_line(job):
    name, k, rows, seed = job
    laid, begin, p = base.SONGS[name].breaths[k]
    for h in laid.held:
        h.row = rows[h.ipa]
    with torch.no_grad():
        x = mouth.render(p, laid, begin, words.RATE, words.HOP, short=base.SONGS[name].short, usual=words.BESIDE, seed=seed)
    x = resample_poly(x.numpy().astype(float), 160, 441)
    return (0.1 * x / np.sqrt((x**2).mean())).astype(np.float32)


class Ear:
    def __init__(self, model):
        from sure2 import Judge
        self.judge = Judge(model)

    def letters(self, x, said):
        """The log probability of each letter of `said` where it is sung (forward and backward over all paths)."""
        j = self.judge
        given = j.ready(x, sampling_rate=16000, return_tensors="pt", return_attention_mask=True)
        with torch.no_grad():
            p = j.net(given.input_values.cuda(), attention_mask=given.attention_mask.cuda()).logits.float().log_softmax(-1)[0].cpu().numpy()
        return aligned(p, [j.letters[c] for c in said.replace(" ", "|")], j.letters["<pad>"])


def aligned(p, said, blank):
    ext = np.array([blank] + [x for s in said for x in (s, blank)])
    n, m = len(p), len(ext)
    q = p[:, ext]
    skip = np.zeros(m, bool)
    skip[2:] = (ext[2:] != blank) & (ext[2:] != ext[:-2])
    score, back = np.full(m, -np.inf), np.zeros((n, m), np.int8)
    score[:2] = q[0, :2]
    for t in range(1, n):
        one = np.concatenate([[-np.inf], score[:-1]])
        two = np.where(skip, np.concatenate([[-np.inf] * 2, score[:-2]]), -np.inf)
        all_ = np.stack([score, one, two])
        back[t] = all_.argmax(0)
        score = all_.max(0) + q[t]
    j = m - 1 if score[-1] > score[-2] else m - 2
    best = np.full(len(said), -np.inf)
    for t in range(n - 1, -1, -1):
        if j % 2:
            best[j // 2] = max(best[j // 2], q[t, j])
        j -= back[t, j]
    return best


def credit(best, own):
    """`{sound: [its letters' probability]}`, half a weight on the letter at each side."""
    out = collections.defaultdict(list)
    best = np.maximum(best, FLOOR)
    for s, a, b in own:
        beside = [best[k] for k in (a - 1, b) if 0 <= k < len(best)]
        out[s].append((2 * best[a:b].mean() + np.mean(beside)) / 3 if beside else best[a:b].mean())
    return out


def main():
    ask = argparse.ArgumentParser()
    ask.add_argument("out", type=Path)
    for name in ("voice", "performer", "shared", "ipa", "sung", "women", "ear", "texts"):
        ask.add_argument(f"--{name}", required=True)
    ask.add_argument("--trial")
    ask.add_argument("--who", default=words.SOPRANOS), ask.add_argument("--only", default="w,l,ɹ,m,h"), ask.add_argument("--seed", type=int, default=1)
    ask.add_argument("--rounds", type=int, default=40), ask.add_argument("--crowd", type=int, default=12), ask.add_argument("--threads", type=int, default=12)
    ask.add_argument("--show", action="store_true", help="only which letters belong to which sound")
    ask = ask.parse_args()
    torch.cuda.set_per_process_memory_fraction(4.0 / 16)
    lean.on()
    table = signs.Table(ask.ipa, ask.trial)
    lines = [[x.strip() for x in l.split("|")] for l in open(ask.texts)]
    said = [owners(t, table, s) for _, t, s in lines]
    if ask.show:
        for text, own in said:
            print(text, " ".join(f"{s}={text[a:b]}" for s, a, b in own))
        return
    only = ask.only.split(",")
    if silent := set(only) - {s for _, own in said for s, _, _ in own}:
        raise SystemExit(f"not in the sentences: {' '.join(sorted(silent))}")
    moves = {p: MOVES[p] for p in only}
    singer = words.Singer(ask.voice, ask.shared, ask.who)
    net = words.open_net(ask.performer, len(words.knows(np.array([[0, 50, 60.0]]), 50, "ah", "vibrato")[0][0]), "cpu")
    import hears
    scores = []
    for k, (_, _, sung) in enumerate(lines):
        tune, each = hears.TUNES[k % 3], sung.split()
        scores.append("tempo 84\n" + " ".join(f"{tune[i % 8]}:{2 if i + 1 == len(each) else 0.75}={s}" for i, s in enumerate(each)))
    base.SONGS["lines"] = Lines("lines", ask, singer, net, table, scores, ask.seed)
    base.MOVES = moves
    base.NEVER_LAST = [p for p in "h w j ɹ".split()]
    base.SONGS["near"] = base.Songs("near", ask, singer, net, table, base.TUNE)
    sung = {w: Sung(ask.sung, w, women=ask.women) for w in ("inside", "final")}
    rows = {p: table.signs[p]["consonant"] for p in only}
    usual = base.SONGS["lines"].usual
    torch.set_num_threads(1)
    pool = multiprocessing.get_context("fork").Pool(ask.threads)
    ear = Ear(ask.ear)

    def tried(all_rows, seed):
        """For each set of rows: `{sound: letters' probability}` and `{sound: distance to the sung}`."""
        jobs = [("lines", k, usual | r, 1000 * seed + k) for r in all_rows for k in range(len(lines))]
        x = pool.imap(sing_line, jobs, chunksize=2)
        clear = []
        for _ in all_rows:
            found = collections.defaultdict(list)
            for text, own in said:
                for s, v in credit(ear.letters(next(x), text), own).items():
                    found[s] += v
            clear.append({p: float(np.mean(found[p])) for p in found if found[p]})
        far = [base.scores(sung, h) for h in base.all_heard(pool, [(base.SONGS["near"], r, seed) for r in all_rows])]
        return clear, far

    begin = time.time()
    clear, far = tried([rows] * 4, 1), None
    clear0 = [tried([rows], s) for s in range(2, 7)]
    first = {p: np.mean([c[0][0][p] for c in clear0]) for p in only}
    dist = {p: [c[1][0].get(p, 0) for c in clear0] for p in only}
    most = {p: np.mean(v) + 2 * np.std(v, ddof=1) for p, v in dist.items()}
    print("now", " ".join(f"{p} {first[p]:.2f} (far {np.mean(dist[p]):.2f}, may be {most[p]:.2f}, n {sum(s == p for _, o in said for s, _, _ in o)})" for p in only), f"  {time.time() - begin:.0f} s", flush=True)
    dice = np.random.default_rng(ask.seed)
    each = {p: Cma(np.zeros(len(m)), 0.3, ask.crowd, dice) for p, m in moves.items()}
    log = []
    for round_ in range(1, ask.rounds + 1):
        asked = {p: c.ask() for p, c in each.items()}
        all_rows = [{p: moved(rows[p], moves[p], fold(asked[p][k])) for p in only} for k in range(ask.crowd)]
        clear, far = tried(all_rows, 100 * ask.seed + round_)
        for p, c in each.items():
            c.tell([-clear[k][p] + STRAY * np.mean(asked[p][k] ** 2) + FURTHER * max(far[k].get(p, 0) - most[p] + INSIDE, 0) for k in range(ask.crowd)])
        if round_ % 5 == 0:
            now = {p: moved(rows[p], moves[p], fold(c.mean)) for p, c in each.items()}
            clear, far = zip(*[tuple(z[0] for z in tried([now], s)) for s in range(2, 7)])
            log.append({p: [float(np.mean([c[p] for c in clear])), float(np.mean([f.get(p, 0) for f in far]))] for p in only})
            print(f"{round_:3} {time.time() - begin:5.0f} s ", " ".join(f"{p} {log[-1][p][0]:.2f} ({log[-1][p][1]:.2f})" for p in only), flush=True)
            Path(f"{ask.out}.json").write_text(json.dumps({"round": round_, "log": log, **{p: {"before": rows[p], "after": now[p], "moves": ["/".join(map(str, m)) for m in moves[p]], "clear": [first[p], log[-1][p][0]], "far": [float(np.mean(dist[p])), log[-1][p][1], float(most[p])]} for p in only}}, ensure_ascii=False, indent=1))


if __name__ == "__main__":
    main()
