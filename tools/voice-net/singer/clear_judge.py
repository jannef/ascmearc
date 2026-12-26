"""Judges `clear.py`'s runs by the rule written before them (`../words/README.md`).

    python clear_judge.py sing  OUT FREE.pt PLAIN.pt PERFORMER SHARED NEW.pt...            the 64 lines, today's way and the new
    python clear_judge.py sound OUT FREE.pt PLAIN.pt PERFORMER SHARED NEW.pt... MATERIAL.pt    2, 3, and 4 of the rule
    python clear_judge.py words OUT WHISPER ENGLISH_LETTERS GERMAN_LETTERS                 1 of the rule
"""
import glob
import json
import re
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path[1:1] = [str(HERE.parent / "words"), str(HERE.parent / "curves")]

import numpy as np
import soundfile
import torch

LINES = [[x.strip() for x in line.split("|")] for line in (HERE.parent / "words/clear.txt").read_text().splitlines()]
WOMEN = ("woglinde", "wellgunde", "flosshilde")
ASKED = [("küsst", "kʰʏst"), ("Paar", "pʰar"), ("Stern", "ʃtɛrn"), ("webendem", "ve bən dəm")]  # sung and told, and decide nothing
TUNE = (0, 2, 4, 2, 5, 4, 2, 0)
EDGES = [80, 350, 700, 1200, 1900, 2800, 4000, 6000]  # Hz, seven bands


def score(ipa, key):
    names, parts = "C C# D D# E F F# G G# A A# B".split(), ipa.split()
    keys = [key + TUNE[k % len(TUNE)] for k in range(len(parts) - 1)] + [key]
    return "tempo 84\n" + " ".join(f"{names[k % 12]}{k // 12 - 1}:{2 if n == len(parts) - 1 else 0.75}={p}" for n, (k, p) in enumerate(zip(keys, parts))) + "\n"


class Stage:
    """Today's voice (0) and the new ones (1...), as any of our singers."""

    def __init__(self, free, plain, performer, shared, *new):
        import signs
        import words
        from judge import open_net
        from phrases import knows
        from sing import OURS, load, place

        torch.cuda.set_per_process_memory_fraction(2.5 / 16)
        self.table = signs.Table(HERE.parents[2] / "assets/data/sounds/ipa.toml", HERE.parent / "words/trial.toml")
        self.voices = [load(p)[0] for p in (free, *new)]
        _, self.singers = load(free)
        self.net = open_net(performer, len(knows(np.array([[0, 50, 60.0]]), 50, "ah", "vibrato")[0][0]), "cpu")
        self.lips = {n: words.Singer(plain, shared, OURS[n]["who"], beyond=True) for n in (*WOMEN, "wotan")}
        self.place = {n: place(OURS[n]["who"], self.singers) for n in self.lips}
        self.ours = OURS

    def voice(self, which, name):
        voice, one = self.voices[which], self.ours[name]
        voice.net.size, voice.stray, voice.heat, voice.breath, voice.colour = one.get("size", 1.0), 0.0, 1.0, one.get("breath", 0.0), None
        return voice

    def sing(self, which, name, text, seed):
        """0 has the plain mouth's colour; the others ask only themselves."""
        import signs
        import sung_words
        import words
        from measure import HOP, RATE

        voice, lips = self.voice(which, name), self.lips[name]
        breaths = signs.lay(signs.read(text), self.table)
        x = np.zeros(int((breaths[-1].end + 0.8) * RATE))
        for k, laid in enumerate(breaths):
            begin, key, level, bright, said = words.curves(laid, self.net, self.ours[name]["performer"], "vibrato", seed + k)
            torch.manual_seed(seed + k)
            p = lips.numbers(key, level, bright, said)
            given = [440 * 2 ** ((key - 69) / 12), np.maximum(level + said @ lips.usual[:, 0], -34), bright + said @ lips.usual[:, 1], said]
            if which:
                given[3] = words.shares(laid, begin + np.arange(len(said)) * HOP / RATE, voice.more)
            y = sung_words.sung(voice, self.place[name], p, [tensor(g) for g in given], laid, begin, lips.short, seed + k, colour=None if which else self.ours["colour"])
            assert np.isfinite(y).all(), "the voice is no number"
            at = int(begin * RATE)
            y, at = y[max(-at, 0) :], max(at, 0)
            x[at : at + len(y)] += y[: len(x) - at]
        return x

    def held(self, which, name, sign, key, frames=300):
        """One vowel, held: seven bands, dB of the whole."""
        import sung_words

        voice, lips = self.voice(which, name), self.lips[name]
        mix = np.repeat(np.array(self.table.shares(sign))[None], frames, 0)
        p = lips.numbers(np.full(frames, float(key)), np.zeros(frames), np.zeros(frames), mix)
        own = np.repeat(np.eye(5 + len(voice.more))[5 + voice.more.index(sign)][None], frames, 0) if which else mix
        given = [np.full(frames, 440 * 2 ** ((key - 69) / 12)), np.maximum(mix @ lips.usual[:, 0], -34), mix @ lips.usual[:, 1], np.ones(frames), own]
        voice.colour = None if which else sung_words.coloured(p, self.ours["colour"], tensor(mix)[0])
        return middle(voice, [tensor(g) for g in given], self.place[name])


def tensor(y):
    return torch.tensor(np.asarray(y), dtype=torch.float32, device="cuda")[None]


def bands(x, rate=48000):
    """[frames of 5 ms, 7] powers."""
    x = torch.as_tensor(np.asarray(x), dtype=torch.float32, device="cuda")
    p = torch.stft(x, 1024, 240, window=torch.hann_window(1024, device="cuda"), return_complex=True).abs().square().T
    hertz = torch.linspace(0, rate / 2, 513, device="cuda")
    return torch.stack([p[:, (hertz >= a) & (hertz < b)].sum(1) for a, b in zip(EDGES, EDGES[1:])], 1) + 1e-9


def middle(voice, given, who):
    torch.manual_seed(1)
    with torch.no_grad():
        y = voice(*given, who, start=torch.zeros(1, device="cuda"))[0]
    voice.colour = None
    b = bands(y.cpu().numpy())[60:-20].mean(0)
    return (10 * torch.log10(b / b.sum())).cpu().numpy()


def sing(stage, out):
    out.mkdir(parents=True, exist_ok=True)
    lines = [(f"{k:02}", ipa) for k, (_, _, ipa) in enumerate(LINES)] + [(f"asked{k}", ipa) for k, (_, ipa) in enumerate(ASKED)]
    for n, (mark, ipa) in enumerate(lines):
        for name, key in ((WOMEN[n % 3], 67 if n % 3 < 2 else 60), ("wotan", 50)):
            for seed in range(1, len(stage.voices)):
                for which in (0, seed):  # each new voice beside today's on the same draw
                    file = out / f"{mark}-{name[:2]}-{'new' if which else 'now'}-{seed}.wav"
                    if not file.exists():
                        soundfile.write(file, stage.sing(which, name, score(ipa, key), seed).astype(np.float32), 48000, subtype="FLOAT")
        print(mark, flush=True)


def told(text, holds):
    print(text, "HOLDS" if holds else "FAILS", flush=True)


def sound(stage, out, material):
    import hybrid
    import train

    new = range(1, len(stage.voices))
    print("2. Each vowel from today's, dB over seven bands, the mean of the runs: a woman low, middle, high; the bass the same")
    worst = 0
    for sign in stage.voices[1].more:
        row = []
        for name, keys in ((WOMEN[0], (60, 67, 76)), ("wotan", (43, 50, 60))):
            for key in keys:
                now = stage.held(0, name, sign, key)
                row.append(np.mean([np.abs(stage.held(w, name, sign, key) - now).mean() for w in new]))
        worst = max(worst, *row)
        print(f"   {sign:3}", *(f"{x:.2f}" for x in row), flush=True)
    told(f"   the worst {worst:.2f}, at most 1.0:", worst <= 1)

    takes = [t for part in sorted(glob.glob(material + ".*")) for t in torch.load(part) if t["part"] == "val"]
    for t in takes:
        if t.get("scale") != "shared":
            t["level"] = t["level"] + hybrid.ZERO
    check, dice = train.Takes(takes, stage.singers), torch.Generator().manual_seed(0)
    exam = [check.draw(8, dice) for _ in range(32)]
    far, profiles = [], []
    for voice in stage.voices:  # as they learned: no singer of ours, all of the chance, nothing laid on by hand
        voice.colour, voice.net.size, voice.stray, voice.heat, voice.breath, voice.rest, voice.beyond = None, 1.0, 1.0, 1.0, 0.0, 0.0, None
        torch.manual_seed(1)
        with torch.no_grad():
            each = [float(hybrid.distance(a, real, b)) for real, given in exam for a, b in [voice(*given, twice=True)]]
        far.append(float(np.median(each)))
        voice.stray = 0.0
        rows = []
        for k, s in enumerate(stage.singers):
            who = torch.nn.functional.one_hot(torch.tensor([k]), len(stage.singers)).float().cuda()
            flat = lambda x: np.full(200, float(x))
            rows.append(np.concatenate([middle(voice, [tensor(g) for g in (flat(440 * 2 ** ((key - 69) / 12)), flat(20), flat(-13), flat(1), np.eye(5)[[v] * 200])], who) for v in range(5) for key in ((62, 69) if s[0] == "f" else (48, 57))]))
        profiles.append(np.array(rows))
    more = np.mean(far[1:]) / far[0] - 1
    told(f"3. Real takes held back, the distance: {' '.join(f'{x:.4f}' for x in far)}, {100 * more:+.1f} %, at most 2:", more <= 0.02)
    was, drift = profiles[0], []
    for k, s in enumerate(stage.singers):
        way = np.mean([was[j] for j, o in enumerate(stage.singers) if o[0] == s[0] and j != k], 0) - was[k]
        drift.append(np.mean([(now[k] - was[k]) @ way / (way @ way) for now in profiles[1:]]))
    told(f"   each singer's way to the mean of the others: {' '.join(f'{s} {100 * d:+.0f}' for s, d in zip(stage.singers, drift))} %, at most 10:", max(drift) <= 0.1)

    leaps = {}
    for which in ("now", "new"):
        course = []
        for file in sorted(out.glob(f"[0-9]*-{which}-*.wav")):
            b = bands(soundfile.read(file)[0])
            loud = 10 * torch.log10(b.sum(1))
            here = loud > loud.max() - 35
            b = torch.cat([loud[:, None], 10 * torch.log10(b)], 1)
            course.append((b[6:] - b[:-6]).abs()[here[6:] & here[:-6]].cpu())
        leaps[which] = np.quantile(torch.cat(course).numpy(), 0.999, axis=0)
    over = leaps["new"] - leaps["now"]
    told(f"4. Change over 30 ms, the 99.9th hundredth, dB, the whole and seven bands: today {leaps['now'].round(1)} new {leaps['new'].round(1)}, at most 1 more:", over.max() <= 1)


def words(out, whisper, english, german):
    from scipy.signal import resample_poly
    from transformers import Wav2Vec2FeatureExtractor, Wav2Vec2ForCTC, WhisperForConditionalGeneration, WhisperProcessor

    torch.cuda.set_per_process_memory_fraction(3.0 / 16)
    here = dict(local_files_only=True)
    ask = WhisperProcessor.from_pretrained(whisper, **here)
    ear = WhisperForConditionalGeneration.from_pretrained(whisper, use_safetensors=True, dtype=torch.float16, **here).cuda().eval()
    letters = {t: (Wav2Vec2FeatureExtractor.from_pretrained(m, **here), Wav2Vec2ForCTC.from_pretrained(m, dtype=torch.float16, **here).cuda().eval(), json.load(open(f"{m}/vocab.json"))) for t, m in (("en", english), ("de", german))}

    def judged(file, tongue, text):
        x = resample_poly(soundfile.read(file)[0], 1, 3)
        x = (0.1 * x / np.sqrt((x**2).mean())).astype(np.float32)
        ask.tokenizer.set_prefix_tokens(language=tongue, task="transcribe", predict_timestamps=False)
        ids = torch.tensor([ask.tokenizer(text + ".").input_ids]).cuda()
        front, net, known = letters[tongue]
        with torch.no_grad():
            p = ear(input_features=ask(x, sampling_rate=16000, return_tensors="pt").input_features.cuda().half(), decoder_input_ids=ids[:, :-1]).logits.float().log_softmax(-1)
            q = net(front(x, sampling_rate=16000, return_tensors="pt").input_values.cuda().half()).logits.float().log_softmax(-1)
        plain = re.sub("[^A-Z' ]", "", text.upper()) if tongue == "en" else re.sub("[^a-zäöü ]", "", text.lower().replace("ß", "ss"))
        said = torch.tensor([known[c] for c in plain.replace(" ", "|")]).cuda()
        lost = torch.nn.functional.ctc_loss(q.transpose(0, 1), said[None], torch.tensor([q.shape[1]]), torch.tensor([len(said)]), blank=known.get("<pad>", 0), reduction="sum")
        return float(p[0].gather(-1, ids[0, 1:, None])[3:-1, 0].mean()), -float(lost) / len(said)

    lines = [(f"{k:02}", t, text) for k, (t, text, _) in enumerate(LINES)] + [(f"asked{k}", "de", text) for k, (text, _) in enumerate(ASKED)]
    apart = {}
    for mark, tongue, text in lines:
        apart[mark] = [np.array([judged(f, tongue, text) for f in sorted(out.glob(f"{mark}-*-{w}-*.wav"))]) for w in ("now", "new")]
    print("1. Words, the new less today's, by the line")
    for tongue in ("de", "en"):
        d = np.array([(apart[m][1] - apart[m][0]).mean(0) for m, t, _ in lines if t == tongue and not m.startswith("asked")])
        for j, judge in enumerate(("Whisper", "letters")):
            mean, error = d[:, j].mean(), d[:, j].std(ddof=1) / len(d) ** 0.5
            told(f"   {tongue} {judge:8} {mean:+.3f} +- {error:.3f}", mean > -2 * error)
    for m, _, text in lines[-len(ASKED) :]:
        print(f"   {text:10} today", apart[m][0].mean(0).round(2), "new", apart[m][1].mean(0).round(2))
    (out / "words.json").write_text(json.dumps({m: [x.tolist() for x in v] for m, v in apart.items()}))


if __name__ == "__main__":
    does, out, *rest = sys.argv[1:]
    if does == "words":
        words(Path(out), *rest)
    elif does == "sing":
        sing(Stage(*rest), Path(out))
    else:
        sound(Stage(*rest[:-1]), Path(out), rest[-1])
