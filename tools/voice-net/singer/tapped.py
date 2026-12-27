"""How far over the asked loudness each of the game's singers comes: a voice's raw sound (no limiter, no consonants) against the wishes it was sung by, as a throwaway patch of `Take::go_on` wrote them to taps/PIECE/N.bin (counts of the header and of the frames, the header, nine numbers a frame, the samples). A frame's 5 ms against the loudest wish within 50 ms, less what real takes have there in
the middle, sung on notes. The same ruler on real takes and their own curves tells what is usual. tapped.py"""
import csv, glob, os, sys, numpy as np, soundfile
from pathlib import Path
HOP, RATE = 220, 44100
def most(x, r): return np.max(np.lib.stride_tricks.sliding_window_view(np.pad(x, r, mode="edge"), 2 * r + 1), 1)
def over(y, level, voiced):
    n = min(len(level), len(y) // HOP - 1); y = np.pad(y, (HOP // 2, HOP))[: (n + 1) * HOP]
    e = 10 * np.log10((y[: n * HOP].reshape(n, HOP) ** 2).mean(1) + 1e-12); l = most(level[:n], 10)
    ok = (voiced[:n] > 0.5) & (l > l.max() - 25); return (e - l)[ok], l[ok]
real = {}
for r in csv.DictReader(open("shared/split.csv")):
    f = Path(f"../shared-features/curves/{r['id']}.npz")
    if r["part"] not in ("train", "val") or r["vowel"] not in "aeiou" or not f.exists(): continue
    real.setdefault(r["singer"][0], []).append((r, f))
base = {}
for sex, rows in real.items():
    out = []
    for r, f in rows[:: max(1, len(rows) // 150)]:
        c = np.load(f); x, rate = soundfile.read("../" + r["file"], always_2d=True); x = x.mean(1)
        if rate != RATE: continue
        t = np.arange(int(len(c["level"]) / 100 * RATE / HOP)) * HOP / RATE; lv = c["level"].astype(float); key = c["key"].astype(float); g = ~np.isnan(lv)
        if g.sum() < 50: continue
        level = np.interp(t, np.flatnonzero(g) / 100, lv[g]); v = (~np.isnan(key))[np.minimum((t * 100).astype(int), len(key) - 1)].astype(float)
        out.append((r["id"], *over(x, level, v)))
    base[sex] = out
allreal = np.concatenate([o for b in base.values() for _, o, _ in b]); mid = np.median(allreal); print("real takes: a frame lies %.1f dB from its curve in the middle; this is taken as 0" % mid)
def line(name, parts, extra=""):
    x = np.concatenate([p[1] for p in parts]) - mid; worst = max(parts, key=lambda p: p[1].max() if len(p[1]) else -99)
    print(f"{name:34s} {len(x) * HOP / RATE:7.0f} s | middle {np.median(x):+.1f}, 99.9th {np.quantile(x, .999):+.1f}, most {x.max():+.1f} | over +6: {(x > 6).sum() * HOP / RATE:.2f} s, over +10: {(x > 10).sum() * HOP / RATE:.2f} s | loudest in {worst[0]}{extra}", flush=True)
for sex, b in base.items(): line(f"real, {'women' if sex == 'f' else 'men'}", b)
WHO = {20.8: "woglinde", 28.65: "wellgunde", 27.35: "flosshilde", 23.89: "wotan", 25.07: "alberich", 26.35: "donner", 29.76: "froh", 27.99: "loge", 22.55: "fricka"}
got = {}
for f in sorted(glob.glob("taps/*/*.bin")):
    d = np.fromfile(f, "<f4"); a, n = int(d[0]), int(d[1]); who = d[2 : 2 + a]; w = d[2 + a : 2 + a + 9 * n].reshape(n, 9); y = d[2 + a + 9 * n :]
    name = WHO[min(WHO, key=lambda k: abs(k - who[0]))]; piece = f.split("/")[1]; kind = "exercises" if piece.startswith("lean_") and piece != "lean_magic" else "sung lines"
    o, l = over(y.astype(float), w[:, 0].astype(float), w[:, 3]); top = int(np.argmax(o)) if len(o) else 0
    key = 69 + 12 * np.log2(np.median(w[:, 1]) / 440); got.setdefault((name, kind), []).append((f"{piece}/{Path(f).stem} (loud {who[3]:+.1f}, about key {key:.0f}, vowel {'aeiou'[int(w[:, 4:].mean(0).argmax())]})", o, l))
for k in sorted(got, key=lambda k: (k[1], k[0])): line(" ".join(k), got[k], "; limiter at +16: %.2f s" % (sum(((o + l) > min(WHO, key=lambda q: WHO[q] != k[0]) + 16).sum() for _, o, l in got[k]) * HOP / RATE))
for k in sorted(got):
    if k[1] != "exercises": continue
    by = {}
    for (n, o, l) in got[k]: by.setdefault((n.split("vowel ")[1][0]), []).append(o)
    by2 = {}
    for (n, o, l) in got[k]: by2.setdefault(n.split("(loud ")[1].split(",")[0], []).append(o)
    q = lambda d: ", ".join(f"{v} {np.quantile(np.concatenate(o), .999) - mid:+.1f}" for v, o in sorted(d.items()))
    print(f"{k[0]:12s} 99.9th by vowel: {q(by)} | by loudness: {q(by2)}")
