"""Which sounds does the second judge miss? letters.py TEXTS FOLDER... : each word's letters aligned (CTC, best path), the mean log
probability at the place where each letter is heard best; by letter group, first in a word, inside, and last."""
import collections, re, sys
import numpy as np, soundfile, torch
from scipy.signal import resample_poly
from sure2 import Judge


def aligned(p, said, blank):
    """For each letter its log probability at its best frame on the best path. p [frames, letters]."""
    ext = [blank] + [x for s in said for x in (s, blank)]
    n, m = len(p), len(ext)
    score, back = np.full((n, m), -np.inf), np.zeros((n, m), int)
    score[0, :2] = p[0, ext[:2]]
    for t in range(1, n):
        for j in range(m):
            from_ = [score[t - 1, j], score[t - 1, j - 1] if j else -np.inf, score[t - 1, j - 2] if j > 1 and ext[j] != blank and ext[j] != ext[j - 2] else -np.inf]
            k = int(np.argmax(from_)); score[t, j] = from_[k] + p[t, ext[j]]; back[t, j] = j - k
    j = m - 1 if score[-1, -1] > score[-1, -2] else m - 2
    best = np.full(len(said), -np.inf)
    for t in range(n - 1, -1, -1):
        if j % 2: best[j // 2] = max(best[j // 2], p[t, ext[j]])
        j = back[t, j]
    return best


GROUPS = ["TH", "SH", "CH", "NG", "CK", "WH", "SS", "LL", "RR", "GH", "OO", "EE", "EA", "OU", "OA", "AI", "OW"]


def main():
    texts, *folders = sys.argv[1:]
    judge, found, words = Judge("wav2vec2"), collections.defaultdict(list), []
    lines = [[x.strip() for x in l.split("|")][:2] for l in open(texts)]
    for d in folders:
        for k, (tongue, text) in enumerate(lines):
            if tongue != "en":
                continue
            x, rate = soundfile.read(f"{d}/{k:02}.wav")
            given = judge.ready(resample_poly(x, 16000, rate), sampling_rate=16000, return_tensors="pt", return_attention_mask=True)
            with torch.no_grad():
                p = judge.net(given.input_values.cuda(), attention_mask=given.attention_mask.cuda()).logits.float().log_softmax(-1)[0].cpu().numpy()
            text = re.sub(r"[^A-Z ]", "", text.upper())
            best = aligned(p, [judge.letters[c] for c in text.replace(" ", "|")], judge.letters["<pad>"])
            at = 0
            for w in text.split():
                j = 0
                while j < len(w):
                    g = w[j : j + 2] if w[j : j + 2] in GROUPS else w[j]
                    end = j + len(g)
                    found[g, "first" if j == 0 else "last" if end == len(w) else "inside"].append(best[at + j : at + end].mean())
                    j = end
                at += len(w) + 1
            words.append((judge(f"{d}/{k:02}.wav", text)[1], text))
    rows = sorted(((np.mean(v), g, w, len(v), np.mean(np.array(v) > -0.7)) for (g, w), v in found.items() if len(v) >= 6))
    for m, g, w, n, ok in rows: print(f"{g:3}{w:7}{m:7.2f}  heard {100 * ok:3.0f} % of {n}")
    for h, t in words[:12]: print("  ", t, " -> ", h)


main()
