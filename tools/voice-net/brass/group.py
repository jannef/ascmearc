"""Horns of one of our pieces, each a player of its own, from the score alone.

    group.py play KIND CHECKPOINT-rest.pt LESSONS.pt PERFORMER FOLDER NOTES.json...  [--seed 1] [--until SECONDS]     FOLDER/K.npy, K.curves.npz; ../singer's Python, a graphics card
    group.py mix KIND FOLDER TODAY.wav WITHOUT.wav OUT NAME FROM TO PAN...       NAME_1_today.wav, NAME_2_network.wav, and the same alone

NOTES as `../instruments/section.py notes` writes them, a file a voice; a voice of two notes at once goes through `../clarinet/piece.py lines` first.

**Never one horn eight times.** Every voice has a place of its own between the players (none over half), its own draws, its own moments (before or behind the others by some 30 ms, as
`section.placed` has it), its own size of the bell (2 % either way), and its own seat.

**Colour by the mark.** A real horn is 20 dB brighter at ff than at pp (one player, all keys, pp -35, mf -27, ff -15 dB) while our marks lie 9.5 dB apart. So the network is asked for the real player's
dynamic, and its sound then brought to the score's loudness.
"""

import argparse
import json
import sys
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / "clarinet"), str(HERE.parent / "instruments"), str(HERE.parent / "curves")]
LEAD = 1.0  # seconds before the piece begins
MARKS, BRIGHTER = [-13.0, -10.5, -4.8, -1.0, 2.0], [-12.0, -8.6, 0.0, 11.6, 14.0]  # dB of the mark (pp, mf, ff in the middle), and dB brighter than mf
LOUDER = 1 / 1.15  # dB louder for each dB brighter, two players' single notes
CLOSE = {"horn": 0.7}  # how much of the performer's miss of a held note's key is left: real ones 0.105 half-tones off
SWING = {"horn": 0.067, "trumpet": 0.062, "trombone": 0.098, "tuba": 0.115}  # half-tones, `tuning.still`: nine tenths of the real held notes swing less
PLACES = {"horn": ({"h11": 1.0}, ["h11", "hI", "hV"])}  # the performer's players, the sound's


def shares(k, names, dice):
    """A place of its own for each voice: no player over half, no two voices alike."""
    while True:
        s = dice.dirichlet(np.ones(len(names)) * 2)
        if s.max() <= 0.5:
            return dict(zip(names, s.round(3)))


def play(ask):
    import calm
    import teach  # noqa: F401
    import torch
    import tuning
    import voice as instrument
    from breath import DRAWS, stray
    from judge import frames, open_net, perform
    from phrases import SINGERS, STEP, Phrase, breaths, knows
    from section import placed

    torch.cuda.set_per_process_memory_fraction(0.2)
    torch.set_num_threads(2)
    tuning.SURE, tuning.SWING = CLOSE[ask.kind], SWING[ask.kind]
    heard, sound = PLACES[ask.kind]
    net = open_net(ask.performer, len(knows(np.array([[0, 50, 60.0]]), 50, ask.kind, "normal")[0][0]), "cpu")
    who = sum(v * net.who(torch.tensor([SINGERS.index(n)])).detach() for n, v in heard.items())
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
        off, given = np.ones(count, bool), np.zeros(count)
        line = np.array([n[:3] for n in moments]) * [100, 100, 1]
        marks, at = np.array([n[3] for n in score]), 0
        for j, notes in enumerate(breaths(line)):
            first = notes[0, 0] - 10
            own = notes - [first, first, 0]
            told, now = knows(own, int((own[-1, 1] + 16) // STEP * STEP), ask.kind, "normal")
            p = Phrase("s", "test", "s", 0, own, told, now, None)
            got = frames(min(perform(net, [p] * DRAWS, 10000 * ask.seed + 1000 * k + j, 1.0, "cpu", who), key=lambda y: stray(own, y)))
            got[:, 0] = tuning.still(own, tuning.quick(own, tuning.tuned(own, got[:, 0])))
            brighter = np.interp(np.interp(np.arange(len(got)), own[:, :2].mean(1), marks[at : at + len(own)]), MARKS, BRIGHTER)
            got[:, 2] += brighter
            a = int(round(first))
            x[a : a + len(got)] = got
            off[a : a + len(got)] = got[:, 1] < -29
            given[a : a + len(got)] = brighter * LOUDER
            at += len(own)
        held = np.flatnonzero(~off)
        x[:, 0] = np.interp(np.arange(count), held, x[held, 0])
        given = np.interp(np.arange(count), held, given[held])
        place = shares(k, sound, dice)
        middle = sum(v * middles[n] for n, v in place.items()) / sum(place.values())
        t = np.arange(int(count / 100 * instrument.RATE) // instrument.HOP) * instrument.HOP / instrument.RATE * 100
        key, level, bright, more = (torch.tensor(np.interp(t, np.arange(count), c), dtype=torch.float32) for c in (*x.T, given))
        quiet = torch.tensor(np.interp(t, np.arange(count), off.astype(float)) > 0.5)
        vowel = torch.zeros(len(t), instrument.hybrid.VOWELS)
        vowel[:, 0] = 1
        level = torch.where(quiet, torch.tensor(-34.0), level + more) + float(middle[0])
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
        # To the score's loudness: what the real dynamic brought is taken off, the mark laid on; and a rest is silent.
        mark = np.interp(np.arange(count), line[:, :2].mean(1), marks)
        loud = np.interp(np.arange(len(y)) / instrument.HOP, np.arange(len(t)), np.interp(t, np.arange(count), mark - given))
        sounds = np.convolve(np.convolve((~quiet.numpy()).astype(float), np.ones(15), "same") > 0, np.hanning(15) / np.hanning(15).sum(), "same")
        y *= 10 ** (loud / 20) * np.interp(np.arange(len(y)) / instrument.HOP, np.arange(len(t)), sounds)
        np.save(ask.folder / f"{k}.npy", y[int(LEAD * instrument.RATE) :].astype(np.float32))
        np.savez(ask.folder / f"{k}.curves.npz", x=x[int(100 * LEAD) :], notes=line - [100 * LEAD, 100 * LEAD, 0], given=given[int(100 * LEAD) :], bright=bright.numpy() + middle[1])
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


if __name__ == "__main__":
    if sys.argv[1] == "mix":
        mix(*sys.argv[2:])
    else:
        ask = argparse.ArgumentParser()
        for word in ("what", "kind", "checkpoint", "lessons", "performer"):
            ask.add_argument(word)
        ask.add_argument("folder", type=Path)
        ask.add_argument("notes", nargs="+")
        ask.add_argument("--seed", type=int, default=1)
        ask.add_argument("--until", type=float, default=1e9)
        play(ask.parse_args())
