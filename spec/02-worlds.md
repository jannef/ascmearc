# Ascmearc design — 2. Worlds

Part of the design document; the index is [`specification.md`](../specification.md).

## Campaigns

- A campaign is a self-contained world: its overworld, levels, scenarios, dungeon branches, quests, people, and its own creature types. Nothing links one campaign to another.
- Everything else (terrain, objects, the common creatures, the rules' data) is shared engine content.
- Ids are unique across all campaigns. A campaign has at most one overworld. A run remembers its campaign.
- The content a run was made with is fingerprinted. A save made with different content is refused.

## The showcase (the test world)

- The showcase is the test campaign: one hand-made place per engine capability, and the regression scene for golden screenshots, replays, and snapshot tests.
- Each room or level shows one system and says what it shows in its level file's header. Scenarios start a run in the room that shows a system.
- The hub, its upper levels, and the courtyard are safe: creatures that would hunt by type stand in the peaceful faction there, and they hold no traps. Fighting happens in the arena and in the generated dungeons.
- **Test content never appears in a release.** It is compiled in only for developer builds, tests, and benchmarks, which opt in: a plain build is a release build. A release refuses its scenarios as unknown.
- New run lists the test scenarios in developer builds only. The player wiki never describes the test world.

## The Ascmearc

- The Ascmearc is the world a release plays. A release holds no other campaign.
- In a release, New run has one start, so it skips the scenario list and opens on character creation. Esc goes back to the main menu.
- The Ascmearc is one great mountain valley. Rīn, the great river, runs its whole length from the source in the south, through the lake Grægsæ and the fen Micelfenn, and out by the gorge in the north. The hero goes upstream: danger generally grows southwards. The road follows the west bank; the east is wilder, with four crossings between them. The upper valley above the lake is open and wild, and kept free of places.
- The run starts at Beorggeat, a pass beside the gorge at the valley's northern end. The player came for the ducal ring of Ascmearc. Beorggeat can be crossed back, and crossing it ends the run: with the ring a victory (the greater with the last duke slain, the lesser while he lives), without it a loss. The ring is a quest's item from the moment the player holds it, and there is only one.
- The last duke, the last of his line and undead, keeps his hall at the top of his castle, Heretogaburg, on an island in Grægsæ, reached by a causeway and open from the start. He carries the ring, never leaves his floor, and cannot be turned to stone, nor can the ring's wearer.
- The market town Cēaptūn lies a few road cells south. It is the safe hub: shops, a temple that heals for gold, an inn whose rumours mark places on the map but never reveal hidden ones, a guild hall, a factor who invests a merchant's gold (a stake that grows or shrinks weekly, lost if she dies), and quest givers. Everyone in it is peaceful.
- Under Līctūn, Cēaptūn's churchyard, lie twenty crypts named "Līctūn crypt 1" to "Līctūn crypt 20", each older and rougher than the one above, the twentieth the first grave. The dead of past runs fill the churchyard's plots, then each crypt's places in turn. No danger and nobody is there.
- Dungeon branches rise in danger. Some are hidden until a quest reveals them.
- Wizards' towers stand in the march. A tower is a clearing whose tower is its ground floor, trap floors above it, each more dangerous, and a top floor where its wizard lives, its rooms warmed by braziers, with a balcony open to the sky. Its walls cannot be dug. Drȳtorr, Master Ordgar's, is the first; Holtwīc's wise-woman sends the player there. Wedertorr, Mistress Ælfswīð's, stands on the downs, and Steorratorr, Master Sigeric's and the tallest, on the plain by the grey sea; Ordgar's quarrel names both, and each rival offers the player their side when they first reach them.
- Sites the design reserves stay plain cells until a level is placed there, spaced so a new level can drop in without moving anything.
- Every walkable overworld cell lies in a region, and the status bar names the one the player is in.
- Quest chains are offered one step at a time, each once the one before it is done. Quests that help someone are a little good.
- The Weyfarers' Gilde gives a chain of quests that are rolled when given. Its ranks follow the chain. The chain is likely to be a requirement of the story's ending, to come.
- The wiki describes the Ascmearc in full, hidden places included: the wiki tells the truth.
- Where each place is, what each quest gives, and who lives where is the campaign's data, described in `docs/dev/campaign.md` and the wiki.

### Names and language

- A place name is a plain English description put into Old English, spelled with Old English letters (macrons, æ, ǣ, ȳ, þ, ð; the glyph atlas draws them all, #1816), though the first names write æ for ǣ and y for ȳ (Grægweall, Fyrdelf); no wynn or yogh. Ids are ASCII slugs. People are named in the same register. Creature names stay plain English.
- Speech follows the world's language register by age and people: Old, Middle, and Victorian English by the speaker's age; commoners Cockney, the rich posh, dwarves Geordie, elves Brummie, halflings and gnomes Scouse, goblins, kobolds, and ratfolk heavy Irish, drow Middle English, lizardfolk Dutch. In Finnish the same people speak Finnish registers: commoners Stadin slangi, the rich standard literary Finnish (kirjakieli), dwarves Ostrobothnian, elves the Turku dialect, halflings and gnomes Savo, goblins, kobolds, and ratfolk the Rauma dialect, drow Old Literary Finnish, lizardfolk Estonian, and Gimmwīc's Cornish speech Karelian.
