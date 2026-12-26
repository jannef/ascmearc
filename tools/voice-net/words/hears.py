"""Whether a listener who knows nothing of us makes out the words: a general speech recogniser (Whisper, Apache-2.0)
writes down what it hears in our own sentences.

    hears.py scores DIR                 sentences.txt as scores for words.py, one a sentence, in three melodies
    hears.py listen MODEL DIR...        each DIR/<n>.wav heard; the share of the words made out, for each DIR

`--texts trials.txt` is the set to tune on; sentences.txt is only for checking, and nothing is tuned on it.
"""

import argparse
import re
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
TUNES = ("G4 A4 B4 A4 C5 B4 A4 G4".split(), "C5 B4 A4 B4 G4 A4 B4 C5".split(), "A4 F4 G4 A4 B4 C5 A4 F4".split())


def sentences(file):
    for line in (HERE / file).read_text().splitlines():
        yield [x.strip() for x in line.split("|")]


def plain(text):
    return re.sub(r"[^a-zäöüß ]", "", text.lower().replace("-", " ")).split()


def missed(said, heard):
    """How few words must be changed, left out, or put in (Levenshtein)."""
    row = np.arange(len(heard) + 1)
    for i, a in enumerate(said, 1):
        new = [i]
        for j, b in enumerate(heard, 1):
            new.append(min(row[j] + 1, new[-1] + 1, row[j - 1] + (a != b)))
        row = np.array(new)
    return int(row[-1])


def main():
    ask = argparse.ArgumentParser()
    ask.add_argument("does", choices=["scores", "listen"])
    ask.add_argument("args", nargs="+")
    ask.add_argument("--texts", default="sentences.txt")
    ask = ask.parse_args()
    if ask.does == "scores":
        out = Path(ask.args[0])
        out.mkdir(parents=True, exist_ok=True)
        for k, (_, _, sung) in enumerate(sentences(ask.texts)):
            tune, each = TUNES[k % 3], sung.split()
            notes = [f"{tune[i % 8]}:{2 if i + 1 == len(each) else 0.75}={s}" for i, s in enumerate(each)]
            (out / f"{k:02}.txt").write_text("tempo 84\n" + " ".join(notes) + "\n")
        return
    import soundfile
    import torch
    from scipy.signal import resample_poly
    from transformers import WhisperForConditionalGeneration, WhisperProcessor

    torch.cuda.set_per_process_memory_fraction(2.4 / 16)
    ready = WhisperProcessor.from_pretrained(ask.args[0], local_files_only=True)
    model = WhisperForConditionalGeneration.from_pretrained(ask.args[0], local_files_only=True, use_safetensors=True, torch_dtype=torch.float16).cuda().eval()
    for folder in ask.args[1:]:
        lost, all_, lines = {"en": 0, "de": 0}, {"en": 0, "de": 0}, []
        for k, (tongue, text, _) in enumerate(sentences(ask.texts)):
            x, rate = soundfile.read(Path(folder) / f"{k:02}.wav")
            x = resample_poly(x, 16000, rate)
            given = ready(x, sampling_rate=16000, return_tensors="pt").input_features.cuda().half()
            with torch.no_grad():
                ids = model.generate(given, language=tongue, task="transcribe", num_beams=5, max_new_tokens=60)
            heard = ready.batch_decode(ids, skip_special_tokens=True)[0].strip()
            said = plain(text)
            bad = min(missed(said, plain(heard)), len(said))
            lost[tongue] += bad
            all_[tongue] += len(said)
            lines.append(f"   {bad}/{len(said)}  {text}  ->  {heard}")
        print(folder, " ".join(f"{t}: {100 * (1 - lost[t] / all_[t]):.0f} % of {all_[t]} words made out;" for t in lost if all_[t]))
        print("\n".join(lines), flush=True)


if __name__ == "__main__":
    main()
