# The performer: a score sung as curves

A small network that gives a synthetic singer the living pitch, loudness, and brightness of a performance
from what a score knows (#4391, step A). It runs at development time only.

Results, with dates, are added below as they come. How to run it:

```
python3 -m venv venv && venv/bin/pip install torch numpy scipy      # BSD-3-Clause, BSD, BSD
venv/bin/python split.py MATERIAL MANIFESTS shared-features/split.csv
venv/bin/python measure.py MATERIAL shared-features/split.csv shared-features/curves
venv/bin/python align.py shared-features/split.csv shared-features
```

MATERIAL holds `vocalset/` (<https://zenodo.org/records/1442513>, CC BY 4.0, unpacked); MANIFESTS is the
folder with `woglinde.csv`, `woglinde_straight.csv`, and `wellgunde.csv` of the voice search (#4384).
