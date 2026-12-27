"""What each sung consonant is like, take by take, and how much takes differ: the ground a search stands on.

    sung.py METADATA.jsonl WAVS OUT.npz [--count 400]

A third of each consonant's words is held out: nothing is tuned on them. A row: the consonant, where
(inside: between vowels; final: before a rest), held out or not, the key sung, the vowel before, the features of `colour.py`.
"""
import argparse, collections, hashlib, json, re, sys
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path
import numpy as np
from colour import SAME, study
from ends import FULL, QUIET
from measure import read



def key_of(note):
    m = re.match(r"([A-H])(is|es|s|#|b)?(\d)", note)
    return "C D EF G A H".index("H" if m[1] == "B" else m[1]) + {None: 0, "is": 1, "#": 1}.get(m[2], -1) + 12 * (int(m[3]) + 1) if m else 0


def held_out(rows_words):
    """Of each consonant at each place a third of its words, by their hash; none where it has but one."""
    out = {}
    for what, words in rows_words.items():
        order = sorted(set(words), key=lambda w: hashlib.sha1(w.encode()).hexdigest())
        for k, w in enumerate(order):
            out[(*what, w)] = len(order) > 1 and k < max(round(len(order) / 3), 1)
    return out


def one(job):
    r, picked, wavs = job
    x = read(Path(wavs) / (re.sub(r"[^A-Za-z0-9_#+-]", "_", f"{r['speaker']}_{r['take']}") + ".wav"))
    at = np.concatenate([[0], np.cumsum([float(d) for d in r["ph_dur"].split()])])
    out = []
    for p, k, where in picked:
        after = at[k + 2] if where == "inside" else None
        out.append((p, where, r["recording_key"], key_of(re.split(r"_", Path(r["pitch_folder"]).name)[-1]), r["ph_seq"].split()[k - 1], study(x, at[k - 1], at[k], at[k + 1], after), r["file_name"], (at[k - 1], at[k], at[k + 1], after or -1)))
    return out


def main():
    ask = argparse.ArgumentParser()
    ask.add_argument("metadata"), ask.add_argument("wavs"), ask.add_argument("out"), ask.add_argument("--count", type=int, default=40)
    ask = ask.parse_args()
    rows = [r for r in map(json.loads, open(ask.metadata)) if r["language"] == "en" and not r["synthetic"]]
    np.random.default_rng(1).shuffle(rows)
    seen, jobs = collections.Counter(), []
    for r in rows:
        said, picked = r["ph_seq"].split(), []
        for k in range(1, len(said) - 1):
            where = "inside" if said[k + 1] in FULL else "final" if said[k + 1] in QUIET else None
            p = SAME.get(said[k], said[k])
            if said[k] in FULL + QUIET or said[k - 1] not in FULL or not where or seen[p, where, r["recording_key"]] >= ask.count:
                continue
            seen[p, where, r["recording_key"]] += 1
            picked.append((p, k, where))
        if picked:
            jobs.append((r, picked, ask.wavs))
    with ProcessPoolExecutor(8) as pool:
        all_ = [row for rows in pool.map(one, jobs, chunksize=8) for row in rows]
    p, where, word, key, vowel, x, name, span = zip(*all_)
    words = collections.defaultdict(list)
    for a, b, w in zip(p, where, word):
        words[a, b].append(w)
    out = held_out(words)
    held = [out[a, b, w] for a, b, w in zip(p, where, word)]
    np.savez(ask.out, p=p, where=where, held=held, word=word, name=name, span=np.array(span), key=key, vowel=vowel, x=np.stack(x).astype(np.float32))
    print(len(all_), "consonants from", len(jobs), "takes")
    for q in sorted(set(p)):
        print(q, *(f"{w}: {len(set(words[q, w]))} words, {sum(a == q and b == w and not c for a, b, c in zip(p, where, held))} takes and {sum(a == q and b == w and c for a, b, c in zip(p, where, held))} held out;" for w in ("inside", "final") if words[q, w]))


if __name__ == "__main__":
    main()
