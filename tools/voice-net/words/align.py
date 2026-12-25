"""Where each sound of a known text begins in a recording: a small net that tells sounds apart, 100 times a second,
taught by hand labels, and the best way through the text.

    align.py teach METADATA.jsonl WAVS NET.pt [--songs SPLIT.csv MATERIAL OUT]   with --songs, also what it aligned in OUT
    align.py check METADATA.jsonl WAVS NET.pt [OUR.wav...]                       errors on takes it never saw, and on ours
    align.py songs SPLIT.csv MATERIAL NET.pt OUT                                 each song's sounds, OUT/<id>.json
    align.py told SPLIT.csv MATERIAL NET.pt OUT [OUR.wav...]                     whether the consonants can be told

The labels are one man's; for women's throats and heights each take is also heard up to 1.6 times as fast.
"""

import argparse
import csv
import json
import re
import sys
import zlib
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(1, str(HERE.parent / "curves"))

import numpy as np
import torch
from scipy.signal import resample_poly

from measure import RATE, read

SOUNDS = "SP t r s l n ah ih k d m ae iy b ay aa eh ey p z uw f v g ax aw er ow ao sh dh oy ng jh w uh zh th ch hh y rr dx".split()
NUMBER = {s: k for k, s in enumerate(SOUNDS)} | {s: 0 for s in "exh q AP vle asp ld lo bp vf cl cr".split()}
BANDS = 28
FAST = (1.0, 1.15, 1.3, 1.6)
# What a sign may sound like to the net.
LIKE = {"a": "aa ah ay aw", "ɑ": "aa ah", "ɛ": "eh", "e": "ey eh", "ə": "ax ah ow", "i": "iy", "ɪ": "ih", "o": "ow ao", "ɔ": "ao aa", "u": "uw", "ʊ": "uh", "ʌ": "ah",
        "æ": "ae", "aɪ": "ay", "aʊ": "aw", "əʊ": "ow", "eɪ": "ey", "ɜ": "er", "r": "dx r d", "ɹ": "r", "ʃ": "sh", "tʃ": "ch", "dʒ": "jh", "ð": "dh d", "θ": "th", "ŋ": "ng n", "ɡ": "g", "j": "y iy", "h": "hh", "l": "l", "ʰ": "hh t k p"}
CARO = "k a r o|m i o|b ɛ n _ k r e d i m i|a l m e n _ s ɛ n t s a|d i|t e|l a n ɡ w i ʃ e|i l|k ɔ r"
TEXTS = {
    "caro": [CARO + " _ " + CARO, CARO + " _ " + CARO.replace(" _ k r e d i m i|a l m e n", ""), CARO],
    "dona": ["d o n a|n o b i s|p a tʃ e m|p a tʃ e m _ d o n a|n o b i s|p a tʃ e m", "d o n a|n o b i s|p a tʃ e m _ d o n a|n o b i s|p a tʃ e m"],
    "row": ["ɹ əʊ|ɹ əʊ|ɹ əʊ|j ɔ|b əʊ t _ dʒ ɛ n t l i|d aʊ n|ð ə|s t ɹ i m _ " + "m ɛ ɹ ə l i|" * 3 + "m ɛ ɹ ə l i _ l aɪ f|ɪ z|b ʌ t|ə|d ɹ i m"],
}


def features(x):
    """dB in 28 bands, a hundred times a second, against the take's loud parts."""
    n = 1024
    x = np.pad(x, (n // 2, n))
    part = np.lib.stride_tricks.sliding_window_view(x, n)[:: RATE // 100] * np.hanning(n)
    power = np.abs(np.fft.rfft(part)).astype(np.float32) ** 2
    mel = lambda f: 2595 * np.log10(1 + f / 700)
    edges = 700 * (10 ** (np.linspace(mel(80), mel(12000), BANDS + 2) / 2595) - 1)
    hertz = np.fft.rfftfreq(n, 1 / RATE)
    bank = np.stack([np.interp(hertz, [a, b, c], [0, 1, 0]) for a, b, c in zip(edges, edges[1:], edges[2:])])
    out = 10 * np.log10(power @ bank.T + 1e-8)
    loud = out.max(1)
    out = out - np.percentile(loud, 90)
    voice = out[loud > np.percentile(loud, 90) - 20]
    return np.concatenate([np.maximum(out, -80) / 20, np.maximum(out - voice.mean(0), -60) / 20], 1).astype(np.float32)


class Net(torch.nn.Module):
    def __init__(self, wide=160):
        super().__init__()
        c = torch.nn.Conv1d
        self.all = torch.nn.Sequential(c(2 * BANDS, wide, 5, padding=2), torch.nn.GELU(), torch.nn.Dropout(0.2), c(wide, wide, 5, padding=4, dilation=2), torch.nn.GELU(),
                                       torch.nn.Dropout(0.2), c(wide, wide, 5, padding=4, dilation=2), torch.nn.GELU(), torch.nn.Dropout(0.2), c(wide, len(SOUNDS), 1))

    def forward(self, x):
        return self.all(x)


def labelled(metadata, wavs):
    """(name, held out?, wav, sounds, their edges in seconds)"""
    for line in open(metadata):
        r = json.loads(line)
        said = r["ph_seq"].split()
        if r["language"] == "en" and all(s in NUMBER for s in said):
            name = re.sub(r"[^A-Za-z0-9_#+-]", "_", f"{r['speaker']}_{r['take']}")
            yield name, zlib.crc32(r["recording_key"].encode()) % 10 == 0, Path(wavs) / (name + ".wav"), said, np.concatenate([[0], np.cumsum([float(d) for d in r["ph_dur"].split()])])


def frames_of(said, edges, count):
    which = np.clip(np.searchsorted(edges, (np.arange(count)) / 100, side="right") - 1, 0, len(said) - 1)
    return np.array([NUMBER[s] for s in said])[which]


def teach(ask):
    rng = np.random.default_rng(ask.seed)
    X, Y = [], []
    for name, out, wav, said, edges in labelled(ask.metadata, ask.wavs):
        if out or rng.random() > 0.5:
            continue
        fast = FAST[rng.integers(len(FAST))]
        x = resample_poly(read(wav), 100, round(100 * fast))
        X.append(features(x))
        Y.append(frames_of(said, edges / fast, len(X[-1])))
    own = len(X)
    if ask.songs:
        split, material, done = ask.songs
        back = {v: k for k, v in reversed(NUMBER.items())}
        for name, wav, text, use in songs(split, material):
            found = json.loads((Path(done) / f"{name}.json").read_text())
            if use != "train" or found["like"] < ask.least:
                continue
            x, sounds = read(wav), found["sounds"]
            f = features(x)
            y = np.zeros(len(f), int)
            for s in sounds:
                y[round(s["at"] * 100) : round(s["to"] * 100)] = s["heard"]
            X += [f] * 6
            Y += [y] * 6
        print("songs:", (len(X) - own) // 6)
    print(own, "takes,", sum(map(len, X)) / 6000, "minutes")
    torch.manual_seed(ask.seed)
    net = Net().cuda()
    best = torch.optim.AdamW(net.parameters(), 2e-3, weight_decay=0.02)
    plan = torch.optim.lr_scheduler.OneCycleLR(best, 2e-3, total_steps=ask.steps)
    for step in range(ask.steps):
        xs, ys = [], []
        for _ in range(48):
            k = rng.integers(len(X))
            at = rng.integers(max(len(X[k]) - 200, 1))
            x, y = X[k][at : at + 200], Y[k][at : at + 200]
            x = np.pad(x, ((0, 200 - len(x)), (0, 0)), mode="edge")
            xs.append(x + rng.normal(0, 0.15, (1, x.shape[1])).astype(np.float32))
            ys.append(np.pad(y, (0, 200 - len(y)), constant_values=-100))
        loss = torch.nn.functional.cross_entropy(net(torch.tensor(np.stack(xs)).cuda().transpose(1, 2)), torch.tensor(np.stack(ys)).cuda(), label_smoothing=0.05)
        best.zero_grad()
        loss.backward()
        best.step()
        plan.step()
        if step % 1000 == 0:
            print(step, round(float(loss), 3), flush=True)
    count = np.bincount(np.concatenate(Y), minlength=len(SOUNDS)) + 1
    torch.save({"net": net.state_dict(), "share": np.log(count / count.sum()).tolist()}, ask.net)


def hearing(path):
    kept = torch.load(path, map_location="cpu")
    net = Net()
    net.load_state_dict(kept["net"])
    net.eval()
    share = np.array(kept["share"])

    def hear(x):
        with torch.no_grad():
            out = torch.log_softmax(net(torch.tensor(features(x)).T[None])[0].T, 1).numpy()
        # Against how common a sound is, half of it: likelihoods up to a constant.
        return np.maximum(out, -12) - 0.7 * share

    return hear


def through(like, states):
    """The best way through `states`, each `(sounds, may be left out, frames at least, cost of each frame past them)`:
    their edges, the sound heard in each, and the mean likelihood a frame."""
    first = np.cumsum([0] + [least for _, _, least, _ in states])
    of = np.repeat(np.arange(len(states)), np.diff(first))
    score = np.stack([like[:, sounds].max(1) for sounds, *_ in states], 1)[:, of]
    n, count = len(of), len(like)
    begin = [0] + ([first[1]] if states[0][1] else [])
    old = np.full(n, -np.inf)
    old[begin] = score[0, begin]
    came = np.zeros((count, n), np.int32)
    stay = np.full(n, np.inf)
    stay[first[1:] - 1] = [cost for *_, cost in states]
    # A state is entered from the one before, or over one that may be left out.
    over = np.full(n, -1)
    for k in range(2, len(states)):
        if states[k - 1][1]:
            over[first[k]] = first[k - 1] - 1
    some = over >= 0
    for t in range(1, count):
        ways = np.full((3, n), -np.inf)
        ways[0] = old - stay
        ways[1, 1:] = old[:-1]
        ways[2, some] = old[over[some]]
        pick = ways.argmax(0)
        came[t] = np.where(pick == 0, np.arange(n), np.where(pick == 1, np.arange(n) - 1, over))
        old = ways.max(0) + score[t]
    ends = [n - 1] + ([first[-2] - 1] if states[-1][1] else [])
    at = max(ends, key=lambda i: old[i])
    total, path = old[at] / count, np.zeros(count, int)
    for t in range(count - 1, -1, -1):
        path[t] = of[at]
        at = came[t, at]
    out = []
    for k, (sounds, *_) in enumerate(states):
        where = np.flatnonzero(path == k)
        if len(where):
            out.append((k, where[0] / 100, (where[-1] + 1) / 100, sounds[int(like[where][:, sounds].sum(0).argmax())]))
    return out, float(total)


QUIET = ([0], True, 3, 0.0)


def state(sign):
    """A sung vowel lasts 80 ms or more; a consonant 30, and each frame past them costs a little."""
    vowel = sign[0] in "aɑɛeəiɪoɔuʊʌæɜ"
    return [NUMBER[s] for s in LIKE.get(sign, sign).split()], False, 8 if vowel else 3, 0.0 if vowel else 0.1


def states_of(text):
    """A text's states, and each one's sign; silence may stand at every `|` and `_` and at the ends."""
    states, signs = [QUIET], [""]
    for word in text.replace(" _ ", "|").split("|"):
        for sign in word.split():
            states.append(state(sign))
            signs.append(sign)
        states.append(QUIET)
        signs.append("")
    return states, signs


def songs(split, material):
    for r in csv.DictReader(open(split)):
        r = list(r.values())
        name, path, who, song, use = r[0], r[1], r[2], r[4], r[8]
        if song in TEXTS and who != "f6" and use in ("train", "val", "test") and "spoken" not in name:
            yield name, Path(material) / path, TEXTS[song], use


def check(ask):
    hear = hearing(ask.net)
    off = {"hand labels never seen": [], "the same, 1.6 times as fast": []}
    for fast, name in zip((1.0, 1.6), off):
        for k, (_, out, wav, said, edges) in enumerate(labelled(ask.metadata, ask.wavs)):
            if not out or k % 5:
                continue
            x = resample_poly(read(wav), 100, round(100 * fast))
            found, _ = through(hear(x), [([NUMBER[s]], False, 2, 0.0) for s in said])
            off[name] += [abs(f[1] - e / fast) for f, e in zip(found[1:], edges[1:])]
    for file in ask.ours:
        said, edges = [], []
        for breath in json.loads(Path(file).with_suffix(".json").read_text()):
            held = [(a, b, p) for p, a, b in breath["consonants"]]
            vowels = [(at + 0.6 * over if at > 0 else breath["notes"][0][0], p) for p, at, over in breath["vowels"] if p and "̯" not in p]
            for at, p in vowels:
                # A vowel is heard from where the consonants before it let go.
                for a, b, _ in sorted(held):
                    at = b if b and a <= at + 0.02 < b + 0.02 else at
                held.append((at, 0, p))
            held.sort()
            said += [""] + [p for *_, p in held]
            edges += [held[0][0] - 0.1] + [a for a, *_ in held]
        states = [state(p) if p else QUIET for p in said]
        found, like = through(hear(read(file)), states)
        at = {f[0]: f[1] for f in found}
        each = [abs(at[k] - e) for k, (p, e) in enumerate(zip(said, edges)) if p and k in at]
        off[f"{file} ({like:.2f})"] = each
    for name, each in off.items():
        each = 1000 * np.array(each)
        print(f"{name}: {len(each)} edges, half within {np.median(each):.0f} ms, nine tenths within {np.percentile(each, 90):.0f}, over 50 ms {100 * np.mean(each > 50):.0f} %")


def floored(x):
    """`x` with a hum and hiss as quiet as a good room's, 50 dB under its loud parts at 100 Hz and 6 dB less each octave
    to 1.6 kHz."""
    loud = np.sqrt(np.mean(x[np.abs(x) > np.abs(x).max() / 10] ** 2))
    f = np.fft.rfftfreq(len(x), 1 / RATE)
    shape = 1 / np.clip(f, 100, 1600)
    y = np.fft.irfft(np.fft.rfft(np.random.default_rng(1).normal(size=len(x))) * shape, len(x))
    return x + y / np.sqrt(np.mean(y**2)) * loud * 10 ** (-46 / 20)


def told(ask):
    """How often the net's first choice among the consonants is the one that was sung, in songs it was never taught
    (`use` not "train") and in ours."""
    hear = hearing(ask.net)
    these = [NUMBER[s] for s in SOUNDS if s not in "SP ah ih ae iy ay aa eh ey uw ax aw er ow ao oy uh rr".split()]

    def judge(like, sounds, into):
        for p, a, b in sounds:
            if p[0] in "aɑɛeəiɪoɔuʊʌæɜʰ" or p in "çx" or b - a < 0.03:
                continue
            here = like[max(round(a * 100) - 1, 0) : round(b * 100) + 1][:, these].sum(0)
            right = [NUMBER[s] for s in LIKE.get(p, p).split()]
            first = these[int(here.argmax())]
            into.setdefault(p, []).append("" if first in right else SOUNDS[first])

    found = {}
    for file in sorted(Path(ask.out).glob("f*.json")):
        d = json.loads(file.read_text())
        if d["use"] != "train":
            row = next(r for r in csv.DictReader(open(ask.split)) if r["id"] == file.stem)
            judge(hear(read(Path(ask.material) / row["file"])), [(s["ipa"], s["at"], s["to"]) for s in d["sounds"] if s["ipa"]], found.setdefault("real women", {}))
    for file in ask.ours:
        # A recording has a floor, and the net knows no sound without: in each band the quietest tenth of real ones.
        judge(hear(floored(read(file))), [c for breath in json.loads(Path(file).with_suffix(".json").read_text()) for c in breath["consonants"]], found.setdefault(str(Path(file).parent), {}))
    for name, by in found.items():
        all_ = [x for each in by.values() for x in each]
        print(f"{name}: {100 * all_.count('') / len(all_):.0f} % of {len(all_)};", " ".join(f"{p} {x.count('')}/{len(x)} {','.join(y for y in x if y)[:24]};" for p, x in sorted(by.items())))


def all_songs(ask):
    """Twice: all sing a song in one rhythm, so in the second round no vowel is shorter than 0.4 of the share of the song
    that it has with most singers."""
    hear = hearing(ask.net)
    Path(ask.out).mkdir(parents=True, exist_ok=True)
    takes = [(name, use, texts, hear(read(wav))) for name, wav, texts, use in songs(ask.split, ask.material)]
    usual = {}
    for final in (False, True):
        shares = {}
        for name, use, texts, like in takes:
            each = []
            for text in texts:
                states, signs = states_of(text)
                if text in usual:
                    long = np.sum(like[:, 0] < like[:, 1:].max(1) - 1)
                    states = [(x, skip, max(least, int(0.4 * u * long)) if sign and least == 8 else least, cost) for (x, skip, least, cost), sign, u in zip(states, signs, usual[text])]
                each.append(through(like, states) + (text,))
            found, total, text = max(each, key=lambda x: x[1])
            signs = states_of(text)[1]
            long = np.zeros(len(signs))
            for k, a, b, _ in found:
                long[k] = b - a if signs[k] else 0
            shares.setdefault(text, []).append(long / long.sum())
            if final:
                sounds = [{"ipa": signs[k], "at": a, "to": b, "heard": int(h)} for k, a, b, h in found]
                (Path(ask.out) / f"{name}.json").write_text(json.dumps({"use": use, "like": total, "sounds": sounds}, ensure_ascii=False))
                print(name, use, f"{total:.2f}", *(f"{x[1]:.2f}" for x in each), flush=True)
        usual = {text: np.median(x, 0) for text, x in shares.items() if len(x) > 5}


def main():
    ask = argparse.ArgumentParser()
    does = ask.add_subparsers(dest="does", required=True)
    one = does.add_parser("teach")
    for name in ("metadata", "wavs", "net"):
        one.add_argument(name)
    one.add_argument("--songs", nargs=3)
    one.add_argument("--least", type=float, default=0.0)
    one.add_argument("--steps", type=int, default=6000)
    one.add_argument("--seed", type=int, default=1)
    one = does.add_parser("check")
    for name in ("metadata", "wavs", "net"):
        one.add_argument(name)
    one.add_argument("ours", nargs="*")
    one = does.add_parser("songs")
    for name in ("split", "material", "net", "out"):
        one.add_argument(name)
    one = does.add_parser("told")
    for name in ("split", "material", "net", "out"):
        one.add_argument(name)
    one.add_argument("ours", nargs="*")
    ask = ask.parse_args()
    {"told": told, "teach": teach, "check": check, "songs": all_songs}[ask.does](ask)


if __name__ == "__main__":
    main()
