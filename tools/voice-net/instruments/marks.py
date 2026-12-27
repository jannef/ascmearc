"""What a printed part tells the game: each written note's key, whether a slur goes on past it, and its loudness."""

import difflib
import xml.etree.ElementTree as xml

DB = {"pppp": -13.0, "ppp": -13.0, "pp": -10.5, "p": -8.0, "mp": -6.3, "mf": -4.8, "f": -3.0, "ff": -1.0, "fff": 0.0}  # assets/music/defaults.toml
HAIRPIN, ACCENT = 4.0, 3.0
STEPS = {"C": 0, "D": 2, "E": 4, "F": 5, "G": 7, "A": 9, "B": 11}
PLAIN = (True, DB["mf"], DB["mf"])  # slurred, dB at its start, dB at its end


def of(path):
    """[(key, slurred, dB, dB at its end)] in the written order, tied notes as one."""
    part = xml.parse(path).getroot().find("part")
    at, now, divisions, shift = 0, 0, 1, 0
    notes, dynamics, pins, open_, slurs = [], [(-1, DB["mf"])], [], None, 0
    for bar in part.findall("measure"):
        for item in bar:
            if item.tag == "attributes":
                divisions = int(item.findtext("divisions", divisions))
                shift = int(item.findtext("transpose/chromatic", shift))
            elif item.tag == "backup":
                now -= int(item.findtext("duration")) / divisions
            elif item.tag == "forward":
                now += int(item.findtext("duration")) / divisions
            elif item.tag == "direction":
                for mark in item.iterfind("direction-type/dynamics/*"):
                    if mark.tag in DB:
                        dynamics.append((now, DB[mark.tag]))
                for pin in item.iterfind("direction-type/wedge"):
                    if pin.get("type") == "stop" and open_:
                        pins.append((open_[0], now, open_[1]))
                        open_ = None
                    elif pin.get("type") in ("crescendo", "diminuendo"):
                        open_ = (now, 1 if pin.get("type") == "crescendo" else -1)
            elif item.tag == "note":
                length = int(item.findtext("duration", "0")) / divisions
                if item.find("chord") is not None:
                    now = at
                at = now
                now += length
                pitch = item.find("pitch")
                if pitch is None:
                    continue
                key = 12 * (int(pitch.findtext("octave")) + 1) + STEPS[pitch.findtext("step")] + int(float(pitch.findtext("alter", "0"))) + shift
                for slur in item.iterfind("notations/slur"):
                    slurs += {"start": 1, "stop": -1}.get(slur.get("type"), 0)
                tied = any(tie.get("type") == "stop" for tie in item.iterfind("tie"))
                same = [n for n in notes[-4:] if n[0] == key and abs(n[2] - at) < 1e-6]
                if tied and same:
                    same[-1][2], same[-1][3] = now, slurs > 0
                else:
                    notes.append([key, at, now, slurs > 0, item.find("notations/articulations/accent") is not None])

    def level(t):
        base = [d for when, d in dynamics if when <= t + 1e-6][-1]
        since = [when for when, _ in dynamics if when <= t + 1e-6][-1]
        for a, b, way in pins:
            if a >= since - 1e-6 and t > a:
                after = [d for when, d in dynamics if abs(when - b) < 0.6 or a < when <= b]
                to = after[0] if after else base + way * HAIRPIN
                base += (to - base) * min((t - a) / max(b - a, 1e-6), 1)
        return max(min(base, 0.0), -13.0)

    return [(k, s, level(a) + ACCENT * accent, level(b - 1e-3) + ACCENT * accent) for k, a, b, s, accent in notes]


def laid(marks, keys):
    """The marks of the played notes, found by the tune; a note no mark is found for has the one before."""
    same = difflib.SequenceMatcher(None, [m[0] for m in marks], keys, autojunk=False).get_matching_blocks()
    out = [None] * len(keys)
    for a, b, size in same:
        for k in range(size):
            out[b + k] = marks[a + k][1:]
    found = sum(x is not None for x in out)
    last = PLAIN
    for k, x in enumerate(out):
        last = out[k] = x or last
    return out, found / max(len(keys), 1)
