"""Which recording may be used for what: writes split.csv from the names alone and #4384's manifests.

    split.py MATERIAL MANIFESTS OUT     (MANIFESTS: the folder with woglinde.csv and the others)

Opens no sealed file, not even for its checksum: the manifests hold those.
"""

import csv
import hashlib
import re
import sys
from collections import Counter
from pathlib import Path

STEADY = {
    "straight", "vibrato", "belt", "slow_forte", "slow_piano", "fast_forte", "fast_piano",
    "forte", "pp", "messa",
}
RANK = ["train", "val", "test", "sealed"]


def fnv(path):
    """The manifests' checksum: FNV-1a, 64 bits."""
    h = 0xCBF29CE484222325
    for b in path.read_bytes():
        h = ((h ^ b) * 0x100000001B3) & 0xFFFFFFFFFFFFFFFF
    return f"{h:016x}"


def describe(path):
    """A file's place in the collection: singer and manner by its folder, the rest by its name."""
    singer, section, manner = path.parts[-4:-1]
    singer = singer[0] + re.sub(r"\D", "", singer)
    manner = "vibrato" if manner == "vibrado" else manner
    section = {"long_tones": "long", "excerpts": "excerpt"}.get(section, section)
    name = re.sub(r"\(\d+\)$", "", path.stem).lower()
    if section == "excerpt":
        song = next((s for s in ("caro", "dona", "row") if s in name), "")
        return singer, section, song, "song", manner
    last = name.split("_")[-1]
    vowel = last if last in tuple("aeiou") else ""
    key = "f" if "_f_" in name or name.endswith("_f") else "c"
    return singer, section, "" if section == "long" else key, vowel, manner


def rows_of(manifests):
    for name in ("woglinde", "woglinde_straight", "wellgunde"):
        lines = [l for l in open(manifests / f"{name}.csv") if not l.startswith("#")]
        yield from csv.DictReader(lines)


def main(material, manifests, out):
    given, sealed_sums = {}, {}
    to = {"training": "train", "spread": "train", "validation": "test", "verification": "sealed"}
    for row in rows_of(manifests):
        part = to[row["part"]]
        given[row["file"]] = max(given.get(row["file"], "train"), part, key=RANK.index)
        if part == "sealed":
            sealed_sums[row["checksum"]] = row["file"]
    files = sorted(material.glob("vocalset/FULL/*/*/*/*.wav"))
    rows, groups = [], {}
    for path in files:
        file = str(path.relative_to(material))
        singer, section, key, vowel, manner = describe(path)
        group = "-".join(x for x in (singer, section, key, vowel) if x)
        rows.append([file, singer, section, key, vowel, manner, group])
        if file in given:
            groups[group] = max(groups.get(group, "train"), given[file], key=RANK.index)
    # f6's own validation: a phrase in the other key on two vowels, a long tone, and all of her "ee",
    # which no model of hers may have heard (docs/dev/voice-training.md).
    for group in ("f6-arpeggios-f-e", "f6-scales-f-o", "f6-long-e"):
        groups[group] = "val"
    for group in {r[6] for r in rows}:
        if group in groups:
            continue
        if group.startswith("f6-excerpt"):
            groups[group] = "sealed"
        elif group.startswith("f6-") and group.endswith("-i"):
            groups[group] = "val"
        elif group.startswith("f6-"):
            groups[group] = "train"
        else:
            at = int(hashlib.sha256(group.encode()).hexdigest(), 16) % 10
            groups[group] = {0: "val", 1: "test"}.get(at, "train")
    lengths = Counter(path.stat().st_size for path in files)
    done, bytes_of = [], {}
    for file, singer, section, key, vowel, manner, group in rows:
        part, why = groups[group], ""
        if part == "sealed":
            part = given.get(file, "sealed")
        if part != "sealed":
            if manner not in STEADY:
                part, why = "unused", "no steady pitch"
            elif not vowel:
                part, why = "unused", "vowel not named"
        done.append([file, singer, section, key, vowel, manner, group, part, why])
        # Only files of one length can be the same, and a length is known without opening one.
        if part not in ("sealed", "unused") and lengths[(material / file).stat().st_size] > 1:
            bytes_of.setdefault(fnv(material / file), []).append(done[-1])
    for sum_, same in bytes_of.items():
        if sum_ in sealed_sums:
            for row in same:
                row[7:] = ["sealed", f"the same bytes as {sealed_sums[sum_]}"]
        elif len(same) > 1:
            for row in same[1:]:
                row[7:] = ["unused", f"the same bytes as {same[0][0]}"]
            same[0][7] = max((r[7] for r in same if r[7] in RANK), key=RANK.index, default=same[0][7])
    with open(out, "w", newline="") as f:
        table = csv.writer(f, lineterminator="\n")
        table.writerow(["id", "file", "singer", "section", "key", "vowel", "manner", "group", "part", "why"])
        for row in done:
            stem = Path(row[0]).stem
            table.writerow([stem if stem.startswith(f"{row[1]}_") else f"{row[1]}_{stem}", *row])


if __name__ == "__main__":
    main(Path(sys.argv[1]), Path(sys.argv[2]), Path(sys.argv[3]))
