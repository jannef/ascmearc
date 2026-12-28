"""A voice (`free`) as the game reads it (crates/ascmearc-neural/src/file.rs), and its artists' places in it: the same shares of the same singers as they have in the voice before.

    python voice_file.py CHECKPOINT-rest.pt OUT.net ARTISTS.toml LESSONS TODAY-rest.pt [TODAY.net]

What the voice is told beyond today's nine numbers is told as 0, so its columns are left out. With TODAY.net the writer is first held against the file that the game has, byte for byte.
OUT.net.json: each artist's place, and how far today's lay from what shares can make. No weights may enter the repository from here.
"""
import json
import struct
import sys
import tomllib

import numpy as np
import torch
from scipy.optimize import nnls

KNOWN = 9


def written(path):
    state = torch.load(path, map_location="cpu", weights_only=False)
    n = {k.split("trunk.")[1]: v.float() for k, v in state["net"].items() if "trunk." in k}
    told = len(state.get("told", ()))
    into = torch.cat([n["into.weight"][:, :KNOWN], n["into.weight"][:, KNOWN + told :]], 1)
    layers = len({k.split(".")[1] for k in n if k.startswith("near.")})
    parts = [into, n["into.bias"]]
    for k in range(layers):
        parts += [n[f"near.{k}.weight"][:, 0], n[f"near.{k}.bias"], n[f"norm.{k}.weight"], n[f"norm.{k}.bias"]]
        parts += [n[f"mix.{k}.{i}.{what}"] for i in (0, 2) for what in ("weight", "bias")]
    parts += [n["out.weight"], n["out.bias"]]
    half = np.concatenate([x.numpy().ravel() for x in parts]).astype("<f2")
    assert np.isfinite(half).all()
    data = b"NEUR" + struct.pack("<7I", 2, 1, 1, into.shape[1], into.shape[0], layers, len(n["out.bias"])) + half.tobytes()
    hash_ = 0xCBF29CE484222325
    for byte in data:
        hash_ = (hash_ ^ byte) * 0x100000001B3 & 0xFFFFFFFFFFFFFFFF
    rest = state.get("rest")
    print(path.split("/")[-1], "told", told, "speed", state.get("speed", 0.0), "rest", [round(float(x), 4) for x in rest])
    return data + struct.pack("<Q", hash_), n["who.weight"].numpy(), state["singers"]


def main():
    path, out, artists, lessons, today, *check = sys.argv[1:]
    old, was, singers = written(today)
    if check:
        print("the same file as the game's:", open(check[0], "rb").read() == old)
    data, now, same = written(path)
    assert singers == same, "the singers' order"
    open(out, "wb").write(data)
    found = {}
    for artist in tomllib.load(open(artists, "rb"))["artist"]:
        if artist["lessons"] != lessons:
            continue
        want = np.array(artist["voice"])
        shares, _ = nnls(np.r_[was.T, 30 * np.ones((1, len(was)))], np.r_[want, 30])
        shares /= shares.sum()
        off = float(np.abs(shares @ was - want).max())
        found[artist["id"]] = dict(voice=[round(float(x), 4) for x in shares @ now], off=round(off, 4))
        print(artist["id"], {singers[i]: round(float(x), 2) for i, x in enumerate(shares) if x > 0.01}, f"off {off:.4f}")
    json.dump(found, open(out + ".json", "w"))


if __name__ == "__main__":
    main()
