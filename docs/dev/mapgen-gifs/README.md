# The generators, step by step

Animated GIFs of the real generators at work, one frame per step (`docs/dev/mapgen.md` has the
generators themselves). Yellow marks the cells a step just changed; red, green, or magenta marks
are plans and picks drawn over the map, and colour fields are the numbers a step reads. All are
the `ascmearc` campaign with seed 7 unless said otherwise; a surface square is made the way the
running game makes it (`mapgen::square_terrain`, 120 × 120 cells).

## Whole pipelines

A whole floor or square, step by step in the order the code runs, the generator's own steps
first, then what every floor gets after it (`mapgen/mod.rs` `terrain_counting`: ways up, walls,
validation, hidden caves, treasury, traps, secret doors, veins, shallows; then the markers of
chests and things, lights, and creatures). A step that changed nothing on that floor is left out.

- [pipeline-rooms.gif](pipeline-rooms.gif): `banfeld:1`, the `rooms` generator.
- [pipeline-caves.gif](pipeline-caves.gif): `wyrtholm:1`, `caves` with cellular growth.
- [pipeline-branching-caves.gif](pipeline-branching-caves.gif): the showcase's `depths:5`, `caves`
  with branching growth.
- [pipeline-tunnels.gif](pipeline-tunnels.gif): `cealdhlaw:4`, `tunnels`.
- [pipeline-passage.gif](pipeline-passage.gif): `utgang:2`, `passage`.
- [pipeline-minster.gif](pipeline-minster.gif): `fennmynster:6`, `minster`.
- [pipeline-mines.gif](pipeline-mines.gif): `fyrdelf:10`, `mines`.
- [pipeline-tower.gif](pipeline-tower.gif): `drytorr_tower:2`, `tower`.
- [pipeline-castle.gif](pipeline-castle.gif): `heretogaburg:3`, `castle`, its site first.
- [pipeline-castle-roof.gif](pipeline-castle-roof.gif): `heretogaburg:8`, a climbing castle's
  roof (`castle/roof.rs`).
- [pipeline-endless.gif](pipeline-endless.gif): `grundleas:5`, an endless floor: `rooms` with
  seals.
- [pipeline-surface.gif](pipeline-surface.gif): the road square `local:66,28`
  (`mapgen/local/mod.rs` `build`): streams, the road, the ports, ponds, ruins, the land grown,
  the join, beasts (its other steps, bands, steading, lanes, rim, glade, trail, change nothing
  there).

## Dungeon generators

- [rooms.gif](rooms.gif): `banfeld:1` (`mapgen/rooms.rs`): scattered rooms, Prim's spanning tree
  over their centres, a cheapest-path corridor per edge, loops.
- [caves.gif](caves.gif): `wyrtholm:1`, cellular-automata caves (`mapgen/caves.rs`): random
  fill, five 4-5 smoothing passes, the largest cave kept, pools.
- [branching-caves.gif](branching-caves.gif): the showcase's `depths:5` (`mapgen/growth.rs`):
  branching growth from a few seeds, pieces joined to the largest.
- [tunnels.gif](tunnels.gif): `cealdhlaw:4` (`mapgen/tunnels/mod.rs`): caverns, a spanning tree,
  tunnels bored along midpoint-displaced lines.
- [passage.gif](passage.gif): `utgang:2` (`mapgen/tunnels/passage.rs`): waypoints, right-angled
  legs, the bore, halls, pockets, vaults.
- [minster.gif](minster.gif): `fennmynster:6` (`mapgen/minster.rs`): central room and corridors,
  recursive division of the quarters, randomised Kruskal doors, ruin, flood.
- [mines.gif](mines.gif): `fyrdelf:10` (`mapgen/mines.rs`): the lodes, the haulage by Dijkstra,
  stopes, cross-cuts, chambers, cellular hollows, lava pools and random-walk channels.
- [tower.gif](tower.gif): `drytorr_tower:2` (`mapgen/tower.rs`): iterative binary division of the
  footprint, windows, stairs, sconces.
- [castle.gif](castle.gif): `heretogaburg:3` (`mapgen/castle/`): the site's ring distance
  transform and towers, the great spaces, 1D division of the ranges, doors, room depth, ruin,
  loops.
- [castle-roof.gif](castle-roof.gif): `heretogaburg:8` (`mapgen/castle/roof.rs`): the open roof
  and its turrets.
- [seals.gif](seals.gif): `grundleas:5` (`mapgen/seals.rs`): the spine, gates on its smallest
  cuts, regions and stones, then the validator's flood opening the gates in order.

## Passes every floor may get

- [loops.gif](loops.gif): `banfeld:1` (`mapgen/loops.rs`): walks from three landmarks, each
  wall's detour by the triangle inequality, the best opening, again.
- [ruin.gif](ruin.gif): `fennmynster:6` (`mapgen/ruin.rs`): fallen pillars, walls fallen between
  rooms, rubble heaps, the fen in the courts and through an outer wall.
- [deep-water.gif](deep-water.gif): `wyrtholm:3`, seed 10 (`mapgen/deep.rs`): a blob grown, its
  all-water core made deep, kept as nothing is cut off.
- [hidden-caves.gif](hidden-caves.gif): `fyrdelf:1` (`mapgen/hidden_cave.rs`): the rock-depth
  distance transform, deep starts, a pocket by branching growth, the arm to its breach.
- [veins.gif](veins.gif): `fyrdelf:1` (`mapgen/vein.rs`): veins grown cell by cell in what is
  left of the lodes, and the lead to a hidden cave.
- [shallows.gif](shallows.gif): the stream square `local:66,30` (`mapgen/shallows.rs`): shallow
  water graded by its neighbours.

## The surface

- [drainage.gif](drainage.gif): the overworld's fall (`mapgen/local/fall.rs`): elevation by a
  breadth-first walk from the water, the Priority-Flood filling hollows lowest first, then flow
  accumulation widening the streams.
- [river-course.gif](river-course.gif): the overworld's rivers (`mapgen/local/course.rs`): each
  square's way down, cross-sections by union-find, nodes, Laplacian smoothing.
- [river-bands.gif](river-bands.gif): the river square `local:60,41` (`mapgen/local/water.rs`
  `sides`): the distance to the course, wound by world noise into a depth field, thresholded.
- [streams.gif](streams.gif): `local:66,30` (`mapgen/local/water.rs` `streams`): stubs, points
  jittered off the straight line, Bresenham between them.
- [roads.gif](roads.gif): `local:52,28` (`mapgen/local/road.rs`, `ports.rs`): stubs, the
  junction, straight roads, the ports on every side, the rim sealed.
- [land-cover.gif](land-cover.gif): the forest square `local:59,25` (`mapgen/local/cover.rs`):
  the wet, rock, canopy and age fields against their levels.
- [open-land.gif](open-land.gif): the grassland square `local:60,30` (`mapgen/local/open.rs`): the
  lie of the land cut into bands, copses, a lone tree on each top.
- [hills.gif](hills.gif): `local:46,29` (`mapgen/local/terraces.rs`): the lie cut into shelves,
  crags, the thinnest ramps through them.
- [forest-trails.gif](forest-trails.gif): the forest square `local:59,25`
  (`mapgen/local/woods.rs`): trees by spacing, attractors, the trail spanning tree and loops.
- [swamp-channels.gif](swamp-channels.gif): the swamp square `local:67,43` (`mapgen/local/fen.rs`
  `channels`): pools labelled, the geodesic Voronoi over the low ground, the channel tree.
- [farmland.gif](farmland.gif): `local:21,30` (`mapgen/local/farm.rs`): the field lines in world
  coordinates, blocks, their uses, a gate per block.
- [steading.gif](steading.gif): `local:52,29` (`mapgen/local/steading.rs`): site scoring, yard,
  buildings, garden and orchard, fields, the track.
- [join.gif](join.gif): the hills square `local:46,29` (`mapgen/local/reach.rs`): cut-off
  pockets joined by the cheapest way, small ones grown over.
- [pass.gif](pass.gif): the pass `local:12,28` (`mapgen/fill.rs`, `local/pass.rs`): the way cut
  from each port to a junction, the face it bares.
- [rock-chunk.gif](rock-chunk.gif): `rock:81,11,0` (`mapgen/fill.rs`): solid rock behind its face, a
  vein grown in it.

Left out: a lake's square (`mapgen/fill.rs`, deep water in every cell, no process to show).

To regenerate them: the branch `mapgen-gifs-instrumentation`, local on the owner's Mac (never
pushed), holds the instrumented generators and the renderer; rebase it onto `main`, then run
`GIFREC_DIR=/tmp/frames cargo test -p ascmearc-core --lib gifrec_ -- --nocapture` and
`python3 ops/mapgen-gifs/make.py /tmp/frames docs/dev/mapgen-gifs` (both `ops/` paths are on that branch only; its `ops/mapgen-gifs/README.md` has the details).
