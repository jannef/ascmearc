"""Words in the phonetic alphabet laid on notes: the table of signs, the reader of a score, and when each
sound begins and ends. The rules are those of `crates/ascmearc-music/src/words.rs`, in seconds.

A score is text: `tempo 80` (quarters a minute), then a token for each note, `<note>:<quarters>=<syllable>`:

    tempo 60
    F5:1=vae̯ F5:.5=a z:1 C5:2=vo C5:1

`z` is a rest and parts two breaths; a note with no syllable holds the vowel. `#` begins a comment. `loud -3` before a
breath's first note is how loud that breath alone is sung, in the dB of the game's dynamics (`cargo xtask sung` writes them);
without it a breath is sung as a voice with no mark, at `UNMARKED`.
"""

import json
import math
import os
import re
import tomllib
from dataclasses import dataclass, field
from pathlib import Path

VOWELS = ("ah", "eh", "ee", "oh", "ooh")
MARKS = "ˈˌː~"
REST = "ə"  # what a mouth relaxes to
LAST = {"hum": 2.0, "hiss": 1.3, "stop": 1.0}  # so much longer a breath's last consonants are, as sung
# Of the time the consonants before a note take, when its pitch is stepped to: soon if it falls, late if it rises. Sung so,
# it is half way some 55 ms before the vowel falling and 30 rising, on short notes and long, as 19 real singers are.
FALLS, RISES = 0.3, 0.7
# Semitones a voice sags while the mouth is shut or narrow, the air's push on the folds being less.
SAGS = {"b": 1.4, "d": 1.4, "ɡ": 1.4, "ɹ": 0.5}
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
    leak: float = 0.0  # dB from the open voice that its closure does not fall under, or 0


@dataclass
class Laid:
    """A breath: its notes `[on, off, key]` as written (the vowel on the beat), when the pitch leaves for each,
    its consonants, and its vowels `(ipa, at, over, shares)`: each reached `over` seconds after `at`."""

    notes: list
    leaves: list = field(default_factory=list)
    held: list = field(default_factory=list)
    vowels: list = field(default_factory=list)
    end: float = 0.0  # when its last sound ends
    loud: float = 0.0  # dB


class Table:
    def __init__(self, path, trial=None):
        """`trial`: a second table, whose numbers and signs stand in for the first's while they are tried."""
        text, new = (tomllib.load(open(p, "rb")) if p else {} for p in (path, trial))
        text, signs = text | new, text["sign"]
        self.share, self.glide, self.least = (text[n] for n in ("share", "glide", "least"))
        self.weak = text["language"]["german"]["weak_stop"] if "language" in text else text["weak_stop"]  # a t, k, or p after a hiss or before the weak vowel: README.md, "What was tried"
        self.signs = {s["ipa"]: s for s in signs}
        for s in new.get("sign", []):
            self.signs[s["ipa"]] = self.signs.get(s["ipa"], {}) | s
        for s in self.signs.values():  # what stands beside the consonant in the game's table is of its hiss
            if "consonant" in s:
                s["consonant"] = s["consonant"] | {n: s[n] for n in ("follows", "ends") if n in s}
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

    def same(self, one, two):
        """Whether two consonants are of one kind, made at one place."""
        a, b = (self.signs[s].get("consonant") for s in (one, two))
        # Side by side t and d ("und die") are two, since one has a voice and one has not.
        if a and b and (a["mouth"][0][2] >= 40) != (b["mouth"][0][2] >= 40):
            return False
        return bool(a and b) and self.kind(one) == self.kind(two) and all(x[:2] == y[:2] for x, y in zip(a["mouth"][1:3], b["mouth"][1:3]))

    def shares(self, sign):
        return [self.signs[sign]["vowel"].get(v, 0.0) for v in VOWELS]


def texts():
    """`{a word of a song's name: [the ways its text goes, in sounds]}`: the JSON file that SONG_TEXTS names."""
    return json.loads(Path(os.environ["SONG_TEXTS"]).read_text())


# dB of a voice with no mark, `mf` in assets/music/defaults.toml: what the performer learned as a singer's usual, its 0.
UNMARKED = -4.8


class Breath(list):
    loud = 0.0  # dB over the singer's usual


def key(name):
    step, sharp, octave = re.fullmatch(r"([A-G])([#b]*)(\d)", name).groups()
    return 12 * (int(octave) + 1) + "C D EF G A B".index(step) + sharp.count("#") - sharp.count("b")


def read(text):
    """The breaths: each a list of (on, off, key, syllable or None), with its `loud`."""
    beat, now, out, open_, loud = 0.75, 0.3, [], False, 0.0
    tokens = iter(re.sub(r"#(?!\d).*", "", text, flags=re.M).split())
    for token in tokens:
        if token == "tempo":
            beat = 60 / float(next(tokens))
            continue
        if token == "loud":
            loud = float(next(tokens)) - UNMARKED
            continue
        note, _, syllable = token.partition("=")
        name, _, long = note.partition(":")
        long = float(long or 1) * beat
        if name == "z":
            open_ = False
        else:
            if not open_:
                out.append(Breath())
                out[-1].loud, loud = loud, 0.0
            open_ = True
            out[-1].append((now, now + long, key(name), syllable or None))
        now += long
    return out


def squeezed(long, firm, room, least):
    """Seconds of sounds that would last `long`, in `room`: the `firm` ones, stops, give way last."""
    stops = sum(x for x, f in zip(long, firm) if f)
    others = sum(long) - stops
    soft = min(1.0, max((room - stops) / others, least)) if others else 1.0
    all_ = min(1.0, room / max(stops + soft * others, 1e-9))
    return [x * all_ * (1.0 if f else soft) for x, f in zip(long, firm)]


def lay(breaths, table):
    """Each breath's sounds in time. The vowel is on the beat; what stands between two vowels takes its time
    from the first, at most `share` of it, and shrinks when it needs more; before the first it goes
    into the rest."""
    out, free = [], 0.0
    for number, breath in enumerate(breaths):
        coming_ = breaths[number + 1][0][0] - 0.1 if number + 1 < len(breaths) else math.inf
        laid = Laid([list(n[:3]) for n in breath], [n[0] for n in breath], loud=getattr(breath, "loud", 0.0))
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
            last = k == len(said)
            # Before a vowel that is not the weak one an r rolls longer, at a breath's beginning and after a consonant;
            # after a diphthong's end, a vowel, it does not.
            if coming and (k == 0 or any(not table.signs[x].get("vowel") for x in (ending + coming)[-2:-1])) and said[k][2][said[k][3]] != REST:
                coming = coming[:-1] + [table.signs[coming[-1]].get("rolled", coming[-1])]
            sounds, ended = [], len(ending)
            for i, x in enumerate(ending + coming):
                if sounds and table.same(sounds[-1][0], x):
                    # Shut once and let go once: "und die", "still like".
                    sounds[-1] = [x, max(1.5, LAST[table.kind(x)] if last else 1.0) * table.signs[x]["hold"]]
                    # One that both syllables share is the second's, whose pitch it takes.
                    ended -= i <= len(ending)
                else:
                    sounds.append([x, table.signs[x]["hold"] * (LAST[table.kind(x)] if last else 1.0)])
            weak = [0.0] * len(sounds)
            if not last:
                # A t, k, or p after a hiss or before the weak vowel: all of the rule beside a quick syllable, none beside a slow one.
                short = min(said[k][1] - said[k - 1][1] if k else math.inf, (said[k + 1][1] if k + 1 < len(said) else end) - said[k][1])
                much = min(1.0, max(0.0, (table.weak["none"] - short) / (table.weak["none"] - table.weak["all"])))
                shorter = lambda own, most: own - much * max(own - most, 0.0)
                for i, (x, _) in enumerate(sounds):
                    before = i and table.kind(sounds[i - 1][0]) == "hiss"
                    bare = i + 1 == len(sounds) and said[k][2][said[k][3]] == REST
                    if table.kind(x) == "stop" and table.signs[x]["consonant"]["mouth"][0][2] >= 40 and (before or bare):
                        weak[i] = much
                        sounds[i][1] = shorter(sounds[i][1], table.weak["hold"])
                        if before and bare:
                            sounds[i - 1][1] = shorter(sounds[i - 1][1], table.weak["hiss"])
            firm = [table.kind(x) == "stop" for x, _ in sounds]
            long = [x for _, x in sounds]
            if 0 < k < len(said) and (not sounds or "vowel" in table.signs[sounds[-1][0]]):
                long, firm = long + [table.glide], firm + [False]
            most = table.share * ((said[k][1] if not last else end) - said[k - 1][1]) if k else 0
            if k == 0:
                own = (said[1][1] if len(said) > 1 else end) - place
                before = max(min(sum(long), place - free), 0.0)
                long = squeezed(long, firm, before + table.share * own, table.least)
                at = place - min(before, sum(long))
            elif last:
                room = 0.8 * max(coming_ - end, 0.0)
                long = squeezed(long, firm, most + room, table.least)
                at = place - max(min(BEFORE * sum(long), most), sum(long) - room)
            else:
                long = squeezed(long, firm, most, table.least)
                at = place - sum(long)
            to = at + sum(long)
            run, now = at, at
            for i, (s, _) in enumerate(sounds):
                if i == ended and 0 < k < len(said):
                    n = said[k][0]
                    leaves = now + (RISES if breath[n][2] > breath[n - 1][2] else FALLS) * (to - now)
                    # A short note held in front is heard: no sooner than half way from its step.
                    laid.leaves[n] = max(leaves, (laid.leaves[n - 1] + breath[n][0]) / 2)
                row, until = table.signs[s], now + long[i]
                pace = long[i] / row["hold"]
                if "vowel" in row:
                    laid.vowels.append((s, now, until - now, table.shares(s)))
                    run = until
                else:
                    of, leak = row["consonant"], 0.0
                    if weak[i]:
                        hertz, lean, db, *rest = of["noise"]
                        burst = of["burst"] + weak[i] * (table.weak["burst"] / min(pace, 1.0) - of["burst"])
                        of = of | {"burst": burst, "noise": [hertz, lean, db - weak[i] * table.weak["softer"], *rest]}
                        leak = table.weak["leak"] - 40.0 * (1.0 - weak[i])
                    laid.held.append(Sound(s, now, until, pace, of, k == len(said), leak))
                now = until
            if 0 < k < len(said):
                if ended == len(sounds):
                    n = said[k][0]
                    laid.leaves[n] = max(now, (laid.leaves[n - 1] + breath[n][0]) / 2)
                vowel = said[k][2][said[k][3]]
                laid.vowels.append((vowel, run, to - run, table.shares(vowel)))
        free = laid.end = max([end] + [h.to for h in laid.held])
        laid.vowels.append(("", laid.end - 0.03, 0.2, table.shares(REST)))
        out.append(laid)
    return out
