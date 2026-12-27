"""The singers' lessons with all that `../INPUTS.md` tells a performer: block 1, the singers' four numbers, and the words.

`train.py SHARED OUT --seed 1 --words FOLDER` learns from them; FOLDER holds the songs' sounds as `../words/align.py` lays them. The curves are less the notes' own
loudness, as the strings' are (`marks.py`): what is sung is `course` of the written loudness on top. So is the rise under a note of a second and more
where a hairpin is printed, and in half of the lessons' long notes: there the network is told that it is laid on, not how large it is (told that, it sang against it, `../singer/README.md`). Else the rise stays in the curves, a singer's own.
The swing inside a note is never told: no score says it.
"""

import json
import sys
from pathlib import Path

import numpy as np

import phrases
from marks import LOUD, flat, leaning, measured, told
from phrases import STEP

SLOPE = 0.85  # dB brighter a dB louder: `breath.BRIGHT`
MARKS, OWN, WORDS = 12, 3, 18  # numbers a step: the notes' marks, the singers' own, the words
NARROW, SHUT = set("mnŋɲlʎrɾɹjwvʋðɥ"), set("bdɡgzʒ")  # with the voice; all other consonants have none


def seconds(x):
    return np.stack([np.log1p(np.maximum(x, 0) / 0.1) / 3, np.minimum(np.maximum(x, 0), 2)], -1)


def mouth(count, vowels, consonants):
    """The words' 18 numbers at `count` steps. `vowels`: (from, to, five shares), `consonants`: (from, to, sign), in seconds of the breath, in order."""
    t = (np.arange(count) + 0.5) * STEP / 100
    out = np.zeros((count, WORDS))
    if not vowels:
        return out
    begin, end = (np.array([v[k] for v in vowels]) for k in (0, 1))
    shares = np.array([v[2] for v in vowels])
    at = np.searchsorted(begin, t, side="right") - 1  # the one that sounds, or sounded last
    after = np.append(begin, t[-1])[at + 1]
    before = np.where(at >= 0, np.append(end, 0)[at], 0)
    out[:, :5] = np.where(((at >= 0) & (t < before))[:, None], shares[at], 0)
    out[:, 5:10] = np.where((at + 1 < len(vowels))[:, None], shares[np.minimum(at + 1, len(vowels) - 1)], 0)
    out[:, 10:12], out[:, 12:14] = seconds(after - t), seconds(t - before)
    for a, b, sign in consonants:
        out[(t >= a) & (t < b), 14 if sign[-1:] in NARROW else 15 if sign[:1] in SHUT else 16] = 1
    out[:, 17] = 1
    return out


def own(count, rests):
    """Rest before and after the breath (s, None: not known)."""
    known = all(r is not None for r in rests)
    return np.tile([*(min(r, 2) / 2 if known else 0 for r in rests), float(known)], (count, 1))


def sounds(path, table):
    """A song's vowels and consonants from its labels."""
    vowels, consonants = [], []
    for s in json.loads(path.read_text())["sounds"]:
        sign = s["ipa"]
        if not sign:
            continue
        if sign in table.signs and "vowel" in table.signs[sign] or sign[:1] in "aeiouɛɔəʌɪ":
            parts = [sign] if sign in table.signs else list(sign)  # a diphthong is halved: "aɪ"
            cut = np.linspace(s["at"], s["to"], len(parts) + 1)
            vowels += [(a, b, table.shares(p)) for p, a, b in zip(parts, cut, cut[1:])]
        else:
            consonants.append((s["at"], s["to"], sign))
    return vowels, consonants


def load(shared, parts, words, only="", ipa=None, printed=0.0):
    """`phrases.load`, told. In learning each breath comes also with nothing told. Both are as they were sung: changed copies made the network flat (`../singer/README.md`).
    `printed`: the share of the long notes whose rise is taken out, by lot; none for judging, as in a score without hairpins."""
    sys.path.append(str(Path(__file__).resolve().parent.parent / "words"))
    import signs

    table = signs.Table(ipa or Path(__file__).resolve().parents[3] / "assets/data/sounds/ipa.toml")
    lessons, out = phrases.load(shared, parts, only), []
    natural = by_key(shared, only)
    takes, dice = {}, np.random.default_rng(7)
    for p in lessons:
        takes.setdefault(p.id.split("#")[0], []).append(p)
    for p in lessons:
        take, count = p.id.split("#")[0], len(p.now)
        kin = takes[take]
        k = next(i for i, q in enumerate(kin) if q is p)
        ends = [(q.begin + q.notes[0, 0] / 100, q.begin + q.notes[-1, 1] / 100) for q in kin]
        rests = (ends[k][0] - ends[k - 1][1] if k else None, ends[k + 1][0] - ends[k][1] if k + 1 < len(kin) else None)
        vowel = int(p.score[0, -len(phrases.MANNERS) - len(phrases.VOWELS) :].argmax())
        length = count * STEP / 100
        if vowel < 5:
            said = [(p.notes[0, 0] / 100, p.notes[-1, 1] / 100, np.eye(5)[vowel])], []
        elif (path := Path(words) / f"{take}.json").exists():
            inside = lambda part: [(max(a - p.begin, 0), min(b - p.begin, length), x) for a, b, x in part if b > p.begin and a < p.begin + length]
            said = tuple(map(inside, sounds(path, table)))
        else:
            said = [], []
        words_ = mouth(count, *said)
        usual = natural[p.singer](p.notes[:, 2])
        hairpin = (p.notes[:, 1] - p.notes[:, 0] >= 100) & (dice.random(len(p.notes)) < printed)
        rise = leaning(p.notes, p.curves[:, 1]) * hairpin
        for turn in range(2 if set(parts) == {"train"} else 1):
            more = np.concatenate([own(count, rests), words_], 1)
            some = turn != 1  # with nothing told a rise stays in the curves
            x, loud = flat(p.curves, p.notes, SLOPE, usual, rise * some)
            marks = told(p.notes, count * STEP, loud, 0 * rise, 0 * rise, wide=12, printed=hairpin)
            marks[:, 8:] = 0  # how a note is played: it did not help the strings, and here nearly all is sung on one vowel, so slurred
            score = np.concatenate([p.score, np.concatenate([marks, more], 1) * some], 1).astype(np.float32)
            out.append(phrases.Phrase(p.id, p.part, p.group, p.singer, p.notes, score, p.now, x.astype(np.float32), p.begin))
            out[-1].laid = p.curves - x  # what playing adds again
    return out


def by_key(shared, only):
    """How loud each singer usually is at a key, dB over `LOUD`: a curve of second degree through all learning takes' notes. High notes are the louder, by up to 15 dB, and nobody writes that."""
    found = {}
    for p in phrases.load(shared, {"train"}, only):
        loud = measured(p.notes, p.curves[:, 1])[0] - LOUD
        found.setdefault(p.singer, []).append(np.stack([p.notes[:, 2], loud, np.minimum(p.notes[:, 1] - p.notes[:, 0], 100)], 1)[loud > -15])
    out = {}
    for who, rows in found.items():
        key, loud, long = np.concatenate(rows).T
        low, high = np.percentile(key, [1, 99])  # past these it goes on as it is there
        fit = np.polynomial.Polynomial.fit(key, loud, 2, w=np.sqrt(long))
        out[who] = lambda k, fit=fit, low=low, high=high: fit(np.clip(k, low, high))
    return out
