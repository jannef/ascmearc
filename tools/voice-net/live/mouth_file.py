"""A mouth (`plain`) as the game reads it, and its artists' places and throats. mouthfile.py CHECKPOINT OUT CAST.toml TODAY.pt [TODAY.net]"""
import sys, struct, tomllib, json, numpy as np, torch
from pathlib import Path
sys.path[0:0] = [str(Path(__file__).parents[1] / d) for d in ("singer", "words", "curves")]
import mouth
from sing import load
path, out, cast, today, *check = sys.argv[1:]
def parts(p): s = torch.load(p, map_location="cpu", weights_only=False); return s, {k: v.float().numpy() for k, v in s["net"].items()}
s, n = parts(path); t0, n0 = parts(today); assert s["singers"] == t0["singers"], "the singers' order"
pre = next(k for k in n if k.endswith("who.weight"))[: -len("who.weight")]; g = lambda k, m=n: m[pre + k]
told = len(s.get("told", ())); into = np.delete(g("into.0.weight"), range(9, 9 + told), 1)  # told nothing: 0
all_ = [into, g("into.0.bias")]
for l in (0, 1):
    for way in ("", "_reverse"):
        all_ += [g(f"run.{w}_{side}_l{l}{way}") for side in ("ih", "hh") for w in ("weight", "bias")]
all_ += [g("out.weight"), g("out.bias")]
place, nodes = g("who.weight").shape[1], into.shape[0]
data = b"NEUR" + struct.pack("<5I", 2, 1, 3, place, nodes) + b"".join(np.asarray(x, "<f2").tobytes() for x in all_)
h = 0xCBF29CE484222325
for b in data: h = (h ^ b) * 0x100000001B3 & 0xFFFFFFFFFFFFFFFF
data += struct.pack("<Q", h); open(out, "wb").write(data); print("told, place, nodes, bytes:", told, place, nodes, len(data))
if check: print("the same file as the game's:", open(check[0], "rb").read() == data)
E0, E1 = n0[pre + "who.weight"], g("who.weight"); voice, _ = load(path); res = {}
from scipy.optimize import nnls
for a in tomllib.load(open(cast, "rb"))["artist"]:
    want = np.array(a["mouth"]); w, off = nnls(np.r_[E0.T, 30 * np.ones((1, len(E0)))], np.r_[want, 30]); who = torch.tensor(w / w.sum(), dtype=torch.float32)[None]
    f = {}
    for k, v in enumerate(("a", "ɛ", "i", "o", "u") if "ɛ" in mouth.ALTO else list(mouth.ALTO)):
        lv, br = a["usual"][k]; T = lambda x: torch.full((1, 200), float(x)); said = torch.eye(5)[[k] * 200][None]; f0 = T(440 * 2 ** (-2 / 12))
        with torch.no_grad(): p = voice.net.numbers(voice.controls(f0, T(lv), T(br), T(1), said), f0, T(lv), who)
        f[v] = p["freq"][0, 100].tolist()
    res[a["id"]] = dict(mouth=[round(float(x), 4) for x in (who.numpy() @ E1)[0]], throat=round(mouth.throat(f), 4))
    print(a["id"], "shares", {s["singers"][i]: round(float(x), 2) for i, x in enumerate(who[0]) if x > 0.01}, "off %.4f" % off, "| throat", res[a["id"]]["throat"], "in the file", a["throat"], "| place as in the file, most off %.4f" % np.abs(who.numpy() @ E0 - want).max())
json.dump(res, open(out + ".json", "w"))
