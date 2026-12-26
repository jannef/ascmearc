"""Vowels from words that were sung, as lessons for a voice that knew five.

    python said.py takes SPLIT.csv RECORDINGS SONGS METADATA.jsonl WAVS OUT.pt [SHARD OF]    measured once, as material.py does
    python said.py train MATERIAL.pt SAID.pt START.pt OUT_DIR NAME SEED --ipa TOML [--trial TOML] [--steps N] [--hold FILE] [--without]

SONGS holds the labels `../words/align.py songs` writes; METADATA one speaker's, set by hand. Beside the five vowels a voice
learns `MORE`, each beginning as the table's mixture of the five, so that before the first step it sings as it did. Of each batch
`--songs` and `--his` excerpts are words, heard only where a vowel sounds. `--without`: the same steps on the old lessons alone, to compare.
"""
import argparse
import csv
import glob
import json
import math
import pathlib
import sys
import time
import zlib

HERE = pathlib.Path(__file__).resolve().parent
sys.path[1:1] = [str(HERE.parent / "words"), str(HERE.parent / "curves")]

import numpy as np
import torch

import hybrid
import material
import measure
import signs
import train
from measure import HOP, RATE

FIVE = 5
MORE = "ɑ æ ʌ ɔ ə ɛ ɪ i ʊ u e o a".split()
# The hand labels' names, and the share of its length in which a glide is still its first vowel.
NAMES = {"aa": ("ɑ", 1), "ae": ("æ", 1), "ah": ("ʌ", 1), "ao": ("ɔ", 1), "ax": ("ə", 1), "eh": ("ɛ", 1), "ih": ("ɪ", 1), "iy": ("i", 1), "uh": ("ʊ", 1),
         "uw": ("u", 1), "ey": ("e", 0.35), "ow": ("o", 0.35), "ay": ("a", 0.35), "aw": ("a", 0.35), "oy": ("ɔ", 0.35)}
FAST = (1.0, 1.2)  # one speaker as two: a shorter throat, sung higher
EDGE = 0.015  # s at a vowel's ends that are not heard


def widen():
    """From here on a voice has the inputs for `MORE`."""
    hybrid.VOWELS, hybrid.CONTROLS = FIVE + len(MORE), 4 + FIVE + len(MORE)


def grown(state, who, table):
    """A trained network's weights with inputs for `MORE` and places for new singers, each beginning amid those of `who`."""
    net = dict(state["net"])
    key = "net.trunk.into.weight" if "net.trunk.into.weight" in net else "net.trunk.into.0.weight"
    old, mix = net[key], torch.tensor([table.shares(sign) for sign in MORE], dtype=torch.float32)
    net[key] = torch.cat([old[:, : 4 + FIVE], old[:, 4 : 4 + FIVE] @ mix.T, old[:, 4 + FIVE :]], 1)
    places = net["net.trunk.who.weight"]
    net["net.trunk.who.weight"] = torch.cat([places] + [places[at].mean(0, keepdim=True) for at in who])
    return net


def song_vowels(found):
    for s in found["sounds"]:
        sign = s["ipa"].rstrip("\u032f")
        if sign in MORE:
            yield s["at"], s["to"], MORE.index(sign)


def hand_vowels(row):
    at = 0.0
    for name, long in zip(row["ph_seq"].split(), map(float, row["ph_dur"].split())):
        if name in NAMES:
            sign, share = NAMES[name]
            yield at, at + share * long, MORE.index(sign)
        at += long


def frames(vowels, count):
    """For each frame its vowel, between two the nearer; and whether it is heard."""
    t = np.arange(count) * HOP / RATE
    vowels = sorted(v for v in vowels if v[1] - v[0] > 0.06)
    if not vowels:
        return None
    ends = [(a[1] + b[0]) / 2 for a, b in zip(vowels, vowels[1:])]
    said = np.array([v[2] for v in vowels])[np.searchsorted(ends, t, side="right")]
    heard = np.zeros(count, bool)
    for a, b, _ in vowels:
        heard |= (t > a + EDGE) & (t < b - EDGE)
    return torch.tensor(said), torch.tensor(heard)


def measured(x, singer, part, name, vowels):
    x = torch.tensor(np.asarray(x, np.float32), device="cuda")[: 40 * RATE]
    if len(x) < 2.2 * RATE:
        return None
    f0, unlike = measure.yin(x)
    f0 = measure.refine(x, f0, rounds=3)
    level, bright = material.curves(x)
    found = frames(list(vowels), len(f0))
    if found is None:
        return None
    said, heard = found
    return {"id": name, "singer": singer, "part": part, "sound": (x * 32767).round().clamp(-32768, 32767).to(torch.int16).cpu(), "f0": f0.cpu(), "unlike": unlike.cpu(),
            "level": level[: len(f0)].cpu(), "bright": bright[: len(f0)].cpu(), "said": said, "heard": heard & (unlike < 0.25).cpu()}


def takes(ask):
    import soundfile
    from scipy.signal import resample_poly

    torch.cuda.set_per_process_memory_fraction(0.12)  # the card is shared
    out = []
    split = {r["id"]: r for r in csv.DictReader(open(ask.split))}
    for path in sorted(pathlib.Path(ask.songs).glob("*.json"))[ask.shard :: ask.of]:
        found, row = json.loads(path.read_text()), split[path.stem]
        assert row["singer"] != "f6" and row["part"] in ("train", "val", "test")
        if row["part"] == "test" or found["like"] < 0.8:
            continue
        x, rate = soundfile.read(pathlib.Path(ask.recordings) / row["file"], dtype="float32", always_2d=True)
        assert rate == RATE
        out.append(measured(x.mean(1), row["singer"], row["part"], path.stem, song_vowels(found)))
    print(sum(t is not None for t in out), "songs", flush=True)
    rows = [r for r in map(json.loads, open(ask.metadata)) if r["language"] == "en"][ask.shard :: ask.of]
    for k, row in enumerate(rows):
        tenth = zlib.crc32(row["recording_key"].encode()) % 10
        if tenth == 0:  # the words' tools judge on these
            continue
        name = "".join(c if c.isascii() and (c.isalnum() or c in "_#+-") else "_" for c in f"{row['speaker']}_{row['take']}")
        x, rate = soundfile.read(pathlib.Path(ask.wavs) / f"{name}.wav", dtype="float32", always_2d=True)
        fast = FAST[k % 2]
        x = resample_poly(x.mean(1), RATE // 100, round(rate * fast) // 100)
        out.append(measured(x, f"said{k % 2}", "val" if tenth == 1 else "train", name, [(a / fast, b / fast, v) for a, b, v in hand_vowels(row)]))
        if k % 500 == 0:
            print(k, len(rows), flush=True)
    out = [t for t in out if t is not None]
    torch.save(out, f"{ask.out}.{ask.shard}")
    print(len(out), "takes,", round(sum(int(t["heard"].sum()) for t in out) * HOP / RATE / 60, 1), "minutes of vowels")


class Said(train.Takes):
    """Words: the vowel of each frame, and where it is heard."""

    def __init__(self, takes, singers):
        super().__init__([t | {"vowel": "a"} for t in takes], singers)  # `cut` writes the frames' own over it
        self.said = torch.cat([t["said"] for t in takes]).cuda()
        self.heard = torch.cat([t["heard"] for t in takes]).float().cuda()
        self.his = torch.tensor([t["singer"].startswith("said") for t in takes])

    def words(self, songs, his, generator=None):
        room = (self.long - train.LONG).clamp(min=0).float()
        which = torch.cat([torch.multinomial(room * own, n, True, generator=generator) for own, n in ((~self.his, songs), (self.his, his)) if n])
        count = songs + his
        start = (torch.rand(count, generator=generator) * room[which]).long()
        real, given = self.cut(which, start, train.LONG)
        f = ((self.frame[which] + start)[:, None] + torch.arange(train.LONG)).cuda()
        one = torch.nn.functional.one_hot(self.said[f] + FIVE, hybrid.VOWELS).float().transpose(1, 2)
        # From one to the next in some 60 ms.
        one = torch.nn.functional.avg_pool1d(torch.nn.functional.pad(one, (6, 6), mode="replicate"), 13, 1).transpose(1, 2)
        return real, given[:4] + (one, given[5]), hybrid.up(self.heard[f], real.shape[1])


def level_with(said, old):
    """The one speaker was recorded at another gain: his takes, sound and level, are set beside the men's."""
    middle = lambda levels: float(torch.cat(levels).median())
    off = middle([t["level"] for t in old if t["singer"][0] == "m"]) - middle([t["level"][t["heard"]] for t in said if t["singer"] == "said0"])
    for t in said:
        if t["singer"].startswith("said"):
            here = min(off, 20 * math.log10(32767 / max(1, int(t["sound"].abs().max()))))
            t["level"] = t["level"] + here
            t["sound"] = (t["sound"].float() * 10 ** (here / 20)).round().to(torch.int16)
    print(f"the one speaker is set {off:.1f} dB higher", flush=True)


def learn(ask):
    torch.manual_seed(ask.seed)
    torch.cuda.set_per_process_memory_fraction(ask.memory / 16)  # the card is shared
    state = torch.load(ask.start, map_location="cpu")
    held = set(ask.hold.read_text().split()) if ask.hold else set()
    old = [t for part in sorted(glob.glob(ask.material + ".*")) for t in torch.load(part)]
    kin = {t["id"] for t in old if t["group"] in held}  # songs too
    old = [t for t in old if t["id"] not in kin]
    for t in old:
        if t.get("scale") != "shared":
            t["level"] = t["level"] + hybrid.ZERO
    said = [t for part in sorted(glob.glob(ask.said + ".*")) for t in torch.load(part) if t["id"] not in kin]
    level_with(said, [t for t in old if t["part"] == "train"])
    known = list(state["singers"])
    singers = known + ["said0", "said1"]
    widen()
    voice = hybrid.Voice(state["kind"], len(singers), *(state[k] for k in ("chance", "press", "still", "airy", "reach", "ceiling"))).cuda()
    sex = lambda s: [k for k, name in enumerate(known) if name[0] == s]
    voice.load_state_dict(grown(state, (sex("m"), sex("f")), signs.Table(ask.ipa, ask.trial)))
    voice.guard = ask.guard
    part = lambda takes, p: [t for t in takes if t["part"] == p]
    notes, check = (train.Takes(part(old, p), singers) for p in ("train", "val"))
    words, trial = (Said(part(said, p), singers) for p in ("train", "val"))
    del old, said
    generator = torch.Generator().manual_seed(0)
    exam = [check.draw(16, generator) + (1.0,) for _ in range(8)]
    look = [trial.words(4, 12, generator) for _ in range(6)]
    adam = torch.optim.AdamW(voice.parameters(), ask.rate, (0.8, 0.99), weight_decay=1e-4)
    kept = {k: v.detach().clone() for k, v in voice.state_dict().items()}
    out = pathlib.Path(ask.out)
    out.mkdir(parents=True, exist_ok=True)
    begun, total, dead, leaps = time.time(), 0.0, 0, 0

    def judged(step):
        now = {k: v.clone() for k, v in voice.state_dict().items()}
        voice.load_state_dict(kept)
        voice.eval()
        far = []
        with torch.no_grad():
            torch.manual_seed(1)
            for those in (exam, look):
                each = []
                for real, given, heard in those:
                    a, b = voice(*given, twice=True)
                    each.append(float(hybrid.distance(a * heard, real * heard, b * heard)))
                far.append(sorted(each)[len(each) // 2])  # the middle: one leap would drown a mean
        torch.manual_seed(ask.seed * 1000003 + step)
        torch.save(state | {"net": {k: v.cpu() for k, v in kept.items()}, "singers": singers, "step": step, "more": MORE, "validation": far[0]}, out / f"{ask.name}.pt")
        voice.load_state_dict(now)
        voice.train()
        print(step, round(time.time() - begun), "training", round(total / 500, 4), "old lessons", round(far[0], 4), "words", round(far[1], 4), "leaps left out", leaps, flush=True)

    judged(0)
    for step in range(1, ask.steps + 1):
        if step % 500 == 1 and step > 1:
            judged(step - 1)
            total = 0.0
        # In the last fifth the rate falls to a tenth.
        late = max(0.0, (step / ask.steps - 0.8) / 0.2)
        for group in adam.param_groups:
            group["lr"] = ask.rate * min(1, step / 500) * 0.1**late
        real, given = notes.draw(ask.batch if ask.without else ask.batch - ask.songs - ask.his)
        heard = torch.ones_like(real)
        if not ask.without:
            more, those, where = words.words(ask.songs, ask.his)
            real, heard = torch.cat([real, more]), torch.cat([heard, where])
            given = tuple(torch.cat([a, b]) for a, b in zip(given, those))
        ours, other = (y * heard for y in voice(*given, twice=True))
        real = real * heard
        near = hybrid.distance(ours, real, other)
        if near > 4:  # a rare draw leaps by up to 170 dB (`README.md`); it teaches nothing
            leaps += 1
            del ours, other, near  # or its slopes' memory waits through the next step
            continue
        loss = near + hybrid.movement(ours, real, other)
        adam.zero_grad()
        loss.backward()
        if not torch.isfinite(torch.nn.utils.clip_grad_norm_(voice.parameters(), 5.0)):
            dead += 1
            print("step", step, "skipped: not finite", flush=True)
            if dead >= 20:
                raise SystemExit("BROKEN: 20 steps were not finite")
            continue
        adam.step()
        total += near.item()
        with torch.no_grad():
            for k, v in voice.state_dict().items():
                if v.is_floating_point():
                    kept[k].lerp_(v, 1 - min(0.999, step / (step + 100)))
    judged(ask.steps)


def main():
    ask = argparse.ArgumentParser()
    does = ask.add_subparsers(dest="does", required=True)
    one = does.add_parser("takes")
    for name in ("split", "recordings", "songs", "metadata", "wavs", "out"):
        one.add_argument(name)
    one.add_argument("shard", type=int, nargs="?", default=0)
    one.add_argument("of", type=int, nargs="?", default=1)
    one = does.add_parser("train")
    for name in ("material", "said", "start", "out", "name"):
        one.add_argument(name)
    one.add_argument("seed", type=int)
    one.add_argument("--ipa", required=True)
    one.add_argument("--trial")
    one.add_argument("--without", action="store_true")
    one.add_argument("--guard", action="store_true", help="as in `train.py`: give it if START learned with it")
    one.add_argument("--hold", type=pathlib.Path, help="a file of groups of takes to leave unlearned")
    one.add_argument("--steps", type=int, default=8000)
    one.add_argument("--rate", type=float, default=5e-4)
    one.add_argument("--batch", type=int, default=16)
    one.add_argument("--memory", type=float, default=5.0, help="GB at most")
    one.add_argument("--songs", type=int, default=3, help="excerpts of songs in a batch")
    one.add_argument("--his", type=int, default=2, help="excerpts of the one speaker")
    ask = ask.parse_args()
    takes(ask) if ask.does == "takes" else learn(ask)


if __name__ == "__main__":
    main()
