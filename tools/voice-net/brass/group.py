"""Horns of one of our pieces, each a player of its own, from the score alone.

    group.py play KIND CHECKPOINT-rest.pt LESSONS.pt PERFORMER FOLDER NOTES.json...  [--seed 1] [--until SECONDS]     FOLDER/K.npy, K.curves.npz; ../singer's Python, a graphics card
    group.py mix KIND FOLDER TODAY.wav WITHOUT.wav OUT NAME FROM TO PAN...       NAME_1_today.wav, NAME_2_network.wav, and the same alone
    group.py band TODAY.wav OUT NAME FROM TO WITHOUT.wav:FOLDER:PAN,GAIN:PAN,GAIN...      the same for several kinds together, a group each

NOTES as `../instruments/section.py notes` writes them, a file a voice; a voice of two notes at once goes through `../clarinet/piece.py lines` first.

**Never one horn eight times.** Every voice has a place of its own between the players (none over half), its own draws, its own moments (before or behind the others by some 30 ms, as
`section.placed` has it), its own size of the bell (2 % either way), and its own seat.

**Nothing is corrected.** The performer is told the mark (`teach.py`, LOUD=1) as the real dynamic it stands for, for a real horn's ff lies 17 dB over its pp and our marks 9.5; what it draws, once, is played.
The sound is then mixed at the loudness our scores ask for. A rest is silent: that is the score's, too.
"""

import argparse
import json
import os
import sys
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / "clarinet"), str(HERE.parent / "instruments"), str(HERE.parent / "curves")]
FREE = 0.2  # half-tones a note may lie off at no cost when the truest draw is picked: winds and brass (`../curves/breath.py` has 0.5, for singers and strings)
SOFTEST = -14.0  # dB under its asked loudness: a note that never comes above it does not sound. Of some 6,600 learned notes 20 lie there, most of them in the score and never played
LEAD = 1.0  # seconds before the piece begins
MARKS, DYNAMIC = [-13.0, -10.5, -4.8, -1.0, 2.0], [-9.5, -7.0, 0.0, 10.5, 13.0]  # dB of our scores' marks (pp, mf, ff in the middle), and what they are to a real player (`teach.MARK`)
# What the performer must be told to play those: it answers a mark smoothly but with two thirds of its range, and too loud when soft (README, "Soft notes"). A cue's number, measured for the horn; the others are told plainly.
TELL = {"horn": [-15.1, -10.6, -1.0, 15.5, 17.0]}
# Whose places each kind's voices lie between. The tuba's third has 15 dB more hiss in the recording than the others, and is left out.
PLACES = {"horn": ["h11", "hI", "hV"], "trumpet": ["p1", "pV", "pI", "pR", "pJ"], "trombone": ["t3", "tO", "tV", "tI"], "tuba": ["u3", "uV"],
          "clarinet": ["c1", "cP5", "cP10", "i1"], "flute": ["l1", "lI", "lA"], "oboe": ["o1", "aV", "aI"], "english_horn": ["e1"], "bassoon": ["sI", "sV"]}  # the winds: FAMILY=winds
# Whose performer plays an instrument that has none of its own, and how many half-tones higher it is asked: `FAMILY` is then the lender's.
BORROWS = {"bassoon": ("horn", 2)}
WEIGHT = {"flute": [4, 4, 1]}  # two of the flutes have a vibrato, and a section stands mostly between them


def shares(k, names, dice, weight=None):
    """A place of its own for each voice: no player over half, no two voices alike."""
    if len(names) <= 2:
        return dict.fromkeys(names, 1 / len(names))
    while True:
        s = dice.dirichlet(np.array(weight or np.ones(len(names))) * 2)
        if s.max() <= 0.5:
            return dict(zip(names, s.round(3)))


def loudest(notes, x):
    """How far under its asked loudness each note's loudest step lies, dB, past its first fifth, where the note before it may still sound."""
    t = np.arange(len(x)) * 2 + 0.5
    of = [np.searchsorted(t, [on + 0.2 * (end - on), end]) for on, end, _ in notes]
    return np.array([x[a : max(b, a + 1), 1].max() for a, b in of])


def unheard(notes, x):
    """What the notes that hardly sound count when the truest draw is picked: an octave each. A pitch nobody hears would else be as true as any."""
    if os.environ.get("NO_SILENCE"):  # to judge whether a performer needs this
        return 0.0
    return 12.0 * int((loudest(notes, x) < SOFTEST).sum())


def wrong(notes, x):
    """How many of the longer notes, 0.12 s and more, lie over a half-tone off or hardly sound."""
    t = np.arange(len(x)) * 2 + 0.5
    off = [abs(np.median(x[(t >= a + 0.35 * (b - a)) & (t <= a + 0.8 * (b - a) + 2), 0]) - key) > 1 for a, b, key in notes]
    return int(((np.array(off) | (loudest(notes, x) < SOFTEST)) & (notes[:, 1] - notes[:, 0] >= 12)).sum())


def play(ask):
    import teach  # first: `calm` puts another folder in front, which has a file of this name  # isort: skip
    import calm
    import torch
    import voice as instrument
    import breath
    from between import frames
    import stretch
    from judge import open_net, perform
    from phrases import SINGERS, STEP, Phrase, breaths, knows
    from section import placed

    if not ask.curves:
        torch.cuda.set_per_process_memory_fraction(0.2)
    torch.set_num_threads(1 if ask.curves else 2)
    breath.STRAY = ask.free
    how = json.loads(file.read_text()) if (file := Path(ask.performer) / "how.json").exists() else {}
    if how.get("reach", 0) != teach.REACH or how.get("straight", False) != teach.STRAIGHT:
        raise SystemExit(f"{ask.performer} was taught with {how}: play it so")
    sound = PLACES[ask.kind]
    by, up = BORROWS[ask.kind] if ask.borrow else (ask.kind, 0)
    net = open_net(ask.performer, len(knows(np.array([[0, 50, 60.0]]), 50, by, "normal")[0][0]), "cpu")
    if not ask.curves:
        voice, names, _ = calm.load(ask.checkpoint)
        learned = [t for t in torch.load(f"{ask.lessons}.0") if t["part"] == "train"]
        middles = {n: np.array(instrument.middle([t for t in learned if t["singer"] == n])) for n in sound}
    ask.folder.mkdir(parents=True, exist_ok=True)
    for k, file in enumerate(ask.notes):
        dice = np.random.default_rng([ask.seed, k])
        score = [n for n in json.load(open(file))["notes"] if n[0] < ask.until]
        moments = placed([(a + LEAD, b + LEAD, key, db) for a, b, key, db in score], dice)
        count = int(100 * moments[-1][1]) + 200
        x = np.stack([np.zeros(count), np.full(count, -34.0), np.zeros(count)], 1)
        off = np.ones(count, bool)
        place = shares(k, sound, dice, WEIGHT.get(ask.kind))
        plays = shares(k, PLACES[by], np.random.default_rng([ask.seed, k, 1]), WEIGHT.get(by)) if ask.borrow else place
        who = sum(v * net.who(torch.tensor([SINGERS.index(n)])).detach() for n, v in plays.items()) / sum(plays.values())
        line = np.array([n[:3] for n in moments]) * [100, 100, 1]
        marks, at, low = np.array([n[3] for n in score]), 0, []
        for j, notes in enumerate(breaths(line)):
            first = notes[0, 0] - 10
            own = notes - [first, first, -up]
            told, now = knows(own, int((own[-1, 1] + 16) // STEP * STEP), by, "normal")
            told[:, teach.TOLD] = teach.of_notes(own, np.interp(marks[at : at + len(own)], MARKS, ask.tell or (DYNAMIC if ask.plain else TELL.get(ask.kind, DYNAMIC))), len(told))
            p = Phrase("s", "test", "s", 0, own, told, now, None)
            chance = 10000 * ask.seed + 1000 * k + j
            if ask.stretch:
                got = stretch.sing(net, p, ask.draws, chance, who, ask.stretch, lambda some, y: breath.stray(some, y) + unheard(some, y) + (1000 * wrong(some, y) if ask.first else 0))
            else:
                got = min(perform(net, [p] * ask.draws, chance, 1.0, "cpu", who), key=lambda y: breath.stray(own, y) + unheard(own, y))
            low.extend(loudest(own, got))
            got = teach.whole(told, got)
            loud, bright = teach.usual_there(told)
            got[:, 2] += teach.BRIGHTER.get(ask.kind, 0.0) * loud - bright  # how much brighter a louder note is belongs to who sounds, not to who plays
            got[:, 0] -= up
            got = frames(got)
            a = int(round(first))
            x[a : a + len(got)] = got
            off[a : a + len(got)] = got[:, 1] < -29
            at += len(own)
        held = np.flatnonzero(~off)
        x[:, 0] = np.interp(np.arange(count), held, x[held, 0])
        x[:, 2] = np.interp(np.arange(count), held, x[held, 2])
        if ask.curves:
            np.savez(ask.folder / f"{Path(file).stem}.curves.npz", x=x[int(100 * LEAD) :], notes=line - [100 * LEAD, 100 * LEAD, 0], marks=marks, loudest=np.array(low))
            continue
        middle = sum(v * middles[n] for n, v in place.items()) / sum(place.values())
        t = np.arange(int(count / 100 * instrument.RATE) // instrument.HOP) * instrument.HOP / instrument.RATE * 100
        key, level, bright = (torch.tensor(np.interp(t, np.arange(count), c), dtype=torch.float32) for c in x.T)
        quiet = torch.tensor(np.interp(t, np.arange(count), off.astype(float)) > 0.5)
        vowel = torch.zeros(len(t), instrument.hybrid.VOWELS)
        vowel[:, 0] = 1
        level = torch.where(quiet, torch.tensor(-34.0), level) + float(middle[0])
        asked = [v.float().cuda()[None] for v in (440 * 2 ** ((key - 69) / 12), level, bright + float(middle[1]), ~quiet, vowel)]
        seat = torch.zeros(1, len(names)).cuda()
        for n, v in place.items():
            seat[0, names.index(n)] = v / sum(place.values())
        voice.net.size = float(dice.uniform(0.98, 1.02))
        y, begin, rests = [], 0, np.flatnonzero(quiet.numpy())
        while begin < len(t):
            later = rests[rests >= begin + 30 * instrument.RATE // instrument.HOP]
            end = int(later[0]) + 1 if len(later) else len(t)
            y.append(instrument.play(voice, [*(v[:, begin:end] for v in asked), seat], 1000 * ask.seed + 100 * k + begin).cpu().numpy()[: (end - begin) * instrument.HOP])
            begin = end
        y = np.concatenate(y)
        # The mix: from the real dynamic to our scores' narrower one; and a rest is silent.
        at_ = line[:, :2].mean(1)
        loud = np.interp(np.arange(len(y)) / instrument.HOP, np.arange(len(t)), np.interp(t, at_, marks - np.interp(marks, MARKS, DYNAMIC)))
        sounds = np.convolve(np.convolve((~quiet.numpy()).astype(float), np.ones(15), "same") > 0, np.hanning(15) / np.hanning(15).sum(), "same")
        y *= 10 ** (loud / 20) * np.interp(np.arange(len(y)) / instrument.HOP, np.arange(len(t)), sounds)
        np.save(ask.folder / f"{k}.npy", y[int(LEAD * instrument.RATE) :].astype(np.float32))
        np.savez(ask.folder / f"{k}.curves.npz", x=x[int(100 * LEAD) :], notes=line - [100 * LEAD, 100 * LEAD, 0])
        print(k, len(line), "notes, keys", int(line[:, 2].min()), "to", int(line[:, 2].max()), place, "size", round(voice.net.size, 3), flush=True)


def mix(kind, folder, today, without, out, name, begin, end, *pans):
    import soundfile
    from scipy.signal import resample_poly

    a, rate = soundfile.read(today)
    b, _ = soundfile.read(without)
    u = slice(int(float(begin) * rate), int(float(end) * rate))
    ours = np.zeros((len(a[u]), 2))
    for k, pan in enumerate(pans):
        y = resample_poly(np.load(f"{folder}/{k}.npy").astype(float), 160, 147)
        y = np.pad(y, (0, max(0, u.stop - len(y))))[u]
        turn = (float(pan) + 1) * np.pi / 4
        ours += y[:, None] * [np.cos(turn), np.sin(turn)]
    alone = a[u] - b[u]
    gain = np.sqrt((alone**2).mean() / (ours**2).mean())
    print(name, "gain", round(float(20 * np.log10(gain)), 1), "dB")
    for what, z in (("1_today", a[u]), ("2_network", b[u] + ours * gain), ("alone_1_today", alone), ("alone_2_network", ours * gain)):
        soundfile.write(f"{out}/{name}_{what}.wav", z.astype(np.float32), rate, subtype="FLOAT")


def band(today, out, name, begin, end, *groups):
    """`mix` for several kinds together: each group as loud as our patches for the same voices, and its voices among themselves as the score has them."""
    import soundfile
    from scipy.signal import resample_poly

    a, rate = soundfile.read(today)
    u = slice(int(float(begin) * rate), int(float(end) * rate))
    alone, ours = np.zeros_like(a[u]), np.zeros((len(a[u]), 2))
    for group in groups:
        without, folder, *seats = group.split(":")
        was, now = a[u] - soundfile.read(without)[0][u], np.zeros((len(a[u]), 2))
        for k, seat in enumerate(seats):
            pan, gain = (float(v) for v in seat.split(","))
            y = resample_poly(np.load(f"{folder}/{k}.npy").astype(float), 160, 147)
            turn = (pan + 1) * np.pi / 4
            now += np.pad(y, (0, max(0, u.stop - len(y))))[u][:, None] * [np.cos(turn), np.sin(turn)] * 10 ** (gain / 20)
        gain = np.sqrt((was**2).mean() / (now**2).mean())
        print(folder, "gain", round(float(20 * np.log10(gain)), 1), "dB")
        alone, ours = alone + was, ours + now * gain
    for what, z in (("1_today", a[u]), ("2_network", a[u] - alone + ours), ("alone_1_today", alone), ("alone_2_network", ours)):
        soundfile.write(f"{out}/{name}_{what}.wav", z.astype(np.float32), rate, subtype="FLOAT")


if __name__ == "__main__":
    if sys.argv[1] == "band":
        band(*sys.argv[2:])
    elif sys.argv[1] == "mix":
        mix(*sys.argv[2:])
    else:
        ask = argparse.ArgumentParser()
        for word in ("what", "kind", "checkpoint", "lessons", "performer"):
            ask.add_argument(word)
        ask.add_argument("folder", type=Path)
        ask.add_argument("notes", nargs="+")
        ask.add_argument("--seed", type=int, default=1)
        ask.add_argument("--draws", type=int, default=4, help="the truest of so many is played, as in the game")
        ask.add_argument("--borrow", action="store_true", help="by another instrument's performer (`BORROWS`)")
        ask.add_argument("--first", action="store_true", help="the draw with fewer wrong longer notes (`wrong`), and only among equals the truest")
        ask.add_argument("--stretch", type=int, default=0, help="picked anew every so many notes (`stretch.py`); 0: once a breath")
        ask.add_argument("--free", type=float, default=FREE)
        ask.add_argument("--plain", action="store_true", help="told the marks as they are, without `TELL`")
        ask.add_argument("--tell", type=lambda x: [float(v) for v in x.split(",")], help="five numbers in `TELL`'s place: --tell=-9,-6,0,10,13")
        ask.add_argument("--curves", action="store_true", help="the performer's curves alone, FOLDER/NOTES.curves.npz, no sound")
        ask.add_argument("--until", type=float, default=1e9)
        play(ask.parse_args())
