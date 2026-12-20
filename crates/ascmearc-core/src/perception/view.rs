//! [`PerceptionView`], the read-only view of what the player perceives, and its accessors that
//! read only the snapshot ([`Perception`]), the content, and the records the player knows (their
//! character, experience, quests, messages, the clock). The accessors that read ground truth
//! (the live level or the player's actor) are in `truth.rs`.

use super::{AllyView, CellView, Perception, Progress, SeenActor, SeenGear, SeenLight};
use crate::character::Character;
use crate::content::TreeId;
use crate::content::{
    Content, DamageTypeId, Factor, ItemClassId, RaceDef, SlotDef, SlotId, StatusId, VisionProfile,
};
use crate::geom::Pos;
use crate::light::{Light, Sky, Sun};
use crate::noise::PerceivedSound;
use crate::object::Stack;
use crate::temperature::Temperature;
use crate::time::GameTime;
use crate::weather::Weather;
use crate::world::{Actor, ActorId, Death, Due, LevelState};

/// Read-only view of what the player perceives. Obtain one with [`crate::World::perception`].
#[derive(Clone, Copy, Debug)]
pub struct PerceptionView<'a> {
    pub(crate) content: &'a Content,
    pub(crate) level: &'a LevelState,
    /// The level below (`level.below`), once it exists: what the air cells show
    /// (`PerceptionView::below`, docs/dev/world.md).
    pub(crate) below: Option<&'a LevelState>,
    /// The player, for what they carry.
    pub(crate) player: &'a Actor,
    /// The player's character, which they know.
    pub(crate) character: Option<&'a Character>,
    /// The campaign the run is of: whose chapters tell the player's story.
    pub(crate) campaign: &'a str,
    /// The time on the clock, which the player knows.
    pub(crate) time: GameTime,
    /// The turns taken so far, for the developer's status bar segment (#1666).
    pub(crate) turn: u64,
    /// How the run ended, once the player has died.
    pub(crate) death: Option<&'a Death>,
    /// How the run ended, once the player has left by an ending.
    pub(crate) ending: Option<&'a crate::world::Ending>,
    /// The ending offered where the player stands (`World::ending_here`'s best), while the run
    /// goes on.
    pub(crate) departure: Option<&'a crate::content::EndingDef>,
    /// The player's experience total.
    pub(crate) experience: u32,
    /// The player's progression: what their levels still ask them to choose.
    pub(crate) progress: &'a crate::world::Progress,
    /// The player's quests, which they know.
    pub(crate) quests: &'a crate::world::Quests,
    /// The patron's open commission, which the player knows (`world/crafting/patron.rs`).
    pub(crate) patron: &'a crate::world::crafting::patron::Patron,
    /// Everything the player was told, which they know.
    pub(crate) messages: &'a crate::messages::MessageLog,
    /// What the player knows of scroll types: how they name what they see.
    pub(crate) lore: crate::scroll_label::Lore<'a>,
    pub(crate) snapshot: &'a Perception,
    /// The overworld encounter the player must answer, which they know.
    pub(crate) encounter: Option<&'a crate::world::Pending>,
    /// The parting the player must answer, which they know (`world/people/quarrel.rs`).
    pub(crate) parting: Option<&'a crate::world::Parting>,
    /// The run's seed, for the freshness check (`world/health/freshness.rs`), which only draws a
    /// stream of its own, and the developer's status bar segment (#1557).
    pub(crate) seed: u64,
}

impl<'a> PerceptionView<'a> {
    pub fn content(&self) -> &'a Content {
        self.content
    }

    /// Whether `p` is a solid cell the player does not see (neither walkable nor see-through,
    /// from the true map) within [`super::SHADE_REACH`] of an open cell they see: it shades the
    /// cells seen beside it, and is never drawn (spec/04-perception.md "The perception
    /// snapshot").
    pub fn near_solid(&self, p: Pos) -> bool {
        self.snapshot.is_near_solid(p)
    }

    /// The cells the player does not see whose shadow from the sky, drawn by their glyph, falls
    /// on open ground they see, in position order: the shadow is drawn, never the cell
    /// (spec/04-perception.md "The perception snapshot").
    pub fn hidden_casters(&self) -> &'a [super::HiddenCaster] {
        &self.snapshot.hidden_casters
    }

    /// The cells the player does not see whose air (`data/air_glow.toml`) may drift into cells
    /// they see, and the cells it passes on the way, in position order: the air is drawn on the
    /// cells seen, never on these.
    pub fn hidden_air(&self) -> &'a [super::HiddenAir] {
        &self.snapshot.hidden_air
    }

    /// The creatures the player does not see whose shadows may fall on a cell they see, in
    /// position order: the shadow is drawn, never the creature (spec/04-perception.md "The
    /// perception snapshot").
    pub fn unseen_casters(&self) -> &'a [super::UnseenCaster] {
        &self.snapshot.unseen_casters
    }

    /// Whether `stack` is a magic crystal, one the Consume list (`e`) offers beside food and
    /// potions (`data/crystals.toml`; the rare materials are not; `world/crafting/crystal.rs`).
    pub fn is_crystal(&self, stack: &crate::object::Stack) -> bool {
        (self.content.crystals().colour_of_object(stack.object)).is_some()
    }

    /// What the player knows of scroll types: every name presentation shows
    /// of a stack goes through it ([`crate::scroll_label::Lore::describe`]), so an unidentified
    /// scroll shows by its label.
    pub fn lore(&self) -> crate::scroll_label::Lore<'a> {
        self.lore
    }

    /// The message log: what the player was told, oldest first, at most
    /// [`crate::messages::CAPACITY`] entries (the message line and the message history), as core
    /// composed them: the app renders each in the player's language.
    pub fn log(&self) -> &'a crate::messages::MessageLog {
        self.messages
    }

    /// The pending encounter's entry id and outcome (dumps); `None` while none is pending.
    pub fn encounter_pending(&self) -> Option<(&'a str, crate::world::EncounterOutcome)> {
        self.encounter.map(|p| (p.entry.as_str(), p.outcome))
    }

    /// Where the player is looking from.
    pub fn viewer(&self) -> Pos {
        self.snapshot.viewer
    }

    /// The cells in focus on the viewer's level (`LevelState::focus`, `world/turn/focus.rs`):
    /// the 3 × 3 chunks around its anchor, the whole level without one.
    pub(crate) fn focus(&self) -> crate::light::Area {
        self.level.focus()
    }

    pub fn is_visible(&self, p: Pos) -> bool {
        self.snapshot.is_visible(p)
    }

    /// Creatures in view, in ascending id order (the player included).
    pub fn actors(&self) -> &'a [SeenActor] {
        &self.snapshot.actors
    }

    pub fn actor_at(&self, p: Pos) -> Option<&'a SeenActor> {
        self.snapshot.actors.iter().find(|a| a.pos == p)
    }

    /// Whether a corpse lies at `p` where the player sees it now (what a spell aimed at a corpse
    /// asks, `world/magic/corpse_spell.rs`).
    pub fn corpse_at(&self, p: Pos) -> bool {
        self.snapshot.sees_actors_at(p)
            && (self.objects(p).iter()).any(|s| self.content.object(s.object).corpse.is_some())
    }

    /// The leavings the player sees or remembers on this level (`content/leaving.rs`), in row
    /// order: statues, webs, and acid-pitted floor by the terrain they know, torn cloth by the
    /// pile they know. What each means is never told.
    ///
    /// It walks the loaded cells only (`LevelGrid::iter`): a dense level's row by row, a chunked
    /// one's chunk by chunk, put in row order after.
    pub fn known_leavings(&self) -> Vec<(Pos, crate::content::Leaving)> {
        let mut known = Vec::new();
        for (p, _) in self.level.terrain.iter() {
            if let CellView::Visible(t) | CellView::Remembered(t) = self.cell(p)
                && let Some(leaving) = self.content.leaving_terrain(t)
            {
                known.push((p, leaving));
            }
            if (self.objects(p).iter()).any(|s| self.content.is_leaving_object(s.object)) {
                known.push((p, crate::content::Leaving::TornCloth));
            }
        }
        if self.level.terrain.dense().is_none() {
            known.sort_by_key(|&(p, _)| (p.y, p.x));
        }
        known
    }

    /// Whether the pile at `p` is in sight now (rather than remembered or unknown).
    pub fn sees_objects_at(&self, p: Pos) -> bool {
        self.snapshot.sees_actors_at(p)
    }

    /// The item class `stack` shows as: its base item's, which
    /// the player knows of anything they see, identified or not.
    pub fn item_class(&self, stack: &Stack) -> ItemClassId {
        self.content.object(stack.object).class
    }

    /// The positions of `stacks` as item lists show them: grouped by item
    /// class in class order, each class in the stacks' own order.
    pub fn by_class(&self, stacks: &[Stack]) -> Vec<usize> {
        let mut order: Vec<usize> = (0..stacks.len()).collect();
        order.sort_by_key(|&i| self.item_class(&stacks[i]));
        order
    }

    /// Who the player is: their race and class, their birth date, and their birth sign; `None`
    /// when the scenario gave no character.
    pub fn character(&self) -> Option<&'a Character> {
        self.character
    }

    /// The player's background story, which they know: its paragraphs, told again from the
    /// content with the slots filled, each a message the screen says in the language shown
    /// (#2062); empty for a character without one (a scenario's own, an old save) or a run
    /// without a character.
    pub fn story(&self) -> Vec<crate::lang::Msg> {
        (self.character)
            .map(|c| crate::background::retold(self.content.view(self.campaign), c))
            .unwrap_or_default()
    }

    /// The time on the clock.
    pub fn time(&self) -> GameTime {
        self.time
    }

    /// The turns taken so far. Developer text only: the status bar shows it with the dev keys
    /// on, never to a player (#1666).
    pub fn turn(&self) -> u64 {
        self.turn
    }

    /// The run's seed. Developer text only: the status bar shows it with the dev keys on, and
    /// player text never mentions it (#1557).
    pub fn seed(&self) -> u64 {
        self.seed
    }

    /// The slots the player has, in display order: every slot but another class's own (the
    /// aristocrat's extra rings, #1404; `Content::slots_for`), unless a talent of theirs opens it
    /// (Many-fingered; `world/items/body_slots.rs`).
    pub fn own_slots(&self) -> Vec<(SlotId, &'a SlotDef)> {
        let class = self.character.map(|c| c.spec.class.as_str());
        let mods = self.player.talent_mods(self.content);
        (self.content.slot_ids())
            .filter(|&(slot, _)| crate::world::has_slot(self.content, class, &mods, slot))
            .collect()
    }

    /// The equipment screen's note for slot `slot` when a talent of the player's bars it, which
    /// they know: `horns`, shown `— (horns)` (Horned; `world/items/body_slots.rs`).
    pub fn barred(&self, slot: SlotId) -> Option<String> {
        if self.player.rare().talents.is_empty() {
            return None;
        }
        let mods = self.player.talent_mods(self.content);
        mods.slots.barred(slot).map(|b| b.mark.clone())
    }

    /// The words that refuse anything put in slot `slot` while a talent of the player's bars it
    /// ("Your horns are in the way."), which the equipment choice shows in place of a list.
    pub fn barred_words(&self, slot: SlotId) -> Option<String> {
        if self.player.rare().talents.is_empty() {
            return None;
        }
        let mods = self.player.talent_mods(self.content);
        mods.slots.barred(slot).map(|b| b.refused.clone())
    }

    /// What seen creature `actor` wears and wields, each thing once, in slot order: all the
    /// player sees of what a creature carries. Empty for creatures not in view and the player.
    pub fn gear(&self, actor: ActorId) -> impl Iterator<Item = &'a SeenGear> + 'a {
        self.snapshot.gear.iter().filter(move |g| g.actor == actor)
    }

    /// The status effects that show on seen creature `actor` (`seen` in `data/status/`:
    /// bleeding), the most important first; none for creatures not in view and the player.
    pub fn effects_of(&self, actor: ActorId) -> impl Iterator<Item = StatusId> + 'a {
        (self.snapshot.effects.iter())
            .filter(move |(a, _)| *a == actor)
            .map(|(_, s)| *s)
    }

    /// The player's level, experience total, and the total at which the next level comes (none
    /// at the highest level). All of it is shown to the player.
    pub fn own_experience(&self) -> Progress {
        let rules = self.content.experience();
        let factor = Factor::of(self.content, self.character.map(|c| &c.spec));
        let level = rules.level_for(self.experience, factor);
        Progress {
            level,
            xp: self.experience,
            next: (level < rules.max_level()).then(|| rules.threshold_for(level + 1, factor)),
        }
    }

    /// The level whose choices the level-up screen spends now: the first due's, else the
    /// player's own (the class of that level sets the rolls and the bonus trees).
    pub(super) fn due_level(&self) -> u8 {
        (self.due()).map_or_else(|| self.own_experience().level, |d| d.level)
    }

    /// The choices a level still asks of the player, if any: the level and
    /// how many talent picks are left. Nothing else may be done until they are made.
    pub fn due(&self) -> Option<Due> {
        self.progress.due.first().copied()
    }

    /// Every level's choices still due, the lowest level's first (several levels gained in one
    /// turn are one sequence on the level-up screen).
    pub fn dues(&self) -> &[Due] {
        &self.progress.due
    }

    /// The trees the bonus pick due now is of: the class's `creation_bonus` trees, the only
    /// bonus picks there are (level 1's, #2807); `None` without one.
    pub fn bonus_trees(&self) -> Option<Vec<TreeId>> {
        let class = self.character?.spec.class(self.content).ok()?;
        class.creation_trees(self.content.talents())
    }

    /// The player's oath kills (the dwarves' oath table, `docs/dev/character.md`), once they hold an
    /// oath or have any; `None` otherwise. A tally the player could
    /// keep themselves, so it is shown as a number.
    pub fn own_oath_kills(&self) -> Option<u32> {
        let rules = self.content.oaths();
        let kills = self.progress.oath_kills;
        let sworn = (rules.tags(self.content, &self.player.rare().talents))
            .next()
            .is_some();
        (sworn || kills > 0).then_some(kills)
    }

    /// The talents the free pick due now may be spent on (a dwarf's Sworn foe): those the
    /// player's talents' `free_pick`s name for the level that brought it.
    pub fn free_talents(&self) -> Vec<crate::content::TalentId> {
        let mods = self.player.talent_mods(self.content);
        (mods.growth.free_talents_at(self.due_level()).into_iter())
            .filter_map(|t| self.content.talents().id(t))
            .collect()
    }

    /// The player's lineage, by race id, when the run has a character: their race, or the
    /// lineage whose template they hold (a half-elf, #3022). What the
    /// character screen names them.
    pub fn own_lineage(&self) -> Option<&'a str> {
        let spec = &self.character?.spec;
        let talents = &self.player.rare().talents;
        Some((self.content.races()).lineage_of(&spec.race, |t| talents.has(t)))
    }

    /// The player's race, when the run has a character.
    pub(super) fn own_race(&self) -> Option<&'a RaceDef> {
        self.character.and_then(|c| c.table(self.content))
    }

    /// The words said of the player's own body (`crate::body`): their height against their
    /// lineage's (a half-elf's), their build by their own Strength and Toughness; `None` once
    /// changed into a creature type for good, or for a race without a body.
    pub fn own_looks(&self) -> Option<crate::body::Looks> {
        let c = self.character.filter(|c| c.species.is_none())?;
        let race = crate::world::table_race(self.content, c, self.player);
        crate::body::Looks::of(
            &self.content.races().looks,
            self.content.race(race)?,
            c.height,
            crate::body::strength_toughness(&self.player.stats),
        )
    }

    /// What the player resists, in words only: each kind they resist,
    /// are vulnerable to, or are immune to, in damage type order; never a percentage, and never
    /// a creature's.
    pub fn own_resistances(&self) -> Vec<(DamageTypeId, crate::damage::ResistanceWord)> {
        (self
            .player
            .resistances(self.content, self.own_race())
            .iter())
        .filter_map(|(kind, percent)| Some((kind, crate::damage::ResistanceWord::of(percent)?)))
        .collect()
    }

    /// How the run ended, once the player has died (what killed them only if they saw it).
    pub fn death(&self) -> Option<&'a Death> {
        self.death
    }

    /// How the run ended, once the player has left by an ending (`world/levels/depart.rs`).
    pub fn ending(&self) -> Option<&'a crate::world::Ending> {
        self.ending
    }

    /// The epilogue told as the player left by an ending: its paragraphs, as [`Self::story`]
    /// gives the story's (the end screen sets them so); empty before an ending, or for a run
    /// without a character or epilogue chapters.
    pub fn epilogue(&self) -> Vec<crate::lang::Msg> {
        match (self.character, self.ending) {
            (Some(c), Some(e)) => {
                crate::background::retold_epilogue(self.content.view(self.campaign), c, &e.told)
            }
            _ => Vec::new(),
        }
    }

    /// The ending offered at the player's cell, the best met there (what `<` there asks and
    /// `depart` takes), or none: computed by core from the cell, the pack, and the run's deeds.
    pub fn departure(&self) -> Option<&'a crate::content::EndingDef> {
        self.departure
    }

    /// Light sources whose light reaches visible cells: static lights by position, then carried
    /// lights by actor id, then the sun, then the moons in content order.
    pub fn light_sources(&self) -> &'a [SeenLight] {
        &self.snapshot.sources
    }

    /// The player's eyes: their active vision profile as their talents change it (its id and
    /// name the base profile's).
    pub fn vision(&self) -> &'a VisionProfile {
        &self.snapshot.eye
    }

    /// Whether strong light dazzles the player (light-blind eyes in glare): they see less far,
    /// and fight worse. Only that it does, never how much.
    pub fn dazzled(&self) -> bool {
        self.snapshot.dazzled
    }

    /// Whether the player averts their eyes from a gaze they see (`world/creatures/avert.rs`): they fight
    /// half-blind. Only that they do, never how much.
    pub fn averted(&self) -> bool {
        self.snapshot.averted
    }

    /// The player's allies, wherever they are, in actor id order.
    pub fn allies(&self) -> &[AllyView] {
        &self.snapshot.allies
    }

    /// The player's companion among their allies (`world/allies/companion.rs`), with its name and
    /// grade; `None` without one.
    pub fn companion(&self) -> Option<(&AllyView, &crate::world::CompanionData)> {
        (self.snapshot.allies.iter()).find_map(|a| match &a.source {
            crate::world::AllySource::Companion(data) => Some((a, data)),
            _ => None,
        })
    }

    /// The player's familiar among their allies (`world/allies/familiar.rs`), with its name and
    /// grade; `None` without one.
    pub fn familiar(&self) -> Option<(&AllyView, &crate::world::CompanionData)> {
        (self.snapshot.allies.iter()).find_map(|a| match &a.source {
            crate::world::AllySource::Familiar(data) => Some((a, data)),
            _ => None,
        })
    }

    /// The player's kept beasts (a companion, a familiar; `AllySource::kept`), with their names
    /// and grades, in actor id order: what the status bar shows a line of each.
    pub fn kept(&self) -> impl Iterator<Item = (&AllyView, &crate::world::CompanionData)> {
        (self.snapshot.allies.iter()).filter_map(|a| a.source.data().map(|d| (a, d)))
    }

    /// The ways to the player's kept beasts and escorts beside them, in direction order: with
    /// two or more, tending one or giving one something asks which way (the
    /// owner, #907 Q4).
    pub fn kept_beside(&self) -> &[crate::geom::Dir] {
        &self.snapshot.kept_beside
    }

    /// Whether an escort of the player's stands beside them (`world/people/escort.rs`): the Give list
    /// holds anything it could put on.
    pub fn escort_beside(&self) -> bool {
        self.snapshot.escort_beside
    }

    /// Whether the escort of quest `quest` is with the player, on their level or in their
    /// retinue (`world/people/escort.rs`): the quest log's status.
    pub fn escorting(&self, quest: &str) -> bool {
        (self.snapshot.allies.iter()).any(|a| {
            (a.here || a.retinue)
                && matches!(&a.source, crate::world::AllySource::Escort { quest: q, .. } if q == quest)
        })
    }

    /// How many allies are with the player: on their level or in their retinue.
    pub fn allies_with(&self) -> usize {
        (self.snapshot.allies.iter())
            .filter(|a| a.here || a.retinue)
            .count()
    }

    /// The level's ambient light, as the player perceives it.
    pub fn ambient(&self) -> Light {
        self.snapshot.ambient
    }

    /// The sun and the sky over the player's level right now (they may be down); `None` on a
    /// level not under the open sky.
    pub fn sun(&self) -> Option<Sun> {
        self.snapshot.sky.as_ref().map(|s| s.sun)
    }

    /// The sun, the moons, and the sky over the player's level right now (they may be down),
    /// under the weather; `None` on a level not under the open sky.
    pub fn sky(&self) -> Option<&'a Sky> {
        self.snapshot.sky.as_ref()
    }

    /// The weather, which the player knows only under the open sky; `None` elsewhere.
    pub fn weather(&self) -> Option<Weather> {
        self.snapshot.weather()
    }

    /// Whether it snows: the rain or heavy rain of [`Self::weather`]
    /// falling as snow in the cold. Known only under the open sky, as the weather is.
    pub fn snows(&self) -> bool {
        self.snapshot.snows()
    }

    /// How deep the snow lies on open ground, in mm: known only under the open sky.
    pub fn snow_pack(&self) -> Option<u32> {
        self.snapshot.snow.as_ref().map(|s| s.pack / 1000)
    }

    /// The temperature of the air where the player is, which they feel,
    /// in dungeons and under the open sky alike, a hot or a cold room's included (the status bar
    /// shows it).
    pub fn temperature(&self) -> Temperature {
        self.snapshot.temperature
    }

    /// Steady light at a visible cell that no single source gives: ambient light plus sky light
    /// (under the open sky: the sun's and the moons') plus a sanctuary's glow; `None` for cells
    /// not in view. With every [`SeenLight`] contribution to the cell added, it is
    /// [`PerceptionView::light`].
    pub fn base_light(&self, p: Pos) -> Option<Light> {
        self.snapshot.is_visible(p).then(|| self.snapshot.base[p])
    }

    /// Sounds the player heard during the last turn from sources they do not see, in the order
    /// heard: the kind, how loud, and roughly where (a cell the player does not see) — never who or
    /// what made them. Sounds whose source the player sees are not here: the player sees what
    /// happens.
    pub fn sounds(&self) -> &'a [PerceivedSound] {
        &self.snapshot.sounds
    }

    /// The music the player hears played in the world this turn (`perception/played.rs`,
    /// #2457), the loudest first: the piece, the instrument's cell, how loud, and whether the
    /// player sees the instrument. Heard by the noise rules, never who plays it.
    pub fn played(&self) -> &'a [crate::perception::Played] {
        &self.snapshot.played
    }

    /// The loudest sound perceived at `p`, if any.
    pub fn sound_at(&self, p: Pos) -> Option<&'a PerceivedSound> {
        self.snapshot
            .sounds
            .iter()
            .filter(|s| s.pos == p)
            .max_by_key(|s| s.volume)
    }

    /// What the player senses on the cells they do not see (the Fyrwit's Sense power,
    /// `perception/sensed.rs`), in position order: empty without one.
    pub fn sensed(&self) -> &'a [crate::perception::Sensed] {
        &self.snapshot.sensed
    }

    /// What the player senses at `p`, if anything ([`PerceptionView::sensed`]).
    pub fn sensed_at(&self, p: Pos) -> Option<&'a crate::perception::Sensed> {
        (self
            .snapshot
            .sensed
            .binary_search_by_key(&p, |s| s.pos)
            .ok())
        .map(|i| &self.snapshot.sensed[i])
    }
}
