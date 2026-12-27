"""How long consonants are sung: what the table's rule says, and what a factor for each sound, a line through note
lengths, and a small net make better of it, on singers none of them saw, or on a song none of them saw.

    lengths.py ALIGNED ALIGNED_TOO [--sex f]      (two alignments by align.py; a length counts where they agree; SONG_TEXTS as there)
"""

import argparse
import json
import math
from pathlib import Path

import numpy as np
import torch

import signs

VOWEL = "aɑɛeəiɪoɔuʊʌæɜ"
FOLDS = 5


def rows(one, two, sex):
    known = signs.texts()
    for file in sorted(Path(one).glob(f"{sex}*.json")):
        a, b = (json.loads((Path(d) / file.name).read_text()) for d in (one, two))
        a_, b_ = ([s for s in x["sounds"] if s["ipa"]] for x in (a, b))
        if a["use"] != "train" or [s["ipa"] for s in a_] != [s["ipa"] for s in b_]:
            continue
        sure = [abs(s["at"] - o["at"]) < 0.04 and abs(s["to"] - o["to"]) < 0.04 for s, o in zip(a_, b_)]
        full = [k for k, s in enumerate(a_) if s["ipa"][0] in VOWEL]
        for i, k in enumerate(full):
            after = list(range(k + 1, full[i + 1] if i + 1 < len(full) else len(a_)))
            chain = [k] + after + ([full[i + 1]] if i + 1 < len(full) else [])
            gaps = [q for p, q in zip(chain, chain[1:]) if a_[q]["at"] - a_[p]["to"] > 0.03]
            last = bool(gaps) or i + 1 == len(full)
            end = gaps[0] if gaps else full[i + 1] if i + 1 < len(full) else len(a_)
            run = [q for q in after if q < end]
            if not run or not all(sure[q] for q in run):
                continue
            # The note: from this vowel to the next, or to the breath's end.
            note = (a_[run[-1]]["to"] if last else a_[full[i + 1]]["at"]) - a_[k]["at"]
            for q in run:
                yield {"who": file.name.split("_")[0], "song": next(w for w in known if w in file.name), "ipa": a_[q]["ipa"], "long": a_[q]["to"] - a_[q]["at"], "note": note, "last": last, "many": len(run), "run": [a_[r]["ipa"] for r in run], "place": q - run[0]}


def told(table, r):
    """What the table's rule says."""
    hold = lambda s: 0.13 if s == "dʒ" else 0.15 if s == "tʃ" else table.signs[s]["hold"]
    kind = lambda s: "stop" if s in ("dʒ", "tʃ") else table.kind(s)
    long = [hold(s) * (signs.LAST[kind(s)] if r["last"] else 1.0) for s in r["run"]]
    return signs.squeezed(long, [kind(s) == "stop" for s in r["run"]], r["note"] * (table.share if not r["last"] else 1.0), table.least)[r["place"]]


def main():
    ask = argparse.ArgumentParser()
    ask.add_argument("one")
    ask.add_argument("two")
    ask.add_argument("--sex", default="")
    ask.add_argument("--unseen", choices=["singer", "song"], default="song")
    ask.add_argument("--ipa", default="../../../assets/data/sounds/ipa.toml")
    ask = ask.parse_args()
    table = signs.Table(ask.ipa)
    data = list(rows(ask.one, ask.two, ask.sex))
    names = sorted({r["ipa"] for r in data})
    group = {n: ("stop" if n in ("dʒ", "tʃ") or table.kind(n) == "stop" else table.kind(n)) for n in names}
    y = np.log([r["long"] for r in data])
    rule = np.log([max(told(table, r), 0.01) for r in data])
    one = np.array([[r["ipa"] == n for n in names] for r in data], float)
    note = np.log([r["note"] for r in data])
    of = lambda g: np.array([group[r["ipa"]] == g for r in data], float)
    last = np.array([r["last"] for r in data], float)
    many = np.log([r["many"] for r in data])
    flat = one
    line = np.column_stack([one] + [f * x for f in (of("stop"), of("hum"), of("hiss")) for x in (note, last, many)])
    singers = sorted({r["who"] for r in data})
    # Three songs are few: a net told by a note's length where in the song it is knows the answer by heart.
    fold = np.array([singers.index(r["who"]) % FOLDS if ask.unseen == "singer" else list(signs.texts()).index(r["song"]) for r in data])
    folds = range(max(fold) + 1)

    def least(x, train):
        w = np.linalg.solve(x[train].T @ x[train] + 5.0 * np.eye(x.shape[1]), x[train].T @ (y - rule)[train])
        return rule + x @ w, w

    def net(seed, train):
        torch.manual_seed(seed)
        x = torch.tensor(np.column_stack([line, note, last, many, rule]), dtype=torch.float32)
        middle, wide = x[train].mean(0), x[train].std(0).clamp(min=0.2)
        x, t = (x - middle) / wide, torch.tensor(y - rule, dtype=torch.float32)
        f = torch.nn.Sequential(torch.nn.Linear(x.shape[1], 32), torch.nn.GELU(), torch.nn.Dropout(0.2), torch.nn.Linear(32, 1))
        best = torch.optim.AdamW(f.parameters(), 3e-3, weight_decay=0.1)
        index = torch.tensor(np.flatnonzero(train))
        for _ in range(1500):
            k = index[torch.randint(len(index), (256,))]
            loss = (f(x[k])[:, 0] - t[k]).abs().mean()
            best.zero_grad()
            loss.backward()
            best.step()
        f.eval()
        return rule + f(x)[:, 0].detach().numpy()

    got = {"table's rule": rule, "a factor for each sound": np.zeros(len(y)), "line": np.zeros(len(y))} | {f"net, seed {s}": np.zeros(len(y)) for s in (1, 2, 3)}
    for k in folds:
        out, train = fold == k, fold != k
        got["a factor for each sound"][out] = least(flat, train)[0][out]
        got["line"][out] = least(line, train)[0][out]
        for s in (1, 2, 3):
            got[f"net, seed {s}"][out] = net(s, train)[out]
    print(len(data), "consonants of", len(singers), "singers")
    for name, x in got.items():
        each = np.abs(x - y)
        by = [each[fold == k].mean() for k in folds]
        print(f"{name:24} off by {100 * (math.exp(each.mean()) - 1):.0f} %  (folds {min(by):.3f} to {max(by):.3f}), bias {(x - y).mean():+.2f}")
    _, w = least(line, np.ones(len(y), bool))
    print("the line, times the rule, at a note of 1 s, inside, alone:", {n: round(math.exp(w[i]), 2) for i, n in enumerate(names)})
    for i, g in enumerate(("stop", "hum", "hiss")):
        a, b, c = w[len(names) + 3 * i :][:3]
        print(f"  {g}: note's length to the power {a:.2f}, last times {math.exp(b):.2f}, of two together times {2**c:.2f}")


if __name__ == "__main__":
    main()
