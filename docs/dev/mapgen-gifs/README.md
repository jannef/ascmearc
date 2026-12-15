# The generators, step by step

Animated GIFs of the real generators at work, one frame per step (`docs/dev/mapgen.md` has the
generators themselves). Yellow marks the cells a step just changed; red, green, or magenta lines
are plans drawn over the map. All are the `ascmearc` campaign with seed 7 unless said otherwise.

- [drainage.gif](drainage.gif): the overworld's fall (`mapgen/local/fall.rs`): elevation by a
  breadth-first walk from the water, the Priority-Flood filling hollows lowest first, then flow
  accumulation widening the streams.
- [caves.gif](caves.gif): `wyrtholm:1`, cellular-automata caves (`mapgen/caves.rs`): random
  fill, five 4-5 smoothing passes, the largest cave kept, pools.
- [minster.gif](minster.gif): `fennmynster:6` (`mapgen/minster.rs`): central room and corridors,
  recursive division of the quarters, randomised Kruskal doors, ruin, flood.
- [rooms.gif](rooms.gif): `banfeld:1` (`mapgen/rooms.rs`): scattered rooms, Prim's spanning tree
  over their centres, a cheapest-path corridor per edge, loops.
- [tunnels.gif](tunnels.gif): `cealdhlaw:4` (`mapgen/tunnels/mod.rs`): caverns, a spanning tree,
  tunnels bored along midpoint-displaced lines.
- [branching-caves.gif](branching-caves.gif): the showcase's `depths:5`, seed 7
  (`mapgen/growth.rs`): branching growth from a few seeds, pieces joined to the largest.
- [swamp-channels.gif](swamp-channels.gif): the swamp square `local:67,43` (`mapgen/local/fen.rs`
  `channels`): pools labelled, the geodesic Voronoi over the low ground, the channel tree.
- [seals.gif](seals.gif): `grundleas:5` (`mapgen/seals.rs`): the spine, gates on its smallest
  cuts, regions and stones, then the validator's flood opening the gates in order.
- [forest-trails.gif](forest-trails.gif): the forest square `local:59,25`
  (`mapgen/local/woods.rs`): trees by spacing, attractors, the trail spanning tree and loops.

To regenerate them: the branch `mapgen-gifs-instrumentation`, local on the owner's Mac (never
pushed), holds the instrumented generators and the renderer; rebase it onto `main`, then run
`GIFREC_DIR=/tmp/frames cargo test -p ascmearc-core --lib gifrec_ -- --nocapture` and
`python3 ops/mapgen-gifs/make.py /tmp/frames docs/dev/mapgen-gifs` (its `ops/mapgen-gifs/README.md`).
