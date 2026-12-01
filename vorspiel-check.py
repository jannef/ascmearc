"""Independent check of the ABC file: every voice has the same number of bars, every bar fills 6/8,
slurs balance per voice (they nest, ABC 2.1 section 4.11: never more than two deep, never empty, never
over a single note unless that note is tied on), and no tie is left hanging before a rest or lands on
another note. "(3" is a triplet: three notes in the time of two. usage: vorspiel-check.py FILE.abc"""
import re, sys
from fractions import Fraction

text = open(sys.argv[1], encoding="utf8").read().splitlines()
voices, cur, declared = {}, None, []
for ln in text:
    if ln.startswith("V:"):
        declared.append(ln[2:].split()[0]); continue
    m = re.match(r"\[V:(\w+)\]", ln)
    if m:
        cur = m.group(1); voices[cur] = []; continue
    if cur is None or ln.startswith("%") or re.match(r"[A-Za-z]:", ln): continue
    body = ln.split("%")[0].replace("|]", "|")
    voices[cur] += [b.strip() for b in body.split("|") if b.strip()]

NOTE = re.compile(r"(?:[=^_]*[A-Ga-g][,']*|z)(\d*)(/*)(\d*)(-?)")
bad = 0
nest = {}
for v in declared:
    if v not in voices: print("declared but empty:", v); bad += 1
counts = {v: len(b) for v, b in voices.items()}
if len(set(counts.values())) != 1: print("bar counts differ:", counts); bad += 1
for v, bars in voices.items():
    tied = None
    stack = []          # one entry per open slur: [bar it opened in, notes under it so far, a tie seen under it]
    deepest = slurs = 0
    for i, b in enumerate(bars, 1):
        s = re.sub(r'![^!]*!|"[^"]*"', "", b)
        tot, left = Fraction(0), 0
        for m in re.finditer(r"\(3|\(|\)|" + NOTE.pattern, s):
            t = m.group(0)
            if t == "(3":
                left = 3; continue
            if t == "(":
                stack.append([i, 0, False]); slurs += 1
                deepest = max(deepest, len(stack))
                if len(stack) > 2: print(f"{v} bar {i}: slurs nested {len(stack)} deep"); bad += 1
                continue
            if t == ")":
                if not stack:
                    print(f"{v} bar {i}: slur closed twice"); bad += 1; continue
                opened, n, has_tie = stack.pop()
                if n == 0: print(f"{v} bar {i}: empty slur (opened in bar {opened})"); bad += 1
                elif n == 1 and not has_tie: print(f"{v} bar {i}: slur over a single untied note"); bad += 1
                continue
            n = int(m.group(1)) if m.group(1) else 1
            d = (int(m.group(3)) if m.group(3) else 2 ** len(m.group(2))) if m.group(2) else 1
            tot += Fraction(n, d) * (Fraction(2, 3) if left else 1)
            left = max(left - 1, 0)
            name = re.match(r"[=^_]*([A-Ga-g][,']*|z)", t).group(1)
            if tied is not None and name != tied:
                print(f"{v} bar {i}: tie from {tied} lands on {name}"); bad += 1
            if name != "z":
                for e in stack:
                    e[1] += 1
                    if m.group(4) or tied is not None: e[2] = True
            tied = name if m.group(4) else None
        if tot != 6: print(f"{v} bar {i}: {tot} eighths: {b}"); bad += 1
    if stack: print(f"{v}: {len(stack)} slur(s) left open at the end (opened in bar {stack[0][0]})"); bad += 1
    if tied: print(f"{v}: tie left open at the end"); bad += 1
    nest[v] = (slurs, deepest)
two = sorted(v for v, (_, d) in nest.items() if d == 2)
print("slurs", sum(n for n, _ in nest.values()), "; nested two deep in:", " ".join(two) or "-")
print("voices", len(voices), "bars", sorted(set(counts.values())), "problems", bad)
