"""`sung.npz` again from the women's songs, aligned twice by machine: only sounds where both agree. f6 is never read.

    sung_songs.py ALIGNED ALIGNED_TOO MATERIAL SPLIT.csv OUT.npz
"""
import collections, csv, json, sys
from pathlib import Path
import numpy as np
from colour import study
from ends import RATE, level_and_bright, pitch, read

one, two, material, split, out = sys.argv[1:]
rows = {r["id"]: r for r in csv.DictReader(open(split))}
vowel = lambda s: s["ipa"][0] in "aɑɛeəiɪoɔuʊʌæɜ"
found = []
for file in sorted(Path(one).glob("f*.json")):
    row = rows[file.stem]
    if row.get("singer", file.stem.split("_")[0]) == "f6" or file.stem.startswith("f6"):
        continue
    a, b = ([s for s in d["sounds"] if s["ipa"]] if d["use"] == "train" else [] for d in (json.loads((Path(p) / file.name).read_text()) for p in (one, two)))
    if not a or [s["ipa"] for s in a] != [s["ipa"] for s in b]:
        continue
    x = read(Path(material) / row["file"])
    sure = [abs(s["at"] - o["at"]) < 0.04 and abs(s["to"] - o["to"]) < 0.04 for s, o in zip(a, b)]
    for k in range(1, len(a)):
        v, c, n = a[k - 1], a[k], a[k + 1] if k + 1 < len(a) else None
        if vowel(c) or not vowel(v) or not (sure[k] and sure[k - 1]) or c["at"] - v["to"] > 0.03 or v["to"] - v["at"] < 0.12:
            continue
        inside = n and n["at"] - c["to"] < 0.03
        if inside and (not vowel(n) or not sure[k + 1] or n["to"] - n["at"] < 0.12) or not inside and n and n["at"] - c["to"] < 0.1:
            continue
        part = x[int(max(v["at"], v["to"] - 0.3) * RATE) : int(v["to"] * RATE)]
        key, _ = pitch(part, level_and_bright(part)[0], 150, 1200)
        key = float(np.nanmedian(key[key > 0])) if np.any(key > 0) else 0
        found.append((c["ipa"].replace("g", "ɡ"), "inside" if inside else "final", file.stem, key, v["ipa"], study(x, v["at"], c["at"], c["to"], n["to"] if inside else None)))
p, where, word, key, vow, x = zip(*found)
np.savez(out, p=p, where=where, word=word, key=np.array(key), vowel=vow, held=np.zeros(len(p), bool), x=np.stack(x).astype(np.float32))
print(len(p), "from", len(set(word)), "takes of", len({w.split("_")[0] for w in word}), "singers; notes", np.percentile(key, [0, 5, 50, 95, 100]).round(1))
print({f"{a} {b}": n for (a, b), n in sorted(collections.Counter(zip(p, where)).items()) if n > 5})
