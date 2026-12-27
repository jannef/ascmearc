"""The second judge: wav2vec 2.0 (Apache-2.0), which spells by letters and knows no language model.

    sure2.py MODEL TEXTS OLD NEW...     as sure.py: the log probability of the sung text's letters, a letter's mean
"""
import glob, re, sys
from pathlib import Path
import numpy as np, soundfile, torch
from scipy.signal import resample_poly
from transformers import Wav2Vec2FeatureExtractor, Wav2Vec2ForCTC
import json


class Judge:
    def __init__(self, model, memory=2.4):
        torch.cuda.set_per_process_memory_fraction(memory / 16)
        self.ready = Wav2Vec2FeatureExtractor.from_pretrained(model, local_files_only=True)
        self.net = Wav2Vec2ForCTC.from_pretrained(model, local_files_only=True).cuda().eval()
        self.letters = json.load(open(Path(model) / "vocab.json"))

    def __call__(self, path, text):
        x, rate = soundfile.read(path)
        x = x.mean(1) if x.ndim > 1 else x
        given = self.ready(resample_poly(x, 16000, rate), sampling_rate=16000, return_tensors="pt", return_attention_mask=True)
        with torch.no_grad():
            p = self.net(given.input_values.cuda(), attention_mask=given.attention_mask.cuda()).logits.float().log_softmax(-1)
        said = torch.tensor([self.letters[c] for c in re.sub(r"[^A-Z' ]", "", text.upper()).replace(" ", "|")]).cuda()
        lost = torch.nn.functional.ctc_loss(p.transpose(0, 1), said[None], torch.tensor([p.shape[1]]), torch.tensor([len(said)]), blank=self.letters["<pad>"], reduction="sum")
        back = {v: k for k, v in self.letters.items()}
        best = p[0].argmax(-1).unique_consecutive().tolist()
        return -float(lost) / len(said), "".join(back[k] for k in best if k != self.letters["<pad>"]).replace("|", " ")


if __name__ == "__main__":
    model, texts, *names = sys.argv[1:]
    judge = Judge(model)
    said = [[x.strip() for x in line.split("|")][:2] for line in open(texts).read().splitlines()]
    all_ = {}
    for name in names:
        seeds = sorted(d for d in glob.glob(name + "-[0-9]*") if d[len(name) + 1 :].isdigit())
        all_[name] = np.array([[judge(f"{d}/{k:02}.wav", t)[0] for k, (tongue, t) in enumerate(said) if tongue == "en"] for d in seeds])
        line = f"{name.split('/')[-1]:14} seeds {len(seeds)}  mean {all_[name].mean():.3f}  by seed " + " ".join(f"{v:.2f}" for v in all_[name].mean(1))
        if name != names[0]:
            n = min(len(all_[name]), len(all_[names[0]]))
            off = all_[name][:n] - all_[names[0]][:n]
            per = off.mean(0)
            line += f"   against the first {off.mean():+.3f} +- {per.std(ddof=1) / np.sqrt(len(per)):.3f}, better in {(off.mean(1) > 0).sum()} of {n} seeds, {(per > 0).sum()} of {len(per)} sentences"
        print(line, flush=True)
