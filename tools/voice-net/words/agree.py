"""The rows on which the seeds of `search_words.py` agree: agree.py RUN.json...

A row passes if in every seed its letters are clearer and it lies no further from the sung consonants than the table's own noise
allows; with nothing sung to hold it against (distance 0) it cannot pass. A number moves only if it moved one way in every seed:
then to the seeds' middle.
"""
import json, sys


def at(row, path):
    for k in path.split("/"):
        row = row[int(k) if isinstance(row, list) else k]
    return row


def said(x):
    return "[" + ", ".join(map(said, x)) + "]" if isinstance(x, list) else f"{x:g}"


runs = [json.load(open(f)) for f in sys.argv[1:]]
for p in [p for p in runs[0] if p not in ("round", "log")]:
    clear, far = [r[p]["clear"] for r in runs], [r[p]["far"] for r in runs]
    known = all(f[2] > 0 for f in far)
    ok = known and all(b > a for a, b in clear) and all(f[1] <= f[2] for f in far)
    print("PASS" if ok else "no  ", p, "" if known else "(nothing sung to compare with)", "clear", [f"{a:.2f}>{b:.2f}" for a, b in clear], "far", [f"{a:.2f}>{b:.2f} (may {c:.2f})" for a, b, c in far])
    row = json.loads(json.dumps(runs[0][p]["before"]))
    for path in runs[0][p]["moves"]:
        was, now = at(row, path), sorted(at(r[p]["after"], path) for r in runs)
        if now[0] > was or now[-1] < was:
            x = now[len(now) // 2]
            *way, last = path.split("/")
            place = row
            for k in way:
                place = place[int(k) if isinstance(place, list) else k]
            place[int(last) if isinstance(place, list) else last] = round(x) if abs(x) >= 100 else round(x, 1) if abs(x) >= 1 else round(x, 3)
            print(f"      {path:10} {was:g} > {x:.4g} ({now[0]:.4g}, {now[-1]:.4g})")
    if ok:
        print("consonant = { " + ", ".join(f"{k} = {said(v)}" for k, v in row.items()) + " }")
