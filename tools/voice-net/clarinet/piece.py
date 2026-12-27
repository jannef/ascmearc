"""One clarinet line of one of our pieces, drawn by the performer and played by the network, in the orchestra's place for it.

    piece.py play NOTES.json CHECKPOINT-rest.pt MATERIAL.pt PERFORMER OUT [--players c1=0.4,cP5=0.3,...] [--seed 1]      OUT.npy, OUT.curves.npz; ../singer's Python
    piece.py mix OUT.npy TODAY.wav WITHOUT.wav FOLDER NAME FROM TO                                       FOLDER/NAME_1_today.wav, NAME_2_network.wav; no graphics card
    piece.py lines NOTES.json OUT                                                                        a voice of up to two notes at once as OUT-1.json and OUT-2.json, one player each
    piece.py wav OUT.wav SECONDS OUT.npy...                                                              the players added, 48 kHz, no hall

NOTES as `../instruments/section.py notes` writes them: seconds, key, dB. The network stands where today's clarinet stands: as loud over each stretch FROM to TO, and as far to the left.
"""

import argparse
import json
import sys
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / "instruments"), str(HERE.parent / "curves")]
LEARNED = ("c1", "cP5", "cP10")  # whom the performer has heard


def play(ask):
    import calm
    import teach
    import torch
    import voice as instrument
    from breath import DRAWS, stray
    from judge import frames, open_net, perform
    from phrases import SINGERS, STEP, Phrase, breaths, knows
    from tuning import levelled, quick, still, tuned

    assert teach.PLAYERS
    torch.cuda.set_per_process_memory_fraction(0.2)
    torch.set_num_threads(2)
    whole = json.load(open(ask.notes))
    score = whole["notes"]
    shares = {k: float(v) for k, v in (w.split("=") for w in ask.players.split(","))}
    net = open_net(ask.performer, len(knows(np.array([[0, 50, 60.0]]), 50, "clarinet", "normal")[0][0]), "cpu")
    known = {k: v for k, v in shares.items() if k in LEARNED} or {k: 1 for k in LEARNED}
    who = sum(v * net.who(torch.tensor([SINGERS.index(k)])).detach() for k, v in known.items()) / sum(known.values())
    count = int(100 * score[-1][1]) + 200
    x = np.stack([np.zeros(count), np.full(count, -34.0), np.zeros(count)], 1)
    off = np.ones(count, bool)
    usual = whole.get("usual", np.median([n[3] for n in score]))
    line = np.array([n[:3] for n in score]) * [100, 100, 1]
    gains = np.array([n[3] for n in score]) - usual
    worst, at = 0.0, 0
    for k, notes in enumerate(breaths(line)):
        first = notes[0, 0] - 10
        own = notes - [first, first, 0]
        long = int((own[-1, 1] + 16) // STEP * STEP)
        told, now = knows(own, long, "clarinet", "normal")
        p = Phrase("s", "test", "s", 0, own, told, now, None)
        got = min(perform(net, [p] * DRAWS, 1000 * ask.seed + k, 1.0, "cpu", who), key=lambda y: stray(own, y))
        worst = max(worst, stray(own, got))
        got = frames(got)
        got[:, 0] = still(own, quick(own, tuned(own, got[:, 0])))
        # The score's loudness, straight from note to note; the brightness goes with it as in the lessons.
        swell = np.interp(np.arange(len(got)), own[:, :2].mean(1), gains[at : at + len(own)])
        got[:, 1] += np.where(got[:, 1] > -29, swell, 0)
        got[:, 2] += ask.brighter * swell
        a = int(round(first))
        if a < 0:  # the piece begins with this note
            got, a = got[-a:], 0
        x[a : a + len(got)] = got
        off[a : a + len(got)] = got[:, 1] < -29
        at += len(own)
    print(f"{at} notes; the breath furthest astray, {worst:.2f} semitones in all")
    even = np.where(off, 0, levelled(line, x[:, 1]))
    x[:, 1] += even
    x[:, 2] += ask.brighter * even
    held = np.flatnonzero(~off)
    x[:, 0] = np.interp(np.arange(count), held, x[held, 0])
    if ask.curves:
        return np.savez(f"{ask.out}.curves.npz", x=x, notes=line)
    voice, names, _ = calm.load(ask.checkpoint)
    learned = [t for t in torch.load(f"{ask.material}.0") if t["part"] == "train"]
    middle = sum(v * np.array(instrument.middle([t for t in learned if t["singer"] == k])) for k, v in shares.items()) / sum(shares.values())
    place = torch.zeros(1, len(names))
    for k, v in shares.items():
        place[0, names.index(k)] = v / sum(shares.values())
    t = np.arange(int(count / 100 * instrument.RATE) // instrument.HOP) * instrument.HOP / instrument.RATE * 100
    key, level, bright = (torch.tensor(np.interp(t, np.arange(count), c), dtype=torch.float32) for c in x.T)
    quiet = torch.tensor(np.interp(t, np.arange(count), off.astype(float)) > 0.5)
    vowel = torch.zeros(len(t), instrument.hybrid.VOWELS)
    vowel[:, 0] = 1
    level = torch.where(quiet, torch.tensor(-34.0), level) + float(middle[0])
    given = [v.float().cuda()[None] for v in (440 * 2 ** ((key - 69) / 12), level, bright + float(middle[1]), ~quiet, vowel)]
    # In stretches of 30 s and what is left to the next rest: the card's memory.
    y, begin, rests = [], 0, np.flatnonzero(quiet.numpy())
    while begin < len(t):
        later = rests[rests >= begin + 30 * instrument.RATE // instrument.HOP]
        end = int(later[0]) + 1 if len(later) else len(t)
        y.append(instrument.play(voice, [*(v[:, begin:end] for v in given), place.cuda()], ask.seed + begin).cpu().numpy()[: (end - begin) * instrument.HOP])
        begin = end
    y = np.concatenate(y)
    # A rest is silent: the network goes on with a faint tone, 35 dB under the notes.
    heard = np.convolve((~quiet.numpy()).astype(float), np.ones(15), "same") > 0  # 40 ms of ring on both sides
    y *= np.interp(np.arange(len(y)) / instrument.HOP, np.arange(len(t)), np.convolve(heard, np.hanning(15) / np.hanning(15).sum(), "same"))[: len(y)]
    np.save(f"{ask.out}.npy", y)
    np.savez(f"{ask.out}.curves.npz", x=x, notes=line)


def mix(sound, today, without, folder, name, *spans):
    import soundfile
    from scipy.signal import resample_poly

    a, rate = soundfile.read(today)
    b, _ = soundfile.read(without)
    y = np.load(sound).astype(float)
    g = np.gcd(rate, 44100)
    y = np.pad(resample_poly(y, rate // g, 44100 // g), (0, len(a)))[: len(a)]
    alone = a - b
    for k in range(0, len(spans), 2):
        u = slice(int(float(spans[k]) * rate), int(float(spans[k + 1]) * rate))
        side = np.sqrt((alone[u] ** 2).mean(0) / (y[u] ** 2).mean())
        stem = f"{folder}/{name}_{chr(65 + k // 2)}"
        print(stem, "gains", (20 * np.log10(side)).round(1))
        for what, z in (("1_today", a[u]), ("2_network", b[u] + y[u, None] * side), ("alone_1_today", alone[u]), ("alone_2_network", y[u, None] * side)):
            soundfile.write(f"{stem}_{what}.wav", z.astype(np.float32), rate, subtype="FLOAT")


def lines(notes, out):
    """The upper of two notes to the first player, the lower to the second; a note alone to whoever played last and is free."""
    score, players, last = json.load(open(notes)), ([], []), 0
    todo = sorted(score["notes"], key=lambda n: (round(n[0], 3), -n[2]))
    for k, n in enumerate(todo):
        free = [p for p in (0, 1) if not players[p] or players[p][-1][1] < n[0] + 0.05]
        assert free, f"three notes at once at {n[0]:.2f} s"
        others = [m[2] for m in todo if m is not n and m[0] < n[1] - 0.05 and m[1] > n[0] + 0.05]
        want = last if not others else int(n[2] < max(others))
        last = want if want in free else free[0]
        if players[last]:
            players[last][-1][1] = min(players[last][-1][1], n[0])
        players[last].append(list(n))
    for p, own in enumerate(players):
        if own:
            json.dump({**score, "notes": own, "usual": float(np.median([n[3] for n in todo]))}, open(f"{out}-{p + 1}.json", "w"))
        print("player", p + 1, len(own), "notes")


def wav(out, seconds, *sounds):
    import soundfile
    from scipy.signal import resample_poly

    whole = np.zeros(int(float(seconds) * 48000))
    for sound in sounds:
        y = resample_poly(np.load(sound).astype(float), 160, 147)[: len(whole)]
        whole[: len(y)] += y
    soundfile.write(out, whole.astype(np.float32), 48000, subtype="FLOAT")


if __name__ == "__main__":
    if sys.argv[1] in ("mix", "lines", "wav"):
        globals()[sys.argv[1]](*sys.argv[2:])
    else:
        ask = argparse.ArgumentParser()
        for word in ("what", "notes", "checkpoint", "material", "performer", "out"):
            ask.add_argument(word)
        ask.add_argument("--players", default="c1=1,cP5=1,cP10=1")
        ask.add_argument("--seed", type=int, default=1)
        ask.add_argument("--brighter", type=float, default=0.75, help="dB brighter for each dB louder: the middle of the learned takes")
        ask.add_argument("--curves", action="store_true", help="the performer's curves alone, no sound")
        play(ask.parse_args())
