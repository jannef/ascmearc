//! Targeting: aiming a shot (`f`), a throw (`t`), a spell scroll read
//! (`r`), or an ability that asks for a cell (throwing one's voice) with a cursor on the map,
//! ADOM-like. It is an input mode like look mode, not a screen: no game time passes until the
//! missile is loosed, the scroll read, or the ability used.
//!
//! The cursor starts on the last target, a creature, if the player still sees it, else on the
//! nearest creature in view that is hostile, else on the player.
//! Tab and Shift-Tab cycle through the creatures in view, nearest first; the direction keys move
//! the cursor freely. Enter (or the key that started it, [`Aim::confirmed_by`]) looses the missile
//! and remembers the target; Esc cancels. Enter and Tab are fixed keys (`settings::fixed`).
//!
//! The line of fire ([`Line`]) is the integer line the rules fly a missile along
//! ([`Pos::ray`]), drawn as faint dots from the player toward the cursor, as far as the player
//! knows it: it ends before the first cell they know to be solid, and at the edge of the range.
//! A target beyond something solid or behind a creature in the way is blocked (a bolt runs
//! through creatures: only what is solid blocks it), one beyond the range out of range; the
//! message line says so (never color alone). No chance to hit is shown. A burst read or cast so
//! close that it may catch the player asks first ([`Aim::catches_reader`]). A spell is aimed by its
//! shape: a burst, a ray, or a bolt as a scroll's burst (stopped by the first creature in the way;
//! a `seeking` ray or bolt, Magic missile, through creatures), a line as a scroll's bolt (through creatures), a cone as the fan of cells it would reach, a
//! touch at the cell next to the player; its reach is the player's own, Willpower counted. A spell
//! aimed at a corpse flies nowhere: its cursor starts on the nearest corpse the player sees, Tab
//! cycles the corpses, and a cell without one says so. A spell aimed at a lock (Knock) starts on
//! the first lock beside the player, Tab cycles those, and a cell without one says so. Any other
//! ability (and a hex) flies nowhere: it draws no line, and a cell the player does not see (or a
//! solid one) is the muted red of a blocked target, "You do not see there.". Everything here
//! reads the perception snapshot only.

use super::look;
use super::text::{target as T, ui, ui_with};
use crate::client::watch::{Seen, Tracked};
use crate::game::Game;
use crate::input::{InputMode, KeyCommand, next_of};
use crate::looks::FILL_GLYPH;
use crate::render::color::LinearRgba;
use crate::render::console::Console;
use crate::render::free_glyph::{FreeGlyph, FreeGlyphs, Own};
use crate::render::grid::{MapGrid, point};
use crate::settings::fixed;
use crate::settings::{Role, Settings};
use ascmearc_simulation::ability::Ability;
use ascmearc_simulation::color::Rgb;
use ascmearc_simulation::content::{
    ActionKind, ClassActive, Shape, SpellData, SpellId, SpellPurpose,
};
use ascmearc_simulation::fov::radius2;
use ascmearc_simulation::lang::{Arg, Phrase};
use ascmearc_simulation::perception::{CellView, PerceptionView, SeenActor};
use ascmearc_simulation::world::{ActorId, cone_cells};
use ascmearc_simulation::{Action, Dir, Pos, ReadTarget};

/// The warrior's Charge, aimed as a rush is: the straight line to the foe, which a wall or a
/// creature on it blocks.
const CHARGE: Ability = Ability::Class(ClassActive::Charge);

/// The path's dots: faint, warm, and never lit, so the line reads in the dark too.
pub const PATH_GLYPH: char = '·';
pub const PATH_COLOR: Rgb = Rgb::new(0xe0, 0xb0, 0x50);
pub const PATH_ALPHA: f32 = 0.55;
/// The wash over each cell of the path, under its dot: on autumn grass the ground's own dots are
/// as yellow, and on snow a dot is too faint. Deep, so that it shows on white as on dark ground.
const PATH_WASH: Rgb = Rgb::new(0xc0, 0x80, 0x20);
const PATH_WASH_ALPHA: f32 = 0.4;
/// The cursor on a target refused ([`Refusal`]): muted red.
const BLOCKED_BG: Rgb = Rgb::new(0xc8, 0x70, 0x60);

/// What the player aims.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AimKind {
    /// A shot with the readied missile weapon (`f`).
    Fire,
    /// A throw of inventory stack `usize` (`t`).
    Throw(usize),
    /// Reading the spell scroll of inventory stack `usize` at a cell (`r`).
    Read(usize),
    /// Using the wand or rod of inventory stack `usize`, ready in the missile weapon slot (`t`).
    Zap(usize),
    /// Using an ability that asks for a cell (from the abilities menu, or its key).
    Ability(Ability),
}

/// Aiming: what, and where the cursor is (a level position).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Aim {
    pub kind: AimKind,
    pub at: Pos,
}

/// The creature the player last loosed a missile at, and on which level: remembered for a quick
/// shot again (`f`, then Enter).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LastTarget(pub Option<(String, ActorId)>);

impl LastTarget {
    /// Remembers the creature the player sees under `aim`'s cursor; an empty cell (or the
    /// player's own) leaves no last target.
    pub fn remember(&mut self, view: &PerceptionView<'_>, aim: Aim) {
        self.0 = match view.actor_at(aim.at) {
            Some(actor) if aim.at != view.viewer() => Some((view.level_id().to_string(), actor.id)),
            _ => None,
        };
    }

    /// Where the last target is now, if the player still sees that creature.
    fn now(&self, view: &PerceptionView<'_>) -> Option<Pos> {
        let (level, id) = self.0.as_ref()?;
        if level != view.level_id() {
            return None;
        }
        view.actors().iter().find(|a| a.id == *id).map(|a| a.pos)
    }
}

/// The creatures in view but the player and their allies (their own side is
/// no one's target, unless the player is in blind fury), nearest first (ties: the lower id): what
/// Tab cycles, each with whether the player may strike it (`PerceptionView::may_strike`: a
/// hostile, or anyone in blind fury).
fn targets(view: &PerceptionView<'_>) -> Vec<(Pos, bool)> {
    (in_view(view).into_iter())
        .map(|a| (a, view.may_strike(a)))
        .filter(|&(a, strike)| strike || !a.ally)
        .map(|(a, strike)| (a.pos, strike))
        .collect()
}

/// Whether a creature the player may strike is seen at `p`.
pub fn foe_at(view: &PerceptionView<'_>, p: Pos) -> bool {
    view.actor_at(p).is_some_and(|a| view.may_strike(a))
}

/// The creatures the player sees but themselves, nearest first (ties: the lower id).
pub(super) fn in_view<'a>(view: &'a PerceptionView<'_>) -> Vec<&'a SeenActor> {
    let me = view.viewer();
    let mut seen: Vec<_> = view.actors().iter().filter(|a| a.pos != me).collect();
    seen.sort_by_key(|a| (a.pos.dist2(me), a.id));
    seen
}

impl AimKind {
    /// What `t` aims: the wand, rod, missile weapon or throw the player has ready, if any.
    pub fn readied(view: &PerceptionView<'_>) -> Option<Self> {
        if let Some(item) = view.ready_wand().or(view.ready_rod()) {
            Some(AimKind::Zap(item))
        } else if view.ready_to_fire().is_some() {
            Some(AimKind::Fire)
        } else {
            view.ready_to_throw().map(AimKind::Throw)
        }
    }

    /// The play command a prompt names beside Enter as looser: the key that starts the aim (`t`
    /// for a shot, a throw, a zap, `r` for a scroll, `a` for an ability).
    pub fn confirm(self) -> KeyCommand {
        match self {
            AimKind::Fire | AimKind::Zap(_) | AimKind::Throw(_) => KeyCommand::Missile,
            AimKind::Read(_) => KeyCommand::Read,
            AimKind::Ability(_) => KeyCommand::Abilities,
        }
    }
}

impl Aim {
    /// Whether play command `command` looses this aim as Enter does: the key that started it
    /// (the owner), and `t` for any shot or throw. An ability is started from the
    /// abilities menu, its quick repeat, or its own key (Throw your voice).
    pub fn confirmed_by(&self, command: KeyCommand) -> bool {
        use KeyCommand::{Abilities, Missile, Read, RepeatAbility, Throw, ThrowVoice};
        match self.kind {
            AimKind::Fire | AimKind::Zap(_) => command == Missile,
            AimKind::Throw(_) => matches!(command, Missile | Throw),
            AimKind::Read(_) => command == Read,
            AimKind::Ability(ability) => {
                matches!(command, Abilities | RepeatAbility)
                    || (command == ThrowVoice && ability == Ability::ThrowVoice)
            }
        }
    }

    /// Starts aiming `kind`: on the last target if it is still seen and within range, else on
    /// the nearest hostile creature in view within range, else on the player. A kind with no
    /// known range limits nothing.
    pub fn start(kind: AimKind, view: &PerceptionView<'_>, last: &LastTarget) -> Self {
        let me = view.viewer();
        let reach = Self { kind, at: me }.range(view).map(radius2);
        let in_range = |p: &Pos| reach.is_none_or(|r| p.dist2(me) <= r);
        if aims_corpse(view, kind) {
            let at = (view.corpses_in_sight().into_iter().find(in_range)).unwrap_or(me);
            return Self { kind, at };
        }
        if aims_lock(view, kind) {
            let at = view.locks_beside().into_iter().next().unwrap_or(me);
            return Self { kind, at };
        }
        let hostile = (targets(view).into_iter())
            .filter(|&(_, strike)| strike)
            .map(|(p, _)| p)
            .find(in_range);
        let at = (last.now(view).filter(in_range)).or(hostile).unwrap_or(me);
        Self { kind, at }
    }

    /// The cursor moved one cell in `dir`, kept on the level.
    pub fn step(self, dir: Dir, view: &PerceptionView<'_>) -> Self {
        let to = self.at.step(dir);
        let at = Pos::new(
            to.x.clamp(0, view.width() - 1),
            to.y.clamp(0, view.height() - 1),
        );
        Self { at, ..self }
    }

    /// The cursor on the next creature in view (`forward`), or the one before: from the one it
    /// is on, else the nearest (or the farthest going back).
    pub fn cycle(self, view: &PerceptionView<'_>, forward: bool) -> Self {
        let targets: Vec<Pos> = if aims_corpse(view, self.kind) {
            view.corpses_in_sight()
        } else if aims_lock(view, self.kind) {
            view.locks_beside()
        } else {
            targets(view).into_iter().map(|(p, _)| p).collect()
        };
        let at = next_of(&targets, Some(self.at), forward).unwrap_or(self.at);
        Self { at, ..self }
    }

    /// How far what is aimed flies, if the player has it ready.
    pub fn range(&self, view: &PerceptionView<'_>) -> Option<i32> {
        match self.kind {
            AimKind::Fire => view.ready_to_fire().map(|(_, _, range)| range),
            AimKind::Throw(item) => view.throw_range(item),
            // A scroll of a spell reaches as far as the player casts it.
            AimKind::Read(_) => view
                .own_spell_reach(spell_of(view, self.kind)?)
                .and_then(|r| r.range),
            // A weapon ability's shot (Gap shot, Volley) flies as far as a shot.
            AimKind::Ability(ability) if is_shot(view, ability) => {
                view.ready_to_fire().map(|(_, _, range)| range)
            }
            // A wand's spell reaches as far as the player casts it, once they know what it is.
            // A rod's effect reaches as far as the player's Willpower carries it, once they
            // know what it is.
            AimKind::Zap(item) => match spell_of(view, self.kind) {
                Some(s) => view.own_spell_reach(s)?.range,
                None => view.own_rod(item).map(|(_, reach)| reach),
            },
            // A spell reaches as far as the player casts it, Willpower counted.
            AimKind::Ability(Ability::Spell(spell)) => {
                view.own_spell_reach(spell).and_then(|r| r.range)
            }
            AimKind::Ability(ability) => ability.reach_at(view.content(), view.time()),
        }
    }

    /// The action that looses it at the cursor (`None`: an ability that aims at no cell).
    pub fn action(&self, content: &ascmearc_simulation::content::Content) -> Option<Action> {
        Some(match self.kind {
            AimKind::Fire | AimKind::Zap(_) => Action::Fire(self.at),
            AimKind::Throw(item) => Action::Throw { item, at: self.at },
            AimKind::Read(item) => Action::Read {
                item,
                target: Some(ReadTarget::Cell(self.at)),
            },
            AimKind::Ability(ability) => return ability.action_at(content, self.at),
        })
    }

    /// The line of fire to the cursor, as the player knows it: a spell's by its shape (a scroll
    /// read casts one too). An ability flies nowhere: no line, only whether the player sees the
    /// cursor's cell and it is within reach.
    pub fn line(&self, view: &PerceptionView<'_>) -> Line {
        if let Some(spell) = cast_spell(view, self.kind) {
            return self.spell_line(view, spell);
        }
        if let AimKind::Ability(ability) = self.kind
            && !is_shot(view, ability)
            && ability != CHARGE
        {
            return sight_line(view, self.at, ability.reach_at(view.content(), view.time()));
        }
        line_of(view, view.viewer(), self.at, self.range(view), true)
    }

    /// The line of a spell the player casts, by its shape (module docs).
    fn spell_line(&self, view: &PerceptionView<'_>, spell: &SpellData) -> Line {
        let range = self.range(view);
        let me = view.viewer();
        if spell.aims_corpse() {
            let mut line = sight_line(view, self.at, range);
            if line.refusal.is_none() && !view.corpse_at(self.at) {
                line.refusal = Some(Refusal::NoCorpse);
            }
            return line;
        }
        if spell.aims_lock() {
            // A lock beside is reached by touch, whether or not it lets the light through (a
            // closed door does not), so sight has no say.
            let locked = view.locks_beside().contains(&self.at);
            return Line {
                cells: Vec::new(),
                refusal: (!locked).then_some(Refusal::NoLock),
            };
        }
        match spell.shape {
            // A hex falls on whom the player sees there; a touch reaches the next cell.
            _ if spell.kind == SpellPurpose::Hex => sight_line(view, self.at, range),
            Shape::Touch | Shape::Myself => sight_line(view, self.at, Some(1)),
            Shape::Line => line_of(view, me, self.at, range, false),
            Shape::Cone => {
                let content = view.content();
                let solid = |p: Pos| match view.cell(p) {
                    CellView::Visible(t) | CellView::Remembered(t) => {
                        !content.terrain(t).transparent
                    }
                    CellView::Unknown => false,
                };
                Line {
                    cells: cone_cells(me, self.at, range.unwrap_or(1), solid),
                    refusal: (self.at == me).then_some(Refusal::Unseen),
                }
            }
            // A seeking one flies past whoever stands between.
            Shape::Ray | Shape::Bolt if spell.seeking => line_of(view, me, self.at, range, false),
            Shape::Burst | Shape::Ray | Shape::Bolt => line_of(view, me, self.at, range, true),
        }
    }

    /// Whether the burst a scroll read at the cursor goes off near enough to catch the player,
    /// as far as they know (the rules': it flies along the line of fire and
    /// goes off on the first creature they see in its way, before the first cell they know is
    /// solid, or on the cursor; the player within its radius of that, walls between not
    /// counted). Returns what would catch them, the spell's noun (`spell_noun:<id>`,
    /// "fireball"); `None` for anything else, and for a player their own bursts spare (Scroll
    /// savant).
    pub fn catches_reader(&self, view: &PerceptionView<'_>) -> Option<Phrase> {
        if view.bursts_spare_me() {
            return None;
        }
        // A burst the player casts at their own reach, read from a scroll or not.
        let (radius, range, noun) = match self.kind {
            AimKind::Ability(_) | AimKind::Read(_) | AimKind::Zap(_) => {
                let id = spell_of(view, self.kind)?;
                let spell = cast_spell(view, self.kind).filter(|s| s.shape == Shape::Burst)?;
                let reach = view.own_spell_reach(id)?;
                (
                    reach.radius?,
                    reach.range?,
                    view.content().spell_noun_phrase(spell),
                )
            }
            // A flask whose type the player knows, of a burst that harms (a hex's spares its
            // thrower): its splash at its own rung, as far as they throw it.
            AimKind::Throw(item) => {
                let stack = view.inventory().get(item)?;
                let content = view.content();
                let flask = (content.object(stack.object).flask.as_ref())
                    .filter(|_| view.lore().is_identified(stack.object))?;
                let spell = content.spell(flask.spell);
                if spell.shape != Shape::Burst || spell.kind != SpellPurpose::Damage {
                    return None;
                }
                let radius = flask.splash(content).radius?;
                (
                    radius,
                    view.throw_range(item)?,
                    content.spell_noun_phrase(spell),
                )
            }
            _ => return None,
        };
        let me = view.viewer();
        let content = view.content();
        let solid = |p: Pos| match view.cell(p) {
            CellView::Visible(t) | CellView::Remembered(t) => !content.terrain(t).transparent,
            CellView::Unknown => false,
        };
        let mut center = me;
        let steps = me.chebyshev(self.at).clamp(0, range.max(0)) as usize;
        for p in me.ray(self.at).take(steps) {
            if solid(p) {
                break;
            }
            center = p;
            if view.actor_at(p).is_some() {
                break;
            }
        }
        // A corpse burst flies nowhere: it goes off where the corpse lies.
        if aims_corpse(view, self.kind) {
            center = self.at;
        }
        (me.dist2(center) <= radius2(radius)).then_some(noun)
    }

    /// The prompt in the message line: what is aimed, and how. `ready` names the missile (a
    /// phrase, "an arrow" said `counted`) or the ability; `confirm` is the key of
    /// [`AimKind::confirm`] as bound, Enter and Tab are fixed.
    pub fn prompt(&self, ready: Arg, confirm: &str) -> String {
        let text = match self.kind {
            AimKind::Fire => T::PROMPT_FIRE,
            AimKind::Throw(_) => T::PROMPT_THROW,
            AimKind::Read(_) => T::PROMPT_READ,
            AimKind::Zap(_) => T::PROMPT_ZAP,
            // `ready` names the ability ("Throw your voice").
            AimKind::Ability(_) => T::PROMPT_ABILITY,
        };
        let args = [
            ("ready", ready),
            ("next", Arg::text(fixed::NEXT_TARGET)),
            ("loose", Arg::text(fixed::LOOSE)),
            ("confirm", Arg::text(confirm)),
        ];
        ui_with(text, &args)
    }
}

/// The line of fire from the player to the cursor, as the player knows it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Line {
    /// The cells the path is drawn over, from the player's neighbor on: up to the cell before
    /// the cursor, or before the first cell known to be solid, or to the edge of the range.
    pub cells: Vec<Pos>,
    pub refusal: Option<Refusal>,
}

/// Why what is aimed would not reach the cursor. Where several hold, the first here is told.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// The cursor lies beyond the range.
    OutOfRange,
    /// For an ability that aims at a cell: the player does not see the cursor's cell, or it is
    /// solid.
    Unseen,
    /// For a spell aimed at a corpse: the player sees none on the cursor's cell.
    NoCorpse,
    /// For a spell aimed at a lock (Knock): the cursor's cell is no lock beside the player, as
    /// they know it.
    NoLock,
    /// Something solid the player knows of, or a creature they see, stands between them and the
    /// cursor.
    Blocked,
}

impl Refusal {
    /// It, said after the target's description: "Out of range.", "You do not see there.".
    pub fn text(self) -> String {
        ui(match self {
            Refusal::OutOfRange => T::OUT_OF_RANGE,
            Refusal::Unseen => T::UNSEEN,
            Refusal::NoCorpse => T::NO_CORPSE,
            Refusal::NoLock => T::NO_LOCK,
            Refusal::Blocked => T::BLOCKED,
        })
    }
}

/// Whether `ability` is a weapon ability's shot (Gap shot, Volley), aimed as a shot is: its
/// range and line of fire are the readied missile weapon's.
fn is_shot(view: &PerceptionView<'_>, ability: Ability) -> bool {
    let Ability::Weapon(_, id) = ability else {
        return false;
    };
    let active = view.content().weapon_ability(id).active;
    active.is_some_and(|a| a.action == ActionKind::Shoot)
}

/// The spell of `data/spells/` `kind` casts: one of the player's spells, a scroll of one read, or a
/// wand of one used, if the player knows what the wand is.
fn spell_of(view: &PerceptionView<'_>, kind: AimKind) -> Option<SpellId> {
    match kind {
        AimKind::Ability(Ability::Spell(spell)) => Some(spell),
        AimKind::Zap(item) => {
            let stack = view.inventory().get(item)?;
            (view.lore().is_identified(stack.object))
                .then(|| view.content().object(stack.object).wand.map(|w| w.spell))
                .flatten()
        }
        AimKind::Read(item) => {
            let stack = view.inventory().get(item)?;
            let read = view.content().object(stack.object).read.as_ref()?;
            read.scroll().map(|scroll| scroll.spell)
        }
        _ => None,
    }
}

/// Whether `kind` casts a spell aimed at a corpse.
fn aims_corpse(view: &PerceptionView<'_>, kind: AimKind) -> bool {
    cast_spell(view, kind).is_some_and(SpellData::aims_corpse)
}

/// Whether `kind` casts a spell aimed at the lock beside the player (Knock).
fn aims_lock(view: &PerceptionView<'_>, kind: AimKind) -> bool {
    cast_spell(view, kind).is_some_and(SpellData::aims_lock)
}

/// The spell `kind` casts when it is one of the player's spells or a scroll of one.
fn cast_spell<'v>(view: &PerceptionView<'v>, kind: AimKind) -> Option<&'v SpellData> {
    view.content().spell_of(spell_of(view, kind)?)
}

/// The line of fire from `from` to `to` for a missile that flies `range` cells (`None`: nothing
/// ready, so no range to mark), over what the player perceives: the cells they see or remember
/// are solid or not as they know them; cells never seen let it pass. A creature they see in the
/// way blocks it if `creatures_block` (not a bolt's).
fn line_of(
    view: &PerceptionView<'_>,
    from: Pos,
    to: Pos,
    range: Option<i32>,
    creatures_block: bool,
) -> Line {
    let content = view.content();
    let solid = |p: Pos| match view.cell(p) {
        CellView::Visible(t) | CellView::Remembered(t) => !content.terrain(t).transparent,
        CellView::Unknown => false,
    };
    let reach = range.map_or(i32::MAX, radius2);
    let mut cells = Vec::new();
    let mut blocked = from != to && solid(to);
    for p in from.ray(to).take_while(|&p| p != to) {
        if solid(p) {
            blocked = true;
            break;
        }
        if creatures_block && view.actor_at(p).is_some() {
            blocked = true;
        }
        if p.dist2(from) > reach {
            break;
        }
        cells.push(p);
    }
    let refusal = match to.dist2(from) > reach {
        true => Some(Refusal::OutOfRange),
        false => blocked.then_some(Refusal::Blocked),
    };
    Line { cells, refusal }
}

/// The "line" of an ability aimed at `at` that reaches `range` cells: no cells to draw, whether
/// the player sees `at` (a cell they see that is not solid), and whether it is within reach.
fn sight_line(view: &PerceptionView<'_>, at: Pos, range: Option<i32>) -> Line {
    let me = view.viewer();
    let seen = match view.cell(at) {
        CellView::Visible(t) => view.content().terrain(t).transparent,
        CellView::Remembered(_) | CellView::Unknown => false,
    };
    let refusal = match range.is_some_and(|r| at.dist2(me) > radius2(r)) {
        true => Some(Refusal::OutOfRange),
        false => (!seen).then_some(Refusal::Unseen),
    };
    Line {
        cells: Vec::new(),
        refusal,
    }
}

/// The cells the way ahead is drawn over in input mode `mode`: the line of fire while aiming,
/// the way there in look mode, where the mouse points, and with a place picked in the go menu,
/// none otherwise.
pub(super) fn path_cells(view: &PerceptionView<'_>, mode: InputMode) -> Vec<Pos> {
    let to = match mode {
        InputMode::Aim(aim) => return aim.line(view).cells,
        InputMode::Look(to) => to,
        // A click walks to no foe.
        InputMode::Point(to) if !foe_at(view, to) => to,
        InputMode::Go(Some(place)) => place.at,
        _ => return Vec::new(),
    };
    let way = view.way_to(to).unwrap_or_default();
    (view.viewer().walk(&way).skip(1))
        .filter(|&p| p != to)
        .collect()
}

/// Seconds the mouse rests on a cell before the way there is looked for: a search of all the
/// land known takes longer than a frame has.
pub(super) const REST: f32 = 0.1;

/// The way ahead as drawn: its cells ([`path_cells`]) but those where a creature stands, found
/// again when the run or the input mode changes, and their dots.
#[derive(Debug, Default)]
pub(super) struct Path {
    pub cells: Vec<Pos>,
    /// They are to be found anew.
    due: bool,
    /// When the mouse will have rested ([`REST`]): nothing is looked for before, in seconds.
    pub rests: f32,
    seen: [Seen; 2],
    own: Own,
}

impl Path {
    /// Takes in the run and the input mode as they are at `now`, in seconds.
    pub fn look(&mut self, game: &Tracked<Game>, mode: &Tracked<InputMode>, now: f32) {
        let run = self.seen[0].changed(game.revision());
        if self.seen[1].changed(mode.revision()) || run {
            self.due = true;
            self.cells.clear();
        }
        if self.due && now >= self.rests {
            self.due = false;
            let view = game.world.perception();
            self.cells = path_cells(&view, **mode);
            self.cells.retain(|&p| view.actor_at(p).is_none());
        }
    }

    /// Draws the dots and their wash on the free-glyph layer: faint, unlit (so they read in the dark), in the
    /// palette's colors; kept from the last frame when they are the same (`FreeGlyphs::renew`).
    pub fn emit(&mut self, grid: &MapGrid, settings: &Tracked<Settings>, free: &mut FreeGlyphs) {
        let color = |rgb: Rgb, alpha: f32| {
            let c = settings.palette.apply(rgb, Role::Fg);
            LinearRgba::from_srgb_u8(c.r, c.g, c.b).with_alpha(alpha)
        };
        let wash = color(PATH_WASH, PATH_WASH_ALPHA);
        let dot = color(PATH_COLOR, PATH_ALPHA);
        for p in &self.cells {
            let at = grid.to_screen(point(*p));
            (self.own).push(FreeGlyph::upright(at, FILL_GLYPH, wash));
            (self.own).push(FreeGlyph::upright(at, PATH_GLYPH, dot));
        }
        free.renew(&mut self.own);
    }
}

/// Draws the cursor at console cell `at` over level cell `p`: the look cursor, or on a target
/// refused, the same on a muted red.
pub fn draw_cursor(
    console: &mut Console,
    at: (i32, i32),
    view: &PerceptionView<'_>,
    p: Pos,
    line: &Line,
) {
    let bg = (line.refusal).map_or(look::CURSOR_BG, |_| BLOCKED_BG);
    look::draw_cursor_on(console, at, view, p, bg);
}

#[cfg(test)]
mod tests {
    use super::*;
    use ascmearc_simulation::World;
    use ascmearc_simulation::content::Content;
    use std::sync::Arc;

    fn line(view: &PerceptionView<'_>, from: Pos, to: Pos, range: Option<i32>) -> Line {
        line_of(view, from, to, range, true)
    }

    #[test]
    fn the_way_to_where_the_mouse_points_waits_for_it_to_rest() {
        let world = World::new(crate::test_support::CONTENT.clone(), "showcase", None);
        let game = Tracked::new(Game::from_world(world.expect("a run"), "tamsin-1".into()));
        let view = game.world.perception();
        let far = (0..view.height())
            .flat_map(|y| (0..view.width()).map(move |x| Pos::new(x, y)))
            .find(|&p| !path_cells(&view, InputMode::Point(p)).is_empty())
            .expect("a cell to walk to");
        let mut path = Path::default();
        let mut found = |mode: &Tracked<InputMode>, rests, now| {
            path.rests = rests;
            path.look(&game, mode, now);
            !path.cells.is_empty()
        };
        assert!(found(&Tracked::new(InputMode::Look(far)), 0.0, 0.0));
        let pointed = Tracked::new(InputMode::Point(far));
        assert!(!found(&pointed, REST, 0.0) && !found(&pointed, REST, REST / 2.0));
        assert!(found(&pointed, REST, REST));
    }

    fn arena() -> World {
        let content = crate::test_support::CONTENT.clone();
        let mut w = World::new(content, "arena", None).expect("arena");
        // The war band comes into the torchlight.
        for _ in 0..8 {
            w.apply(&Action::Wait);
        }
        w
    }

    #[test]
    fn the_cursor_starts_on_the_nearest_hostile_then_the_last_target() {
        let w = arena();
        let view = w.perception();
        let nearest = (targets(&view).into_iter())
            .find(|&(_, strike)| strike)
            .expect("a hostile creature in view")
            .0;
        let aim = Aim::start(AimKind::Fire, &view, &LastTarget::default());
        assert_eq!(aim.at, nearest);
        // A remembered creature still in view wins; one on another level does not.
        let other = targets(&view).last().expect("creatures").0;
        let mut last = LastTarget::default();
        last.remember(&view, Aim { at: other, ..aim });
        assert!(last.0.is_some());
        assert_eq!(Aim::start(AimKind::Fire, &view, &last).at, other);
        // An empty cell is not remembered, and clears what was.
        last.remember(
            &view,
            Aim {
                at: Pos::new(2, 2),
                ..aim
            },
        );
        assert_eq!(last.0, None);
        last.0 = Some(("hub".into(), ActorId(0)));
        assert_eq!(Aim::start(AimKind::Fire, &view, &last).at, nearest);
        // With no one in view, the cursor starts on the player.
        let content = crate::test_support::CONTENT.clone();
        let hub = World::new(content, "showcase", None).expect("hub");
        let view = hub.perception();
        let aim = Aim::start(AimKind::Throw(2), &view, &LastTarget::default());
        assert_eq!(
            aim,
            Aim {
                kind: AimKind::Throw(2),
                at: view.viewer()
            }
        );
    }

    #[test]
    fn the_cursor_starts_only_within_range() {
        let content = crate::test_support::CONTENT.clone();
        let spec: ascmearc_simulation::character::CharacterSpec =
            "human,wizard".parse().expect("a wizard");
        let mut w = World::start_run(content.clone(), "arena", Some(7), Some(&spec), None, true)
            .expect("a run");
        for action in ascmearc_simulation::action::parse_actions("xp:2000000 levelup:auto wait*8")
            .expect("ok")
        {
            w.apply(&action);
        }
        let view = w.perception();
        let me = view.viewer();
        let kind = AimKind::Ability(Ability::Spell(
            content.spell_id("arcane_bolt").expect("a spell"),
        ));
        let aim = Aim { kind, at: me };
        let reach = radius2(aim.range(&view).expect("a range"));
        let hostiles: Vec<Pos> = (targets(&view).into_iter())
            .filter(|&(_, strike)| strike)
            .map(|(p, _)| p)
            .collect();
        let (near, far) = (hostiles[0], *hostiles.last().expect("hostiles"));
        // The nearest hostile in range is preferred; the cursor never starts out of range.
        let started = Aim::start(kind, &view, &LastTarget::default()).at;
        assert_eq!(started, if near.dist2(me) <= reach { near } else { me });
        // A remembered creature out of range is skipped.
        let mut last = LastTarget::default();
        last.remember(&view, Aim { at: far, ..aim });
        let started = Aim::start(kind, &view, &last).at;
        let expect = if far.dist2(me) <= reach {
            far
        } else if near.dist2(me) <= reach {
            near
        } else {
            me
        };
        assert_eq!(started, expect);
        // Tab still reaches what is beyond it.
        assert_eq!(
            aim.cycle(&view, false).at,
            targets(&view).last().expect("targets").0
        );
    }

    #[test]
    fn tab_cycles_through_the_creatures_in_view_nearest_first() {
        let w = arena();
        let view = w.perception();
        let all: Vec<Pos> = targets(&view).into_iter().map(|(p, _)| p).collect();
        assert!(all.len() >= 3, "{all:?}");
        let me = view.viewer();
        assert!(all.windows(2).all(|w| w[0].dist2(me) <= w[1].dist2(me)));
        let aim = Aim {
            kind: AimKind::Fire,
            at: me,
        };
        let mut seen = Vec::new();
        let mut a = aim;
        for _ in 0..all.len() {
            a = a.cycle(&view, true);
            seen.push(a.at);
        }
        assert_eq!(seen, all, "forward from the nearest");
        assert_eq!(a.cycle(&view, true).at, all[0], "and round again");
        assert_eq!(aim.cycle(&view, false).at, *all.last().expect("some"));
        let second = Aim { at: all[1], ..aim };
        assert_eq!(second.cycle(&view, false).at, all[0]);
        // Moving keeps the cursor on the level.
        let corner = Aim {
            at: Pos::new(0, 0),
            ..aim
        };
        assert_eq!(corner.step(Dir::NW, &view).at, Pos::new(0, 0));
        assert_eq!(corner.step(Dir::SE, &view).at, Pos::new(1, 1));
    }

    #[test]
    fn the_line_of_fire_ends_at_what_is_solid_and_marks_range() {
        let content = crate::test_support::CONTENT.clone();
        let w = World::new(content, "showcase", None).expect("hub");
        let view = w.perception();
        let me = view.viewer();
        // Across the lit start room to the east.
        let east = Pos::new(me.x + 5, me.y);
        let open = line(&view, me, east, Some(10));
        let cells: Vec<Pos> = (1..5).map(|dx| Pos::new(me.x + dx, me.y)).collect();
        assert_eq!(
            open,
            Line {
                cells,
                refusal: None,
            }
        );
        assert_eq!(line(&view, me, east, Some(4)).cells.len(), 4);
        assert_eq!(
            line(&view, me, east, Some(4)).refusal,
            Some(Refusal::OutOfRange)
        );
        // Into the west wall and beyond: the path stops before the wall.
        let beyond = Pos::new(me.x - 9, me.y);
        let walled = line(&view, me, beyond, Some(12));
        assert_eq!(walled.refusal, Some(Refusal::Blocked));
        // Beyond the range as well: that is told.
        let far = line(&view, me, beyond, Some(8));
        assert_eq!(far.refusal, Some(Refusal::OutOfRange));
        assert_eq!(walled.cells.len(), (me.x - 1) as usize);
        assert!(walled.cells.iter().all(|p| p.x >= 1));
        // Aimed at the wall itself: blocked too.
        assert_eq!(
            line(&view, me, Pos::new(0, me.y), Some(12)).refusal,
            Some(Refusal::Blocked)
        );
        // No range given (nothing ready): never out of range.
        assert_ne!(
            line(&view, me, Pos::new(me.x + 6, me.y), None).refusal,
            Some(Refusal::OutOfRange)
        );
    }

    #[test]
    fn a_scroll_is_aimed_as_far_as_its_spell_reaches_and_close_bursts_ask() {
        // The trap hall's scrolls picked up: b fireball (range 10), c lightning (12 cells).
        let content = crate::test_support::CONTENT.clone();
        let mut w = World::new(content, "traps", None).expect("trap hall");
        // The lantern put down first, so the scrolls keep their letters.
        w.apply(&Action::Drop(ascmearc_simulation::Positions::of([0])));
        w.apply(&Action::Move(Dir::E));
        w.apply(&Action::PickUp(ascmearc_simulation::Positions::default()));
        let view = w.perception();
        let me = view.viewer();
        let fireball = Aim {
            kind: AimKind::Read(1),
            at: Pos::new(me.x, me.y - 1),
        };
        assert_eq!(fireball.range(&view), Some(10));
        assert_eq!(
            fireball.action(view.content()),
            Some(Action::Read {
                item: 1,
                target: Some(ReadTarget::Cell(fireball.at))
            })
        );
        // Next to the reader: it may catch them; far off it does not.
        let noun =
            |aim: &Aim| (aim.catches_reader(&view)).map(|p| view.content().english_of(&p, "bare"));
        assert_eq!(noun(&fireball).as_deref(), Some("fireball"));
        let far = Aim {
            at: Pos::new(me.x, me.y - 8),
            ..fireball
        };
        assert_eq!(far.catches_reader(&view), None);
        // A bolt never comes back at its reader; it reaches the length the reader casts
        // Lightning bolt at (its base, 8, at the reader's Willpower).
        let bolt = Aim {
            kind: AimKind::Read(2),
            ..fireball
        };
        assert_eq!(bolt.range(&view), Some(8));
        assert_eq!(bolt.catches_reader(&view), None);
        let text = bolt.prompt(Arg::text("a scroll of lightning"), "r");
        assert!(text.starts_with("Read a scroll of lightning:"), "{text}");
        assert!(text.contains("Enter or r reads"), "{text}");
    }

    /// A caster of `class` of a high level in the showcase's first room (a wizard's Arcane
    /// bolt, a druid's Flame), with `content`.
    fn caster(content: Arc<Content>, class: &str) -> World {
        let spec: ascmearc_simulation::character::CharacterSpec =
            format!("human,{class}").parse().expect("a caster");
        let mut w =
            World::start_run(content, "showcase", Some(7), Some(&spec), None, true).expect("a run");
        for action in
            ascmearc_simulation::action::parse_actions("xp:2000000 levelup:auto").expect("ok")
        {
            w.apply(&action);
        }
        w
    }

    /// The colour of the cursor of `aim`.
    fn cursor_bg(view: &PerceptionView<'_>, aim: Aim) -> Rgb {
        let mut console = Console::default();
        console.resize(1, 1);
        draw_cursor(&mut console, (0, 0), view, aim.at, &aim.line(view));
        console.get(0, 0).expect("the cell").bg
    }

    #[test]
    fn a_spell_aimed_at_a_corpse_says_when_there_is_none() {
        let content = crate::test_support::CONTENT.clone();
        let spell = |id: &str| content.spell_id(id).expect("a spell");
        let w = caster(content.clone(), "witch");
        let view = w.perception();
        assert!(view.corpses_in_sight().is_empty());
        for id in ["charnel_burst", "rouse_the_dead", "grave_feast"] {
            let kind = AimKind::Ability(Ability::Spell(spell(id)));
            // No corpse in sight: the cursor starts on the player, Tab finds nothing.
            let aim = Aim::start(kind, &view, &LastTarget::default());
            assert_eq!(aim.at, view.viewer(), "{id}");
            assert_eq!(aim.cycle(&view, true).at, view.viewer(), "{id}");
            let line = aim.line(&view);
            assert!(line.cells.is_empty(), "{id}: it flies nowhere");
            assert_eq!(
                line.refusal.map(Refusal::text).as_deref(),
                Some("There is no corpse there."),
                "{id}"
            );
            assert_eq!(cursor_bg(&view, aim), BLOCKED_BG, "{id}");
            assert_eq!(
                aim.action(view.content()),
                Some(Action::Cast(id.into(), Some(aim.at)))
            );
        }
    }

    #[test]
    fn a_spell_aimed_at_a_lock_starts_on_the_lock_beside() {
        let content = crate::test_support::CONTENT.clone();
        let mut w = World::new(content.clone(), "chests", None).expect("the chest hall");
        // Above the hall's locked chest (8,4).
        for action in ascmearc_simulation::action::parse_actions("move:SE move:E*4").expect("ok") {
            w.apply(&action);
        }
        let view = w.perception();
        let knock = content.spell_id("knock").expect("Knock");
        let kind = AimKind::Ability(Ability::Spell(knock));
        let aim = Aim::start(kind, &view, &LastTarget::default());
        assert_eq!(aim.at, Pos::new(8, 4));
        assert_eq!(aim.line(&view).refusal, None);
        assert_eq!(cursor_bg(&view, aim), look::CURSOR_BG);
        let bare = Aim {
            at: view.viewer(),
            ..aim
        };
        assert_eq!(cursor_bg(&view, bare), BLOCKED_BG);
    }

    #[test]
    fn a_spell_aimed_at_a_locked_door_beside_starts_there_with_nothing_to_say() {
        // A locked door east of the player: it hides what is behind it, but the lock is beside.
        let level = r##"
name = "Door"
ambient = [200, 200, 200, 0]
map = '''
#####
#@L.#
#####
'''
[legend]
"#" = "wall"
"." = "floor"
"L" = { terrain = "door_closed", lock = "door" }
"@" = { terrain = "floor", spawn = "player" }
"##;
        let mut files: ascmearc_simulation::content::ContentFiles = ascmearc_assets::files();
        files.insert("levels/door.toml", level);
        let scenario = "name = \"Door\"\nstart_level = \"door\"\nseed = 7\n";
        files.insert("scenarios/door.toml", scenario);
        let content = Arc::new(Content::load(&files).expect("the door loads"));
        let w = World::new(content.clone(), "door", None).expect("the door");
        let view = w.perception();
        let knock = content.spell_id("knock").expect("Knock");
        let kind = AimKind::Ability(Ability::Spell(knock));
        let aim = Aim::start(kind, &view, &LastTarget::default());
        assert_eq!(aim.at, Pos::new(2, 1));
        assert_eq!(aim.line(&view).refusal, None);
    }

    #[test]
    fn a_spell_is_aimed_by_its_shape_at_the_players_own_reach() {
        let content = crate::test_support::CONTENT.clone();
        let spell = |id: &str| content.spell_id(id).expect("a spell");
        let w = caster(content.clone(), "druid");
        let view = w.perception();
        let me = view.viewer();
        // Flame: as far as the druid casts it; close by, it may catch them.
        let burst = Aim {
            kind: AimKind::Ability(Ability::Spell(spell("flame"))),
            at: Pos::new(me.x + 1, me.y),
        };
        let reach = view.own_spell_reach(spell("flame")).expect("cast");
        assert_eq!(burst.range(&view), reach.range);
        let noun = burst
            .catches_reader(&view)
            .map(|p| view.content().english_of(&p, "bare"));
        assert_eq!(noun.as_deref(), Some("flame"));
        assert_eq!(
            burst.action(&content),
            Some(Action::Cast("flame".into(), Some(burst.at)))
        );
        // Arcane bolt, a wizard's line: dots along its way, as a scroll's bolt.
        let w = caster(content.clone(), "wizard");
        let view = w.perception();
        let line = Aim {
            kind: AimKind::Ability(Ability::Spell(spell("arcane_bolt"))),
            at: Pos::new(me.x + 4, me.y),
        };
        let cells = line.line(&view).cells;
        assert_eq!(cells.len(), 3, "{cells:?}");
        assert_eq!(line.catches_reader(&view), None);
        // The same spell as a cone: the fan of cells it reaches.
        let mut files = ascmearc_assets::files();
        files.insert(
            "data/spells/arcane_bolt.toml",
            "[[spell]]\ncomponents = [\"verbal\", \"somatic\"]\nid = \"arcane_bolt\"\nname = \"Arcane bolt\"\ndescription = \"x\"\n\
             difficulty = 14\nschool = \"evocation\"\nkind = \"damage\"\ndamage_type = \"force\"\n\
             shape = \"cone\"\nresolution = \"area\"\nlength = 3\ndamage = \"2d6\"\n",
        );
        let w = caster(Arc::new(Content::load(&files).expect("loads")), "wizard");
        let view = w.perception();
        let cone = line.line(&view);
        assert_eq!(cone.refusal, None);
        assert!(
            cone.cells.contains(&Pos::new(me.x + 2, me.y + 1)),
            "{cone:?}"
        );
        assert!(!cone.cells.contains(&Pos::new(me.x, me.y + 1)), "{cone:?}");
    }

    #[test]
    fn the_key_that_started_an_aim_looses_it() {
        use KeyCommand::{Abilities, Look, Missile, Read, RepeatAbility, Throw, ThrowVoice};
        let aim = |kind| Aim {
            kind,
            at: Pos::new(1, 1),
        };
        let fire = aim(AimKind::Fire);
        assert!(fire.confirmed_by(Missile) && !fire.confirmed_by(Throw));
        assert!(aim(AimKind::Throw(0)).confirmed_by(Throw));
        assert!(aim(AimKind::Read(0)).confirmed_by(Read));
        assert!(!aim(AimKind::Read(0)).confirmed_by(Missile));
        let voice = aim(AimKind::Ability(Ability::ThrowVoice));
        for key in [Abilities, RepeatAbility, ThrowVoice] {
            assert!(voice.confirmed_by(key), "{key:?}");
        }
        assert!(!voice.confirmed_by(Look));
        assert_eq!(AimKind::Ability(Ability::ThrowVoice).confirm(), Abilities);
    }

    #[test]
    fn prompts_say_what_is_aimed_and_why_it_would_not_reach() {
        let aim = Aim {
            kind: AimKind::Fire,
            at: Pos::new(1, 1),
        };
        let text = aim.prompt(Arg::text("a flaming arrow"), "f");
        assert_eq!(
            text,
            "Fire a flaming arrow: Tab or direction keys aim, Enter or f fires, Esc cancels."
        );
        assert_eq!(Refusal::OutOfRange.text(), "Out of range.");
        assert_eq!(Refusal::Blocked.text(), "The way is blocked.");
        let throw = Aim {
            kind: AimKind::Throw(0),
            ..aim
        };
        let text = throw.prompt(Arg::text("a dagger"), "t");
        assert!(text.starts_with("Throw a dagger:"), "{text}");
        assert!(text.contains("Enter or t throws"), "{text}");
        let content = crate::test_support::CONTENT.clone();
        assert_eq!(
            throw.action(&content),
            Some(Action::Throw {
                item: 0,
                at: Pos::new(1, 1)
            })
        );
        assert_eq!(aim.action(&content), Some(Action::Fire(Pos::new(1, 1))));
    }

    #[test]
    fn set_on_aims_past_the_allies_at_a_foe() {
        // Two wolves beside the player in the arena, the war band in sight.
        let content = crate::test_support::CONTENT.clone();
        let mut w = World::new(content, "arena", None).expect("arena");
        let walk = "move:E*6 move:NE*3 ally:brimwolf:2 wait";
        for action in ascmearc_simulation::action::parse_actions(walk).expect("actions") {
            w.apply(&action);
        }
        let view = w.perception();
        let allies: Vec<Pos> = (view.actors().iter())
            .filter(|a| a.ally)
            .map(|a| a.pos)
            .collect();
        assert_eq!(allies.len(), 2);
        // Tab never lands on them.
        let cycled = targets(&view);
        assert!(!cycled.is_empty());
        assert!(cycled.iter().all(|(p, _)| !allies.contains(p)));
        // Set on starts on the nearest foe and sets the pack on its cell.
        let aim = Aim::start(
            AimKind::Ability(Ability::SetOn),
            &view,
            &LastTarget::default(),
        );
        assert_ne!(aim.at, view.viewer());
        assert!(!allies.contains(&aim.at));
        assert_eq!(aim.range(&view), None);
        assert_eq!(
            aim.action(view.content()),
            Some(Action::Order(ascmearc_simulation::action::Command::SetOn(
                aim.at
            )))
        );
    }

    #[test]
    fn a_shot_priced_weapon_ability_aims_as_far_as_the_readied_bow() {
        let content = crate::test_support::CONTENT.clone();
        let spec: ascmearc_simulation::character::CharacterSpec =
            "human,ranger".parse().expect("a ranger");
        let mut w = World::start_run(content.clone(), "arena", Some(7), Some(&spec), None, true)
            .expect("a run");
        for action in ascmearc_simulation::action::parse_actions("weapon:marksman:70").expect("ok")
        {
            w.apply(&action);
        }
        let view = w.perception();
        let marksman = content.weapon_skills().id("marksman").expect("Marksman");
        let gap_shot = content.weapon_ability_id("gap_shot").expect("Gap shot");
        let aim = Aim {
            kind: AimKind::Ability(Ability::Weapon(marksman, gap_shot)),
            at: view.viewer(),
        };
        let (_, _, range) = view.ready_to_fire().expect("a bow and arrows ready");
        assert_eq!(aim.range(&view), Some(range));
    }
}
