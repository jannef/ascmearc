# Ascmearc design — 4. Perception: sight, light, sky, hearing

Part of the design document; the index is [`specification.md`](../specification.md).

These are gameplay rules in the core: deterministic, integer math, independent of frame rate.

## Line of sight

- Line of sight is symmetric: if A sees B, B sees A. Walls and closed doors block it. The view range is limited.
- Floor seen through a gap shows the walls around it, but those walls reveal no creatures or objects.

## Light

- Light is integer RGB plus UV per cell. 255 is fully lit; more is overbright.
- A cell's light is ambient, plus sky light, plus every source that reaches it. Light does not bounce.
- Light never passes through walls. A wall carries no light of its own: it is drawn with the light of the brightest open cell the viewer sees beside it, so it is lit only on a face the viewer sees, and never brighter than the floor beside it.
- Light sources: lit terrain, placed lights, fires, carried lights, and glowing magic items.
- A light set into a wall (a wall torch in the wall itself) is part of the wall: it blocks sight like the wall, and lights only the open cells beside it, never through the wall. Any other light in a cell that blocks sight gives none.
- A lantern gives light only while ready in the Tool slot and lit. It cycles unlit, lit, hooded (half the light). Every race without darkvision starts with one.

## Visibility and eyes

- A cell is visible if it is in line of sight and either bright enough for the eye or within darkvision. The player's own cell is always visible.
- Smoke blocks sight as a wall does. Its near face is seen, as smoke, where light or darkvision shows it; its cells are not visible, and nothing in or behind it is.
- Creatures and objects are seen only on visible cells. What a creature carries is never seen; what it wears and wields is.
- Eyes are data (a light threshold, a darkvision radius, UV). Talents may improve the player's eyes.
- Strong light dazzles light-blind peoples, played or met, unless something gave them other eyes (undeath does): sight is cut short and attacks are worse while the light on their own cell is too bright. The game says when it begins and ends, never the numbers.
- Memory keeps terrain, piles, stains, and known traps per level as last seen. Never creatures, never hidden traps.

## Floors above the ground

- The floors of a tower and of a castle that climbs stand over the land: outside their walls a floor is open air, see-through, never walked, unroofed, undiggable, lit by the sky like any open cell.
- A seen cell of open air shows the land under it, past the clearing too: its terrain, the top of its pile, and the creature standing there as it stood. The land does not move while the player is above it. It is seen only when the air cell is: by day, dimly by moonlight, not on a dark night.
- Looking down writes the land's memory. A creature seen below is named in words only: it cannot be targeted, examined, or hit, and nothing from below is heard. A roof hides what is under it: of a house, only the walls show.
- A missile that comes down over the open air falls to the ground far below and is lost; the player who sees it is told so.

## Creature sight

- Creatures see by exactly the player's rules with their own eyes, and see a hostile only once they have noticed it (spec/10-combat.md, "Surprise and sneak attacks": the noticing check at each look).
- A creature carrying a torch is seen and sees. A player in the dark is unseen by eyes without darkvision. Lighting a lantern gets you noticed.
- A shadowy creature is not seen on a dim cell unless it stands beside the player. An invisible one is not seen at all, by anyone: an invisible player is unseen by creatures the same way. Only a creature that is Seeing, or has no eyes, sees the invisible. Scent, a companion's nose, and a landed blow reveal the unseen. While invisible an actor sheds no light of its own (carried, worn, a talent's, or a status's); an invisible player sees by other light and darkvision.
- A creature that cannot see a hostile still hears it and looks into its noise. Beside the cell it placed the noise on, it swings at that cell: at the unseen hostile there (at −4 if invisible to it), or, if no one is there, at empty air, which takes a blow's time, makes a blow's noise, and spends the cell. Beside the cell it last saw one on, it strikes only at one there. A new noise replaces where it last saw them. Its paths ignore actors it does not see; a step into one is a bump: the step is spent, both notice each other, and it knows the cell, so its next action is a swing at it.

## Sky and weather

- Under the open sky, a sun follows the time of day, and moons follow their phases and paths. Tall terrain casts shadows: long at dawn and dusk, short at noon. Roofed cells get no sky of their own; the light of open ground comes a few steps in through open doors, windows, and gaps in a roof, less at each step, stopped by walls and shut doors.
- Weather is one sky over all outdoor levels. It is a pure function of the run and the time, so skipping time needs no history. Clouds dim and flatten the light. Rain shortens overworld sight.
- A campaign may set the weather, the open air's warmth, or both for spans of the calendar, in every year or one; everything that follows from the weather follows them. The Ascmearc's first winter comes early: a light frost and the first snow in the days before a run sets out.
- The player knows the weather only under the open sky. Rain starting or growing heavier stops a rest; other weather news is told without stopping it.
- In the cold, rain falls as snow. Snow lies under the open sky as one cover, the same everywhere, growing and settling as it falls and melting in the warmth; a cell holds its terrain's share of it, none indoors or underground. Deeper snow makes steps dearer, as rough ground. Each step packs the snow it lands in, so trodden snow lies shallower and firmer but never goes; fire, heat, and digging clear it, leaving only the snow fallen since; and snow fallen on blood hides it. The player sees the snow on the cells they see, and today's on the ones they remember.

## Temperature and ice

- Every level has an air temperature: fixed underground, outdoors set by the month, the hour, and the weather. The player is told it (they feel the air); it is the one number shown directly.
- Temperature freezes water. Nothing else feels the cold.
- Water freezes and thaws lazily but exactly: the result is the same however the time passed.
- Ice holds actors by their weight, gear included, and gives way under the heavy. Those who fall in take cold damage that never kills, and climbing out takes time.
- Heat and blasts break ice. The player never learns a thickness, only how the ice looks.

## Overworld sight

- Overworld sight is at map scale: a radius set by daylight, moonlight, and rain. Light and eyes do not matter there.

## Hearing

- Actions make noise. Noise spreads around corners, never through walls, and is muffled by doors. A sound arrives wherever some loudness is left.
- Hearing works exactly like noticing, for the player and creatures alike: everyone a noise arrives at who does not see who made it rolls 2d12 + Willpower + Listen against the noticing check's base + the noise's passive (the mover's Dexterity and Quiet, on steps and doors; the cells the sound travelled, a closed door's muffle counted as cells; how loud it was where it was made; a busy listener). No automatic results. Listen is the Listen skill plus the type's ears plus talents; Quiet is what Stealth gives plus talents. A talent named for one sense moves only that sense's numbers (Hide and Notice for sight, Quiet and Listen for hearing). A listener that sees who made it hears it as it is.
- How much the roll is made by is the stage: faint (the listener places the sound on its cell or one of the 8 around it), clear (one of the 4 beside it), or loud (its cell). The place is picked at random among those that pass sound, but the listener's own and any where it sees someone standing. The kind of sound is known; who made it, never.
- Creatures with enemies go to look where they placed what they heard. Wildlife does not care. A sleeper in a den wakes only on a loud hearing.
- An awake creature pays no heed to the calm sounds (footsteps, doors, voices) of creatures not hostile to it: it neither hears them nor goes to look. Their fights and cries, a hostile creature's every sound, and every sound of the player's it hears as above; a sleeper hears everything.
- The player hears only sounds whose source they cannot see: the kind, the stage, and the place they put it, never who made them. Only news gets a message. News stops a rest unless it is a calm sound (footsteps, a door, a heartbeat), told without stopping it whoever made it.

## The perception snapshot

- Each turn the rules produce a perception snapshot of what the player knows. Rendering, the UI, and the dumps read it, not the true map, except drawing for the causes of effects on seen cells (below).
- What the player sees follows the simulation: every light, shade, and shadow that falls on a seen cell shows as it truly falls, whatever casts it, seen or not. What drawing those effects needs about their causes, the snapshot carries, or drawing reads from the true level when a frame is drawn, for effects on seen cells only. Nothing is drawn on an unseen cell, and an unseen thing is not drawn itself.
- A realistic effect is never a leak. A leak is only the game showing or telling what the character cannot perceive: an unseen thing drawn on its cell, named in a message or a list, or a hidden number. What the snapshot or a dump holds is not a leak, and no code hides or softens a realistic effect because its cause is hidden. A secret door is solid, like the wall it looks like. An invisible creature takes no part in drawing at all: no light, no shadow, no shade. One hidden by stealth (not noticed), in the dark, or out of sight is not drawn, but its shadow and its light fall as any do.
- The player notices creatures by the same check as creatures do (spec/10-combat.md, "Surprise and sneak attacks"): each turn, before the snapshot, they look at every hostile their own eyes reach. The snapshot leaves out every hostile the player has not noticed, as it leaves out the invisible: no glyph, mark, or message, and its deeds are told as something's. Being struck by it, or striking at it, notices it. Senses beyond sight (Seeing, Blood scent, the companion's nose) show what they show; through a bond beast's eyes the player sees what it has noticed. A snapshot recomputed from a saved state reads the saved noticed set and draws nothing.
- **Which snapshot a line is judged against.** The snapshot is made once, at the end of the player's turn. A line worded inside the player's own action (a blow, a cast, a step) says who it names by the snapshot from before the action: what the player could see when they began it. An event report, told when the turn ends, is judged by the snapshot after it. So after a step round a corner, a line of the action may still name a creature that is now out of sight, while the reports of the same turn say what is in view now. Every place that words a line follows this rule and restates none of it.
- The only exception is an explicit developer reveal mode.
