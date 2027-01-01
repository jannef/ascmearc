//! Foraging in the wild: [`Action::Forage`], the Forage ability,
//! Survival's use.
//!
//! - **Who**: an actor trained in a skill with the `forage` benefit (Survival,
//!   `data/skills/`), [`crate::skills::Skills::trains_effect`], while `data/forage.toml`
//!   exists. Anyone else is told "You do not know how to live off the land." and no time passes.
//! - **Where** ([`forage_ground`]): on the overworld, by the landscape of the terrain underfoot;
//!   on the walk (`world:0`) and in a local area (`local:x,y`), by the land of the cell
//!   underfoot as the square is grown (`mapgen::local::land_at`: its square's, or a neighbour's
//!   across a border, a road's square the land it is made as). Only a landscape with a row in `data/forage.toml` (land: not
//!   a road or water), and never standing in water or on ice. Anywhere else is refused, taking
//!   no time ("There is nothing to forage here."), and the abilities menu leaves it out.
//!   Towns, dungeons, and hand-made
//!   outdoor levels are not the wild.
//! - **Time**: the file's `seconds`, in turns of the `forage` action ([`World::keep_at`], the
//!   rest's machinery; the last turn cut short to end on time): a creature coming into view, a
//!   message, or a blow stops it, and a forage cut short finds nothing (the time is spent). It
//!   makes no noise of its own, as a rest makes none.
//! - **The find**, once the time is up: the ground's `chance` plus what Survival gives
//!   ([`Effect::Forage`], through [`crate::world::Actor::skill_effect`]), at most 100, one draw
//!   of the gameplay stream; found, one of the ground's `finds` by weight (one draw) and its
//!   `count` (a draw per die). The food is made now (fresh, `rot::made_at`) and goes into the
//!   pack (packs have no limit but the burden). "You gather 2 handfuls of berries." / "You find
//!   nothing worth eating." Then Survival may earn a training mark ([`Use::Forage`], the
//!   training stream). Nothing is remembered of a forage: the same spot may be tried again at
//!   once, and foraging never runs out.
//! - **A herbalist's extra find**: when the find was made and the player is trained in a
//!   skill with the `herbs` benefit (Herbalism), and the ground has `herbs`, one more draw of
//!   the gameplay stream with the benefit's chance; made, one of the herbs by weight (one draw),
//!   one of it, fresh, into the pack: "Your eye for herbs finds an angelica root besides."
//!   Nobody else draws, so a forage without Herbalism draws as it did. Herbalism's mark is
//!   [`Use::Forage`] too.
//!
//! [`Action::Forage`]: crate::action::Action::Forage

use crate::action::Event;
use crate::chunk::Chunk;
use crate::content::{
    ActionKind, Content, ForageGround, Landscape, LevelKind, ObjectId, SURFACE, parse_local_area,
};
use crate::geom::Pos;
use crate::lang::{MessageId, Msg};
use crate::magic::loot::pick_weighted;
use crate::msg;
use crate::object::Stack;
use crate::rng::{Rng, draw};
use crate::skills::{Effect, Use};
use crate::time::Duration;
use crate::world::turn::rest::Ended;
use crate::world::{LevelState, Spent, World};

/// The ground a forage at `at` on `level` would search (module docs): `None` where nothing can
/// be foraged.
pub(crate) fn forage_ground<'a>(
    content: &'a Content,
    run: (&str, u64),
    level: &LevelState,
    at: Pos,
) -> Option<&'a ForageGround> {
    let rules = content.forage();
    if level.water_at(content, at).is_some() {
        return None;
    }
    rules.ground(landscape_at(content, run, level, at)?)
}

/// The landscape of the wild at `at` on `level` of the run of campaign `campaign` with `seed`:
/// the overworld's cell; on the walk, the land of the cell in a land square (its record a local
/// area's, `local:x,y`, `mapgen::local::land_at`), and so in a local area of its own; `None`
/// anywhere else (a dungeon, a town, a hand-made level's square), but the land round a branch's
/// entrance is land like any other. What a forage searches, and where wood is free for arrows
/// (`world/crafting/fletch.rs`).
pub(crate) fn landscape_at(
    content: &Content,
    (campaign, seed): (&str, u64),
    level: &LevelState,
    at: Pos,
) -> Option<Landscape> {
    if level.kind() == LevelKind::Overworld {
        return content.terrain(level.terrain_at(at)?).landscape;
    }
    // On the walk `at` is the world's cell; in a local area of its own, the square's.
    let id = level.record_at(at).id;
    let round_a_cave = || {
        (content.is_entrance(&id) && !level.comes_to(content, (SURFACE, &id), at)).then(|| {
            let c = Chunk::of(at);
            Pos::new(c.x, c.y)
        })
    };
    let cell = parse_local_area(&id).or_else(round_a_cave)?;
    let (w, h) = crate::mapgen::local::SIZE;
    let at = Pos::new(
        cell.x * w + at.x.rem_euclid(w),
        cell.y * h + at.y.rem_euclid(h),
    );
    let map = content.overworld_of(campaign)?;
    crate::mapgen::local::land_at(content, map, seed, at)
}

impl World {
    /// The player begins to forage; refused, taking no time, untrained or out of the wild.
    pub(in crate::world) fn start_forage(&mut self) -> Spent {
        let content = self.content.clone();
        let me = self.state.player();
        if !crate::ability::Ability::Forage.had_by(me, &content) {
            return self.refuse(msg::skills::FORAGE_UNTRAINED);
        }
        let rules = content.forage();
        if forage_ground(
            &content,
            (&self.state.campaign, self.state.seed),
            self.state.current(),
            self.player_pos(),
        )
        .is_none()
        {
            return self.refuse(msg::skills::NOTHING_TO_FORAGE);
        }
        self.say(msg::skills::FORAGE_START);
        Spent::Forage(rules.seconds)
    }

    /// Forages turn after turn until its time is up or something stops it (module docs): its
    /// last turn cut short to end exactly when its time is up, whatever the player's speed, as
    /// a rest's is.
    pub(in crate::world) fn forage(&mut self, seconds: u32, events: &mut Vec<Event>) {
        let until = self.state.time + Duration::seconds(u64::from(seconds));
        let turn = self.price_of(self.state.player, ActionKind::Forage);
        let ended = self.keep_at(
            events,
            |w| w.state.time < until,
            |w, _| turn.min(w.price_until(until)),
        );
        match ended {
            Ended::Died => {}
            _ if self.state.time >= until => self.forage_done(),
            Ended::Came(came) => {
                let came = self.came_msg(came);
                self.say(Msg::new(msg::skills::FORAGE_BROKEN_BY).role("came", came));
            }
            Ended::Said | Ended::Done => self.say(msg::skills::STOP_FORAGING),
        }
    }

    /// A forage ran its time: the chance, and the find (module docs).
    fn forage_done(&mut self) {
        let content = self.content.clone();
        let Some(ground) = forage_ground(
            &content,
            (&self.state.campaign, self.state.seed),
            self.state.current(),
            self.player_pos(),
        ) else {
            self.say(msg::skills::NOTHING_TO_EAT);
            return;
        };
        let bonus = self.state.player().skill_effect(&content, Effect::Forage);
        let mut rng = draw!(self, "forage/food/player");
        match food(ground, bonus, &mut rng) {
            Some((object, count)) => {
                self.take_find(object, count, msg::skills::FORAGED);
                self.forage_herbs(ground);
            }
            None => self.say(msg::skills::NOTHING_TO_EAT),
        }
        if self.trains(Use::Forage) {
            self.train(Use::Forage);
        }
    }

    /// A herbalist's extra find on a forage that found something (module docs): nothing drawn
    /// for one untrained in Herbalism, or on ground with no herbs.
    fn forage_herbs(&mut self, ground: &ForageGround) {
        let content = self.content.clone();
        let me = self.state.player();
        if ground.herbs.is_empty() || !me.skills.trains_effect(&content, Effect::Herbs) {
            return;
        }
        let chance = me.skill_effect(&content, Effect::Herbs);
        let mut rng = draw!(self, "forage/herbs/player");
        if let Some(herb) = find(chance, &ground.herbs, &mut rng) {
            self.take_find(herb, 1, msg::skills::HERBS_BESIDES);
        }
    }

    /// The player takes `count` of `object`, found just now and so fresh, said by `line`.
    fn take_find(&mut self, object: ObjectId, count: u32, line: MessageId) {
        let content = self.content.clone();
        let mut stacks = [Stack::new(object, count)];
        crate::rot::made_at(&mut stacks, &content, self.state.time);
        let [stack] = stacks;
        let what = self.lore().phrase(&stack);
        self.say(Msg::new(line).role("what", what));
        self.edit_player().inventory.add(stack, &content);
    }
}

/// The food a forage of `ground` finds, and how many: one of its finds, by its chance and
/// `bonus`.
pub(super) fn food(ground: &ForageGround, bonus: i32, rng: &mut Rng) -> Option<(ObjectId, u32)> {
    let food = find(i32::from(ground.chance) + bonus, &ground.finds, rng)?;
    Some((food, ground.count.roll(rng).max(1).unsigned_abs()))
}

/// One of `finds` by its weight, `chance` percent of the time.
pub(super) fn find(chance: i32, finds: &[(ObjectId, u32)], rng: &mut Rng) -> Option<ObjectId> {
    let found = rng.chance(chance.clamp(0, 100).unsigned_abs());
    found.then(|| pick_weighted(rng, finds).copied()).flatten()
}
