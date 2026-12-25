"""Words in the phonetic alphabet laid on notes: the table of signs, the reader of a score, and when each
sound begins and ends. The rules are those of `crates/ascmearc-music/src/words.rs`, in seconds.

A score is text: `tempo 80` (quarters a minute), then a token for each note, `<note>:<quarters>=<syllable>`:

    tempo 60
    F5:1=vae̯ F5:.5=a z:1 C5:2=vo C5:1

`z` is a rest and parts two breaths; a note with no syllable holds the vowel. `#` begins a comment.
"""

import math
import re
import tomllib
from dataclasses import dataclass, field

VOWELS = ("ah", "eh", "ee", "oh", "ooh")
MARKS = "ˈˌː~"
REST = "ə"  # what a mouth relaxes to
LAST = {"hum": 1.8, "hiss": 1.3, "stop": 1.0}  # so much longer a breath's last consonants are, as sung
BEFORE = 0.4  # and this share of them lies before the note's written end, the rest in the rest


@dataclass
class Sound:
    """A consonant from `at` to `to`, its times `pace` times as long as the table's."""

    ipa: str
    at: float
    to: float
    pace: float
    row: dict
    final: bool = False  # after the breath's last vowel


@dataclass
class Laid:
    """A breath: its notes `[on, off, key]` as written (the vowel on the beat), when the pitch leaves for each,
    its consonants, and its vowels `(ipa, at, over, shares)`: each reached `over` seconds after `at`."""

    notes: list
    leaves: list = field(default_factory=list)
    held: list = field(default_factory=list)
    vowels: list = field(default_factory=list)
    end: float = 0.0  # when its last sound ends


class Table:
    def __init__(self, path):
        text = tomllib.load(open(path, "rb"))
        self.share, self.glide = text["share"], text["glide"]
        self.signs = {s["ipa"]: s for s in text["sign"]}
        self.longest = sorted(self.signs, key=len, reverse=True)

    def read(self, syllable):
        """Its signs, and which of them is the vowel."""
        out, at = [], 0
        while at < len(syllable):
            if syllable[at] in MARKS:
                at += 1
                continue
            sign = next((s for s in self.longest if syllable.startswith(s, at)), None)
            if sign is None:
                raise SystemExit(f'"{syllable}": the sign "{syllable[at]}" is not in the table')
            out.append(sign)
            at += len(sign)
        full = [k for k, s in enumerate(out) if "vowel" in self.signs[s] and not self.signs[s].get("hold")]
        if len(full) != 1:
            raise SystemExit(f'"{syllable}": {len(full)} vowels')
        return out, full[0]

    def kind(self, sign):
        row = self.signs[sign].get("consonant", {})
        return "stop" if "burst" in row else "hiss" if "noise" in row else "hum"

    def shares(self, sign):
        return [self.signs[sign]["vowel"].get(v, 0.0) for v in VOWELS]


def key(name):
    step, sharp, octave = re.fullmatch(r"([A-G])([#b]*)(\d)", name).groups()
    return 12 * (int(octave) + 1) + "C D EF G A B".index(step) + sharp.count("#") - sharp.count("b")


def read(text):
    """The breaths: each a list of (on, off, key, syllable or None)."""
    beat, now, out, open_ = 0.75, 0.3, [], False
    tokens = iter(re.sub(r"#(?!\d).*", "", text, flags=re.M).split())
    for token in tokens:
        if token == "tempo":
            beat = 60 / float(next(tokens))
            continue
        note, _, syllable = token.partition("=")
        name, _, long = note.partition(":")
        long = float(long or 1) * beat
        if name == "z":
            open_ = False
        else:
            if not open_:
                out.append([])
            open_ = True
            out[-1].append((now, now + long, key(name), syllable or None))
        now += long
    return out


def lay(breaths, table):
    """Each breath's sounds in time. The vowel is on the beat; what stands between two vowels takes its time
    from the first, at most `share` of it, and shrinks alike when it needs more; before the first it goes
    into the rest."""
    out, free = [], 0.0
    for number, breath in enumerate(breaths):
        coming_ = breaths[number + 1][0][0] - 0.1 if number + 1 < len(breaths) else math.inf
        laid = Laid([list(n[:3]) for n in breath], [n[0] for n in breath])
        said = [(k, n[0], *table.read(n[3])) for k, n in enumerate(breath) if n[3]]
        assert said and said[0][0] == 0, "a breath begins with a syllable"
        end = breath[-1][1]
        first = said[0]
        vowel = first[2][first[3]]
        laid.vowels.append((vowel, -1.0, 0.0, table.shares(vowel)))
        for k in range(len(said) + 1):
            ending = said[k - 1][2][said[k - 1][3] + 1 :] if k else []
            coming = said[k][2][: said[k][3]] if k < len(said) else []
            place = said[k][1] if k < len(said) else end
            sounds = ending + coming
            open_ = not sounds or "vowel" in table.signs[sounds[-1]]
            need = sum(table.signs[s]["hold"] for s in sounds) + (table.glide if open_ and 0 < k < len(said) else 0)
            if k == 0:
                own = (said[1][1] if len(said) > 1 else end) - place
                at = max(place - need, min(free, place))
                to = place + min(need - (place - at), table.share * own)
            else:
                at, to = place - min(need, table.share * (place - said[k - 1][1])), place
            pace = (to - at) / need if need else 1.0
            longer = [LAST[table.kind(s)] if k == len(said) else 1.0 for s in sounds]
            if k == len(said) and need:
                need = sum(table.signs[s]["hold"] * more for s, more in zip(sounds, longer))
                room = max(coming_ - end, 0.0)
                pace = min(1.0, (table.share * (place - said[k - 1][1]) + 0.8 * room) / need)
                at = place - max(BEFORE * need * pace, need * pace - 0.8 * room)
                to = at + need * pace
            run, now = at, at
            for i, s in enumerate(sounds):
                if i == len(ending) and 0 < k < len(said):
                    laid.leaves[said[k][0]] = now
                row, until = table.signs[s], min(now + pace * longer[i] * table.signs[s]["hold"], to)
                if "vowel" in row:
                    laid.vowels.append((s, now, until - now, table.shares(s)))
                    run = until
                else:
                    laid.held.append(Sound(s, now, until, pace, row["consonant"], k == len(said)))
                now = until
            if 0 < k < len(said):
                if len(ending) == len(sounds):
                    laid.leaves[said[k][0]] = now
                vowel = said[k][2][said[k][3]]
                laid.vowels.append((vowel, run, to - run, table.shares(vowel)))
        free = laid.end = max([end] + [h.to for h in laid.held])
        laid.vowels.append(("", laid.end - 0.03, 0.2, table.shares(REST)))
        out.append(laid)
    return out
