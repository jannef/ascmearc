# The generators, step by step

The real generators at work, one frame per step ([mapgen.md](../mapgen.md)). Yellow marks the
cells a step changed; red, green, or magenta marks are plans and picks. The `ascmearc` campaign,
seed 7, unless said; a `pipeline-` GIF is the whole floor in the code's order, the other the
generator alone.

- Rooms, `banfeld:1`: [pipeline](pipeline-rooms.gif), [generator](rooms.gif), [loops](loops.gif).
- Automata caves, as `wyrtholm:1` was: [pipeline](pipeline-caves.gif), [generator](caves.gif); deep water,
  `wyrtholm:3` seed 10: [deep-water](deep-water.gif).
- Branching caves, as the showcase's `depths:5` was: [pipeline](pipeline-branching-caves.gif),
  [generator](branching-caves.gif).
- Tunnels, as `cealdhlaw:4` was: [pipeline](pipeline-tunnels.gif), [generator](tunnels.gif).
- Passage, as `utgang:2` was: [pipeline](pipeline-passage.gif), [generator](passage.gif).
- Minster, `fennmynster:6`: [pipeline](pipeline-minster.gif), [generator](minster.gif),
  [ruin](ruin.gif).
- Mines, `fyrdelf:10`: [pipeline](pipeline-mines.gif), [generator](mines.gif); `fyrdelf:1`:
  [hidden-caves](hidden-caves.gif), [veins](veins.gif).
- Tower, `drytorr_tower:2`: [pipeline](pipeline-tower.gif), [generator](tower.gif).
- Castle, `heretogaburg:3`: [pipeline](pipeline-castle.gif), [generator](castle.gif); its roof,
  `heretogaburg:8`: [pipeline](pipeline-castle-roof.gif), [generator](castle-roof.gif).
- Endless floor with seals, `grundleas:5`: [pipeline](pipeline-endless.gif), [seals](seals.gif).
- A road square, `local:66,28`: [pipeline](pipeline-surface.gif).
- The overworld's water: [drainage](drainage.gif) (the fall), [river-course](river-course.gif);
  `local:60,41`: [river-bands](river-bands.gif); `local:66,30`: [streams](streams.gif),
  [shallows](shallows.gif).
- Lands: forest `local:59,25`: [land-cover](land-cover.gif), [forest-trails](forest-trails.gif);
  grassland `local:60,30`: [open-land](open-land.gif); hills `local:46,29`: [hills](hills.gif),
  [join](join.gif); swamp `local:67,43`: [swamp-channels](swamp-channels.gif); farmland
  `local:21,30`: [farmland](farmland.gif).
- Built and cut: `local:52,28`: [roads](roads.gif); `local:52,29`: [steading](steading.gif);
  the pass `local:12,28`: [pass](pass.gif); `rock:81,11,0`: [rock-chunk](rock-chunk.gif).

To regenerate them: the branch `mapgen-gifs-instrumentation`, local on the owner's Mac (never
pushed), holds the instrumented generators and the renderer; rebase it onto `main`, run
`GIFREC_DIR=/tmp/frames cargo test -p ascmearc-core --lib gifrec_ -- --nocapture`, then
`python3 ops/mapgen-gifs/make.py /tmp/frames docs/dev/mapgen-gifs` (that branch's
`ops/mapgen-gifs/README.md` has the details).
