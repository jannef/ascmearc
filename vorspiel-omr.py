"""Reading aid, not a transcriber: finds staff lines, bar lines and note heads in a page of the scan and prints,
per staff, the heads' staff positions (0 = bottom line, 1 = first space ... 8 = top line; negatives/above 8 = ledger).
usage: vorspiel-omr.py PAGE [Y0 Y1] [X0 X1]   (fractions of the 3000px page render)
Heads: plain number = filled head, 'o' suffix = hollow head, '?' = centroid far from a line/space centre.
"""
import subprocess, sys, re, os

S = os.path.dirname(os.path.abspath(__file__))
page = int(sys.argv[1])
fr = [float(v) for v in sys.argv[2:6]] + [0.0, 1.0, 0.0, 1.0][len(sys.argv) - 2:]
y0f, y1f, x0f, x1f = fr[0], fr[1], fr[2], fr[3]
src = f"{S}/vorspiel-hi/p{page:03d}.jpg"
W, H = [int(v) for v in subprocess.run(["magick", "identify", "-format", "%w %h", src], capture_output=True, check=True).stdout.split()]
X0, X1, Y0, Y1 = int(x0f * W), int(x1f * W), int(y0f * H), int(y1f * H)
cw, ch = X1 - X0, Y1 - Y0
crop = ["magick", src, "-crop", f"{cw}x{ch}+{X0}+{Y0}", "+repage", "-colorspace", "Gray", "-threshold", "55%"]


def run(args):
    return subprocess.run(args, capture_output=True, check=True).stdout


def pgm(args):
    d = run(args + ["-depth", "8", "pgm:-"])
    m = re.match(rb"P5\s+(\d+)\s+(\d+)\s+(\d+)\s", d)
    w, h = int(m.group(1)), int(m.group(2))
    return w, h, d[m.end():]


w, h, pix = pgm(crop)
# --- staff lines, found per vertical strip (the scan is slightly skewed)
STRIP = 300
def strip_staves(xa, xb):
    ww = xb - xa
    cand = []
    for y in range(h):
        if pix[y * w + xa:y * w + xb].count(0) / ww > 0.6: cand.append(y)
    ls = []
    for y in cand:
        if ls and y - ls[-1][-1] <= 2: ls[-1].append(y)
        else: ls.append([y])
    ls = [sum(g) / len(g) for g in ls if len(g) <= 6]
    out = []
    i = 0
    while i + 4 < len(ls):
        g = ls[i:i + 5]
        d = [g[k + 1] - g[k] for k in range(4)]
        if max(d) - min(d) <= 4 and 13 <= d[0] <= 26:
            out.append(g); i += 5
        else: i += 1
    return out

strips = []
x = 0
while x < w:
    xb = min(w, x + STRIP)
    if xb - x >= STRIP // 2: strips.append((x, xb, strip_staves(x, xb)))
    x = xb
best = max(strips, key=lambda t: len(t[2]))
staves = best[2]
if not staves:
    print("no staves found"); sys.exit(1)
sp = sum(g[4] - g[0] for g in staves) / (4 * len(staves))
print(f"page {page} crop x {X0}-{X1} y {Y0}-{Y1}; staves {len(staves)}; spacing {sp:.1f}px")

# follow each staff from the reference strip outwards, strip by strip, so a strip that groups its lines
# one line off (a ledger line or a beam taken for a staff line) is never used
bi = strips.index(best)
TRACK = []
for si, g in enumerate(staves):
    tr_ = {bi: g}
    for order in (range(bi + 1, len(strips)), range(bi - 1, -1, -1)):
        prev = g
        for k in order:
            c = [t for t in strips[k][2] if abs(t[0] - prev[0]) < sp * 0.35]
            if c:
                prev = min(c, key=lambda t: abs(t[0] - prev[0]))
                tr_[k] = prev
    TRACK.append(tr_)


def local(si, xc):
    """the lines of reference staff si in the nearest strip that shows that staff"""
    tr_ = TRACK[si]
    k = min(tr_, key=lambda k: abs((strips[k][0] + strips[k][1]) / 2 - xc))
    return tr_[k]

# --- note heads by morphology + connected components
r1 = int(os.environ.get("R1", 0)) or max(4, round(sp * 0.42))
r2 = max(2, round(sp * 0.24))


def comps(extra):
    out = run(crop + ["-negate"] + extra + ["-define", "connected-components:verbose=true",
                                            "-define", "connected-components:exclude-header=true",
                                            "-connected-components", "8", "null:"]).decode()
    res = []
    for ln in out.splitlines():
        m = re.match(r"\s*\d+: (\d+)x(\d+)\+(\d+)\+(\d+) ([\d.]+),([\d.]+) (\d+) (\S+)", ln)
        if not m: continue
        bw, bh, bx, by, cx, cy, area, col = m.groups()
        if "255" in col or col in ("white", "gray(255)", "srgb(255,255,255)"):
            res.append((float(cx), float(cy), int(bw), int(bh), int(area)))
    return res


def headlike(c):
    cx, cy, bw, bh, area = c
    return 1.12 * sp <= bw <= 1.9 * sp and 0.8 * sp <= bh <= float(os.environ.get("MAXH", 1.7)) * sp and area >= 0.85 * sp * sp


filled = [c for c in comps(["-morphology", "Open", "Rectangle:1x7", "-morphology", "Open", f"Disk:{r1}"]) if headlike(c)]
hol = [c for c in comps(["-morphology", "Close", f"Disk:{int(os.environ.get('R2', 0)) or r2}", "-morphology", "Open", "Rectangle:1x7", "-morphology", "Open", f"Disk:{r1}"]) if headlike(c)]
hollow = [c for c in hol if not any(abs(c[0] - f[0]) < sp * 0.9 and abs(c[1] - f[1]) < sp * 0.7 for f in filled)]
heads = [(c, "") for c in filled] + ([(c, "o") for c in hollow] if os.environ.get("HOLLOW") else [])

# --- bar lines per staff: columns black from top line to bottom line
def barlines(si):
    cols = []
    ext = int(sp * 1.5)
    for x in range(w):
        lg = local(si, x)
        top, bot = int(lg[0]) + 1, int(lg[4])
        if any(pix[y * w + x] != 0 for y in range(top, bot, 2)): continue
        up = all(pix[y * w + x] == 0 for y in range(max(0, top - ext), top, 2))
        dn = all(pix[y * w + x] == 0 for y in range(bot, min(h, bot + ext), 2))
        if up or dn: cols.append(x)
    out = []
    for x in cols:
        if out and x - out[-1][-1] <= 3: out[-1].append(x)
        else: out.append([x])
    xs = [sum(c) / len(c) for c in out]
    return [x for x in xs if not any(abs(x - c[0]) < sp * 1.1 and abs(c[1] - (staves[si][0] + staves[si][4]) / 2) < sp * 6 for c, _ in heads)]


CLEFS = os.environ.get("CLEFS", "").split()
BASE = {"t": 30, "b": 18, "T": 22, "a": 24}
def name(q, clef):
    idx = BASE[clef] + q
    o, l = divmod(idx, 7)
    L = "CDEFGAB"[l]
    if o >= 5: return L.lower() + "'" * (o - 5)
    return L + "," * (4 - o)

for si, g in enumerate(staves):
    clef = CLEFS[si] if si < len(CLEFS) else None
    lo = (staves[si - 1][4] + g[0]) / 2 if si else -1e9
    hi = (g[4] + staves[si + 1][0]) / 2 if si + 1 < len(staves) else 1e9
    mine = sorted([(c, k) for c, k in heads if lo <= c[1] < hi], key=lambda t: t[0][0])
    half = (g[4] - g[0]) / 8
    bars = barlines(si)
    ev = [(x, "|") for x in bars]
    for c, k in mine:
        lg = local(si, c[0])
        p = (lg[4] - c[1]) / ((lg[4] - lg[0]) / 8)
        q = round(p)
        flag = "?" if abs(p - q) > 0.33 else ""
        ev.append((c[0], (name(q, clef) if clef else str(q)) + k + flag + (f"[{int(c[0] + X0)}:{p:.1f}]" if os.environ.get("DEBUG") else "")))
    ev.sort()
    txt = " ".join(t for x, t in ev)
    print(f"staff {si + 1} (top line y={int(g[0] + Y0)}): {txt}")
