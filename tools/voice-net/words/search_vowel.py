"""One vowel's mixture of the five sung ones, searched as `search_words.py` searches consonants: on its own letters.

    search_vowel.py OUT (as search_words.py) [--vowel ʊ]

Every try is a mixture of vowels trained women sing, so a throat can make it; straying from the table's has a price.
"""
import argparse, json, multiprocessing, time
from pathlib import Path
import numpy as np
import torch
import search_words as sw
from search_words import base, lean, mouth, signs, words, Cma, fold

FAR = 0.8  # how much of each vowel may come or go


def mixed(was, at):
    x = np.maximum(was + FAR * np.asarray(at), 0)
    return x / x.sum() if x.sum() > 0.05 else was


def main():
    ask = argparse.ArgumentParser()
    ask.add_argument("out", type=Path)
    for name in ("voice", "performer", "shared", "ipa", "ear", "texts"):
        ask.add_argument(f"--{name}", required=True)
    ask.add_argument("--trial"), ask.add_argument("--sung"), ask.add_argument("--women"), ask.add_argument("--who", default=words.SOPRANOS), ask.add_argument("--vowel", default="ʊ")
    ask.add_argument("--seed", type=int, default=1), ask.add_argument("--rounds", type=int, default=25), ask.add_argument("--crowd", type=int, default=12), ask.add_argument("--threads", type=int, default=8)
    ask = ask.parse_args()
    torch.cuda.set_per_process_memory_fraction(4.0 / 16)
    lean.on()
    table = signs.Table(ask.ipa, ask.trial)
    was = np.array(table.shares(ask.vowel))
    import hears
    lines = [[x.strip() for x in l.split("|")] for l in open(ask.texts)]
    lines = [l for l in lines if any(s == ask.vowel for y in l[2].split() for s in table.read(y)[0])]
    said = [sw.owners(t, table, s) for _, t, s in lines]
    print(len(lines), "lines;", *(t[a:b] for t, own in said for s, a, b in own if s == ask.vowel), flush=True)
    singer = words.Singer(ask.voice, ask.shared, ask.who)
    net = words.open_net(ask.performer, len(words.knows(np.array([[0, 50, 60.0]]), 50, "ah", "vibrato")[0][0]), "cpu")
    usual = {p: s["consonant"] for p, s in table.signs.items() if "consonant" in s}
    scores = []
    for k, (_, _, sung) in enumerate(lines):
        tune, each = hears.TUNES[k % 3], sung.split()
        scores.append("tempo 84\n" + " ".join(f"{tune[i % 8]}:{2 if i + 1 == len(each) else 0.75}={s}" for i, s in enumerate(each)))
    torch.set_num_threads(1)
    pool, ear = multiprocessing.get_context("spawn").Pool(ask.threads, initializer=lean.on), sw.Ear(ask.ear)

    def tried(mixtures, seed):
        jobs = []
        for mix in mixtures:
            table.signs[ask.vowel]["vowel"] = dict(zip(signs.VOWELS, map(float, mix)))
            for k, text in enumerate(scores):
                (laid,) = signs.lay(signs.read(text), table)
                torch.manual_seed(1000 * seed + k)
                begin, *given = words.curves(laid, net, ask.who, "vibrato", 1000 * seed + k)
                jobs.append((laid, begin, {q: v.cpu().numpy() for q, v in singer.numbers(*given).items()}, singer.short, usual, 1000 * seed + k))
        x, out = pool.imap(sing_one, jobs, chunksize=2), []
        for _ in mixtures:
            own, all_ = [], []
            for text, owned in said:
                best = ear.letters(next(x), text)
                own += sw.credit(best, owned)[ask.vowel]
                all_.append(np.maximum(best, sw.FLOOR).mean())
            out.append((float(np.mean(own)), float(np.mean(all_))))
        return np.array(out)

    begin = time.time()
    first = np.mean([tried([was], s)[0] for s in range(2, 7)], 0)
    print("now", was.round(2), first.round(2), f"{time.time() - begin:.0f} s", flush=True)
    cma = Cma(np.zeros(5), 0.35, ask.crowd, np.random.default_rng(ask.seed))
    for round_ in range(1, ask.rounds + 1):
        at = cma.ask()
        got = tried([mixed(was, fold(a)) for a in at], 100 * ask.seed + round_)
        cma.tell(-got[:, 0] + sw.STRAY * (at**2).mean(1))
        if round_ % 5 == 0:
            mix = mixed(was, fold(cma.mean))
            now = np.mean([tried([mix], s)[0] for s in range(2, 7)], 0)
            print(f"{round_:3} {time.time() - begin:5.0f} s", dict(zip(signs.VOWELS, mix.round(2).tolist())), "own letters, all letters", now.round(2), flush=True)
            Path(f"{ask.out}.json").write_text(json.dumps({"vowel": ask.vowel, "before": was.tolist(), "after": mix.tolist(), "clear": [first.tolist(), now.tolist()]}))


def sing_one(job):
    laid, begin, p, short, usual, seed = job
    for h in laid.held:
        h.row = usual[h.ipa]
    with torch.no_grad():
        x = mouth.render({k: torch.tensor(v) for k, v in p.items()}, laid, begin, words.RATE, words.HOP, short=short, usual=words.BESIDE, seed=seed)
    x = sw.resample_poly(x.numpy().astype(float), 160, 441)
    return (0.1 * x / np.sqrt((x**2).mean())).astype(np.float32)


if __name__ == "__main__":
    main()
