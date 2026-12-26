"""How probable a speech recogniser finds the words that were sung: steadier than counting those it writes down.

    sure.py MODEL TEXTS OLD NEW...      each a folder's name without its seed: OLD-1, OLD-2...

For each sung sentence the mean log probability of the true text's tokens; then NEW against OLD, sentence by sentence and
seed by seed: the mean difference, its standard error over sentences, and in how many seeds it is above nothing."""
import glob, sys
from pathlib import Path
import numpy as np, soundfile, torch
from scipy.signal import resample_poly
from transformers import WhisperForConditionalGeneration, WhisperProcessor

model, texts, *names = sys.argv[1:]
torch.cuda.set_per_process_memory_fraction(2.4 / 16)
ready = WhisperProcessor.from_pretrained(model, local_files_only=True)
net = WhisperForConditionalGeneration.from_pretrained(model, local_files_only=True, use_safetensors=True, dtype=torch.float16).cuda().eval()
said = [[x.strip() for x in line.split("|")][:2] for line in open(texts).read().splitlines()]


def sure(folder):
    out = []
    for k, (tongue, text) in enumerate(said):
        x, rate = soundfile.read(Path(folder) / f"{k:02}.wav")
        given = ready(resample_poly(x, 16000, rate), sampling_rate=16000, return_tensors="pt").input_features.cuda().half()
        ready.tokenizer.set_prefix_tokens(language=tongue, task="transcribe", predict_timestamps=False)
        ids = torch.tensor([ready.tokenizer(text + ".").input_ids]).cuda()
        with torch.no_grad():
            p = net(input_features=given, decoder_input_ids=ids[:, :-1]).logits.float().log_softmax(-1)
        each = p[0].gather(-1, ids[0, 1:, None])[:, 0]
        out.append(float(each[3:-1].mean()))  # the text itself, without the four that name the task, and the end
    return out


all_ = {}
for name in names:
    seeds = sorted(d for d in glob.glob(name + "-[0-9]*") if d[len(name) + 1 :].isdigit())
    all_[name] = np.array([sure(d) for d in seeds])
    line = f"{name.split('/')[-1]:14} seeds {len(seeds)}  mean {all_[name].mean():.3f}  by seed " + " ".join(f"{v:.2f}" for v in all_[name].mean(1))
    if name != names[0]:
        n = min(len(all_[name]), len(all_[names[0]]))
        off = all_[name][:n] - all_[names[0]][:n]
        per = off.mean(0)
        line += f"   against the first {off.mean():+.3f} +- {per.std(ddof=1) / np.sqrt(len(per)):.3f}, better in {(off.mean(1) > 0).sum()} of {n} seeds, {(per > 0).sum()} of {len(per)} sentences"
    print(line, flush=True)
