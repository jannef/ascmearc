"""colour at rest and in time, note by note, chosen on every other note and judged on the rest; the noise between the partials"""
import sys, json
from pathlib import Path
import numpy as np
C = Path("/build/voice-training/instruments/winds/players/code/voice-net"); sys.path[:0] = [str(C / d) for d in ("brass", "instruments", "curves")]
import near
S = Path("notes"); ids = sorted(p.stem for p in (S / "scores").glob("b??k*.json"))
def gaps(x, a, b, f):
    n = 8192; z = x[int((a + .3 * (b - a)) * 44100):int((a + .85 * (b - a)) * 44100)]
    if len(z) < n: return [np.nan] * 3
    w = np.hanning(n); P = np.mean([np.abs(np.fft.rfft(z[i:i+n] * w)) ** 2 for i in range(0, len(z) - n + 1, n // 4)], 0); h = np.fft.rfftfreq(n, 1 / 44100); t = (h / f) % 1; o = []
    for lo, hi in ((200, 1200), (1200, 3000), (3000, 6000)):
        q = (h >= lo) & (h < hi); o.append(10 * np.log10((P[q & (t > .3) & (t < .7)].mean() + 1e-20) / (P.sum() + 1e-20)))
    return o
def rows(folder):
    out = []
    for t in ids:
        notes = json.loads((S / "scores" / f"{t}.json").read_text())["notes"]; r = np.load(S / "sound" / f"{t}.npy").astype(float); y = np.load(Path(folder) / f"{t}.npy").astype(float); n = min(len(r), len(y)); lev = np.load(S / "curves" / f"{t}.npz"); key = lev["key"]
        for j, (a, b, k, *_) in enumerate(notes):
            if b - a < .3 or 100 * b > n / 441 - 5: continue
            c = near.colour(y[:n], r[:n], [[100 * a, 100 * b, k]]); f = 440 * 2 ** ((np.nanmedian(key[int(100*a):int(100*b)]) - 69) / 12); g = np.array(gaps(y, a, b, f)) - gaps(r, a, b, f)
            out.append((t[1:3], k, c["colour at rest"], c["colour in time"], *g))
    return out
for f in sys.argv[1:]:
    r = rows(f); print("==", f, len(r), "notes")
    l = []
    for name, ok in (("soft", lambda x: x[0] == "pp"), ("middle", lambda x: x[0] == "mf"), ("loud", lambda x: x[0] == "ff"), ("under 50", lambda x: x[1] < 50), ("over", lambda x: x[1] >= 50), ("all", lambda x: True)):
        q = np.array([x[2:7] for x in r if ok(x)], float); l.append(f"{name} {np.nanmedian(q[:,0]):.1f}/{np.nanmedian(q[:,1]):.1f}" + (" noise " + " ".join(f"{v:+.0f}" for v in np.nanmedian(q[:, 2:], 0)) if name in ("under 50", "over", "all") else ""))
    print("  ", " | ".join(l), flush=True)
