//! Noise and hearing.
//!
//! **Noise**: actions make noise. A step makes the walker's `footsteps` (creature data) scaled by
//! the `step_noise` percent of the terrain stepped onto (water splashes, grass is soft; a talent may
//! sound it as another, Cold-blooded's quiet wading; a flyer's is the same over any) and by its
//! burden (×1.25 Burdened, ×1.5 Strained; a heavy load is noisy), less what a
//! stealth affix takes off; opening or
//! closing a door makes the door's `toggle_noise` (terrain data); an attack
//! makes fighting, a bowstring, fighting more quietly (a throw), or chanting where the attacker
//! stands ([`MELEE_NOISE`], [`SHOT_NOISE`], [`THROW_NOISE`], [`SPELL_NOISE`]); a kick at a door
//! is a loud banging on the door ([`KICK_NOISE`]); a turn of digging makes
//! digging where the digger stands ([`DIG_NOISE`]); a creature muttering to itself is a voice
//! ([`VOICE_NOISE`]), and so is the player's voice thrown to a cell they see (#235): there, not
//! where they stand. A special room scales every noise made inside it by its effect's `noise`
//! percent (an echoing hall doubles it, a hushed chamber takes it down to two fifths). [`noise`] is
//! the one function that decides how loud an action is (the mover's Stealth is no part of it: its
//! Quiet is a term of the hearing check). A trap going off makes
//! its own noise on its cell, as its data says (an alarm's bell, a fireball's explosion, a
//! lightning bolt's thunderclap), heard by everyone in earshot (no actor made it).
//! Loudness is an integer, at most [`MAX_LOUDNESS`]; a creature or door without the field is
//! silent.
//!
//! **Propagation** ([`propagate`]): a noise spreads from its cell to the 8 neighbors through every
//! cell that passes sound, losing [`STEP_LOSS`] per orthogonal step and [`DIAGONAL_LOSS`] per
//! diagonal one, plus the `muffle` of each cell it enters (a closed door takes 30). Solid terrain
//! (neither walkable nor transparent: walls, rock, trees) blocks sound unless it has a `muffle`,
//! and so does terrain with `blocks_sound` (one that light and sight pass; none built in, there
//! for mods; #2480), and a diagonal step needs one of the two cells beside it to let sound through unmuffled, so
//! sound goes around corners but never through walls or past a closed door's corner. The
//! loudness at a cell is that of its loudest path (integer Dijkstra, so the result does not
//! depend on search order). The search never leaves the square `loudness / STEP_LOSS` cells
//! around the noise, so its cost follows the loudness, not the level size. A sound arrives where
//! loudness is left (above 0). The overworld is silent: its steps are journeys.
//!
//! **Listeners**: every actor whose creature type has `ears` (the player too; none: deaf) that a
//! noise made by another actor on its level arrives at ([`hearers`]) makes the hearing check
//! for it, unless it sees who made it (`world/turn/hearing.rs`): heard, it keeps what it heard
//! ([`Heard`]: kind, the cell it places it on, the stage) in [`crate::world::Actor::heard`] until
//! it next acts: a creature as its turn starts (the input the creature AI reads, #77), the player
//! when the next turn starts passing.
//!
//! **The player** perceives heard sounds whose source they do not see through
//! [`crate::perception::PerceptionView::sounds`]: the kind, the stage ([`Volume`]), and the cell
//! their check placed it on; never who made them. [`Recent`] sounds decide which are news worth
//! a message (and so stop a rest).

use crate::action::AttackKind;
use crate::burden::Burden;
use crate::content::Effect as ItemEffect;
use crate::content::{Content, TerrainId, Trait};
use crate::geom::{Dir, Pos};
use crate::lang::{MessageId, Msg};
use crate::msg;
use crate::talent::TalentMods;
use crate::world::{Actor, ActorId, LevelState, WorldState};
use serde::{Deserialize, Serialize};
use std::collections::BinaryHeap;

/// Loudness a sound loses per orthogonal step.
pub const STEP_LOSS: u16 = 10;
/// Loudness a sound loses per diagonal step (√2 · [`STEP_LOSS`], rounded).
pub const DIAGONAL_LOSS: u16 = 14;
/// The loudest noise anything makes; content is validated against it and terrain modifiers are
/// capped at it.
pub const MAX_LOUDNESS: u16 = 300;
/// The farthest a noise carries, in cells (Chebyshev): a noise loses at least [`STEP_LOSS`] a
/// cell.
pub const MAX_REACH: i32 = (MAX_LOUDNESS / STEP_LOSS) as i32;

/// Turns a perceived sound stays in the player's mind ([`Recent`]).
pub const RECALL_TURNS: u64 = 10;
/// How far apart (Chebyshev) two places of the same sound can be, on the same turn, and still be
/// the same sound: two guessed cells up to 2 cells off each.
const SAME_PLACE: i64 = 4;
/// How far a sound's source may have moved per turn and still be the same sound: a quick
/// creature takes up to two steps a turn (speed 2000).
const MOVED_PER_TURN: i64 = 2;
/// Sounds of one kind made this close together (Chebyshev) during one turn are one sound: a
/// quick walker's steps.
const ONE_SOURCE: i32 = 2;

/// What a noise sounds like.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SoundKind {
    Footsteps,
    DoorOpened,
    DoorClosed,
    /// A melee attack.
    Fighting,
    /// A shot.
    Bowstring,
    /// A spell cast.
    Chanting,
    /// A door kicked.
    Banging,
    /// Digging into a wall.
    Digging,
    /// Someone muttering to themselves.
    Voice,
    /// A howl: a Barghest's Hound's bay.
    Howl,
    /// A roar: a dragon's breath.
    Roar,
    /// A creature's cries (`world/creatures/aura.rs`): a buzzing (the chasme's drone).
    Buzzing,
    /// Giggling (the pixie, the nymph).
    Giggle,
    /// A hiss (the basilisk, the crocodile).
    Hiss,
    /// A rattle of bones (the charnel heap, the bone dragon).
    Rattle,
    /// A scream (the screaming skull, the vrock's screech).
    Scream,
    /// A wail (the banshee: her aura too).
    Wail,
    /// A crash of glass: a flask shattering where it was thrown.
    Shatter,
    /// A heartbeat: Sense the quick's, a living creature near. No noise anyone
    /// makes: only the player hears one, and never its exact place.
    Heartbeat,
    /// A bell: an alarm trap.
    Bell,
    /// An explosion: a fireball trap.
    Explosion,
    /// A thunderclap: a lightning trap.
    Thunder,
    /// A clang: a blow ringing a unique helm (the Kettle Hat's Ring power, #2127).
    Clang,
}

impl SoundKind {
    /// Every kind, in the order declared.
    pub const ALL: [SoundKind; 23] = [
        SoundKind::Footsteps,
        SoundKind::DoorOpened,
        SoundKind::DoorClosed,
        SoundKind::Fighting,
        SoundKind::Bowstring,
        SoundKind::Chanting,
        SoundKind::Banging,
        SoundKind::Digging,
        SoundKind::Voice,
        SoundKind::Howl,
        SoundKind::Roar,
        SoundKind::Buzzing,
        SoundKind::Giggle,
        SoundKind::Hiss,
        SoundKind::Rattle,
        SoundKind::Scream,
        SoundKind::Wail,
        SoundKind::Shatter,
        SoundKind::Heartbeat,
        SoundKind::Bell,
        SoundKind::Explosion,
        SoundKind::Thunder,
        SoundKind::Clang,
    ];

    /// Every kind's [`SoundKind::name`], in [`SoundKind::ALL`]'s order (the event map's `heard`
    /// selector `kind`).
    pub const NAMES: [&'static str; 23] = {
        let mut names = [""; 23];
        let mut i = 0;
        while i < names.len() {
            names[i] = SoundKind::ALL[i].name();
            i += 1;
        }
        names
    };

    /// The kind's id in dumps.
    pub const fn name(self) -> &'static str {
        match self {
            SoundKind::Footsteps => "footsteps",
            SoundKind::DoorOpened => "door_opened",
            SoundKind::DoorClosed => "door_closed",
            SoundKind::Fighting => "fighting",
            SoundKind::Bowstring => "bowstring",
            SoundKind::Chanting => "chanting",
            SoundKind::Banging => "banging",
            SoundKind::Digging => "digging",
            SoundKind::Voice => "voice",
            SoundKind::Howl => "howl",
            SoundKind::Roar => "roar",
            SoundKind::Buzzing => "buzzing",
            SoundKind::Giggle => "giggle",
            SoundKind::Hiss => "hiss",
            SoundKind::Rattle => "rattle",
            SoundKind::Scream => "scream",
            SoundKind::Wail => "wail",
            SoundKind::Shatter => "shatter",
            SoundKind::Heartbeat => "heartbeat",
            SoundKind::Bell => "bell",
            SoundKind::Explosion => "explosion",
            SoundKind::Thunder => "thunder",
            SoundKind::Clang => "clang",
        }
    }

    /// Whether the kind is calm: the plain coming and going of creatures (footsteps, a door
    /// opening or closing, a heartbeat, a voice muttering), with no fight or alarm in it. The
    /// player is told of it as a note, which does not stop a long action (`World::hear`,
    /// `World::say_mutters`; #1779, #1789: a town full of walkers and chatter would stop every
    /// rest and craft). It depends on the kind alone, never on who made the sound, so it tells
    /// nothing the player could not know.
    pub const fn calm(self) -> bool {
        matches!(
            self,
            SoundKind::Footsteps
                | SoundKind::DoorOpened
                | SoundKind::DoorClosed
                | SoundKind::Heartbeat
                | SoundKind::Voice
        )
    }

    /// What the player hears, as in "You hear …" (`noise.heard_*`): "footsteps", "a door open".
    pub const fn heard_as(self) -> MessageId {
        match self {
            SoundKind::Footsteps => msg::noise::HEARD_FOOTSTEPS,
            SoundKind::DoorOpened => msg::noise::HEARD_DOOR_OPENED,
            SoundKind::DoorClosed => msg::noise::HEARD_DOOR_CLOSED,
            SoundKind::Fighting => msg::noise::HEARD_FIGHTING,
            SoundKind::Bowstring => msg::noise::HEARD_BOWSTRING,
            SoundKind::Chanting => msg::noise::HEARD_CHANTING,
            SoundKind::Banging => msg::noise::HEARD_BANGING,
            SoundKind::Digging => msg::noise::HEARD_DIGGING,
            SoundKind::Voice => msg::noise::HEARD_VOICE,
            SoundKind::Howl => msg::noise::HEARD_HOWL,
            SoundKind::Roar => msg::noise::HEARD_ROAR,
            SoundKind::Buzzing => msg::noise::HEARD_BUZZING,
            SoundKind::Giggle => msg::noise::HEARD_GIGGLE,
            SoundKind::Hiss => msg::noise::HEARD_HISS,
            SoundKind::Rattle => msg::noise::HEARD_RATTLE,
            SoundKind::Scream => msg::noise::HEARD_SCREAM,
            SoundKind::Wail => msg::noise::HEARD_WAIL,
            SoundKind::Shatter => msg::noise::HEARD_SHATTER,
            SoundKind::Heartbeat => msg::noise::HEARD_HEARTBEAT,
            SoundKind::Bell => msg::noise::HEARD_BELL,
            SoundKind::Explosion => msg::noise::HEARD_EXPLOSION,
            SoundKind::Thunder => msg::noise::HEARD_THUNDER,
            SoundKind::Clang => msg::noise::HEARD_CLANG,
        }
    }
}

/// How loud an attack is where the attacker stands, hit or miss: a scuffle, a
/// bowstring, a throw (heard as fighting, quieter), a chant.
pub const MELEE_NOISE: u16 = 60;
pub const SHOT_NOISE: u16 = 40;
pub const THROW_NOISE: u16 = 30;
/// How loud a flask shattering is where it breaks, unless its `noise` says otherwise: as loud as
/// the throw.
pub const SHATTER_NOISE: u16 = 30;
pub const SPELL_NOISE: u16 = 50;
/// How loud a kick at a door is on the door, whether it breaks or holds: loud.
pub const KICK_NOISE: u16 = 100;
/// How loud a turn of digging is where the digger stands: iron on stone.
pub const DIG_NOISE: u16 = 80;
/// How loud a creature muttering to itself is where it stands: heard a few
/// cells away, by those who listen. A voice thrown to a cell is as loud there.
pub const VOICE_NOISE: u16 = 50;
/// How loud a howl is where the howler stands (Hound's bay): it carries
/// well beyond a fight's noise.
pub const HOWL_NOISE: u16 = 150;
/// How loud a dragon's breath is where the dragon stands: a roar, heard as far as a howl.
pub const ROAR_NOISE: u16 = 150;
/// How loud a song is where the singer stands (the bard's songs):
/// farther than a voice, well short of a howl.
pub const SONG_NOISE: u16 = 80;

/// Something an actor does that makes noise.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    /// Steps onto this cell.
    Step(Pos),
    /// Opens the closed door on this cell (before it opens).
    OpenDoor(Pos),
    /// Closes the open door on this cell (before it closes).
    CloseDoor(Pos),
    /// Attacks someone, from where it stands.
    Attack(AttackKind),
    /// Kicks the closed door on this cell.
    Kick(Pos),
    /// Digs into a wall, from where it stands.
    Dig,
    /// Mutters to itself, where it stands; or speaks a threat aloud (the player's Intimidate).
    Mutter,
    /// Cackles, where it stands (Cackle, `world/classes/witch.rs`): a voice, as loud as its
    /// talent's `noise`.
    Cackle,
    /// Throws its voice to this cell: a voice sounds there.
    ThrowVoice(Pos),
    /// Howls, where it stands (Hound's bay).
    Howl,
    /// Roars, where it stands: a dragon's breath (`world/creatures/breath.rs`).
    Roar,
    /// Cries, where it stands: its type's idle `cry` of this kind (`world/creatures/aura.rs`), as loud as
    /// the cry says.
    Cry(SoundKind),
    /// Sings a song, where it stands (Music's songs, `world/skills/song.rs`): a voice.
    Sing,
    /// Calls an order to its allies, where it stands: a voice, as loud as
    /// `[orders] noise` of `data/allies.toml` says.
    Order,
    /// Its helm rings where it stands, this loud (the Kettle Hat's Ring power,
    /// `world/combat/struck.rs`): a clang, which no stealth quietens.
    Clang(u16),
}

/// A noise made by an actor, or by a trap going off.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Noise {
    pub kind: SoundKind,
    /// Where it is made.
    pub at: Pos,
    /// How loud it is there.
    pub loudness: u16,
    /// Who made it (it does not hear itself); `None` for a trap, which everyone in earshot hears.
    pub maker: Option<ActorId>,
}

/// A noise an actor heard (see [`crate::world::Actor::heard`]), as its hearing check left it
/// (`world/turn/hearing.rs`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Heard {
    pub kind: SoundKind,
    /// The cell the listener places it on: where it was made when the listener saw who made it
    /// or heard it loud, else the cell its check picked among those its stage allows (what a
    /// creature goes to look into, where the player's marker is drawn).
    pub at: Pos,
    /// Where the noise was made. Only rules read it: the perception asks whether the player sees
    /// it, never shows it.
    pub source: Pos,
    /// How loud it was at the listener (above 0).
    pub loudness: u16,
    /// The stage it was heard at (loud when the listener saw who made it).
    pub volume: Volume,
    /// The listener saw who made it: heard as it was, with no check.
    pub seen: bool,
}

/// The stage a sound is heard at: how much the listener's hearing check was made by
/// (`[heard]` of `data/surprise.toml`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Volume {
    /// Made by less than `clear`: placed on the source's cell or one of its 8 neighbours.
    Faint,
    /// Placed on the source's cell or one of its 4 orthogonal neighbours.
    Clear,
    /// Made by `loud` or more: placed where it was made.
    Loud,
}

impl Volume {
    /// Every volume, the faintest first.
    pub const ALL: [Volume; 3] = [Volume::Faint, Volume::Clear, Volume::Loud];

    /// Their names, in [`Volume::ALL`]'s order (the event map's `heard` selector `volume`, the
    /// mix file's `[heard.*]`).
    pub const NAMES: [&'static str; 3] = ["faint", "clear", "loud"];

    /// Its name: `faint`, `clear`, `loud`.
    pub const fn name(self) -> &'static str {
        Volume::NAMES[self as usize]
    }

    /// The stage named `name` (`faint`, `clear`, `loud`).
    pub fn from_name(name: &str) -> Option<Self> {
        Volume::ALL.into_iter().find(|v| v.name() == name)
    }
}

/// A sound the player heard during the last turn from a source they do not see.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct PerceivedSound {
    pub kind: SoundKind,
    /// The cell the player's hearing check placed it on ([`Heard::at`]).
    pub pos: Pos,
    pub volume: Volume,
}

/// A sound the player perceived lately (kind and rough place), kept [`RECALL_TURNS`] turns: a
/// sound of the same kind near it is no news (within 4 cells, plus 2 for every turn since: a
/// creature takes up to two steps a turn), so a patrol heard turn after turn gives one message,
/// not one a turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Recent {
    pub kind: SoundKind,
    pub pos: Pos,
    pub turn: u64,
}

/// How loud `act` by `actor` is on `level`, `burden` being the burden it suffers
/// ([`crate::burden::Load::penalty`]), in the special room where it is made, if any
/// ([`plain_noise`]): the one place an action's noise is decided. The stealth affixes of what it
/// wears take their part off its steps, rounded down; then its talents' percents (attacks too:
/// Silent tread). Its Stealth is no part of it: Quiet is a term of the listener's
/// hearing check (`world/turn/hearing.rs`). `None` if it is silent.
pub fn noise(
    content: &Content,
    level: &LevelState,
    actor: &Actor,
    burden: Burden,
    act: Act,
) -> Option<Noise> {
    let plain = plain_noise(content, level, actor, burden, act)?;
    if let Act::Attack(_) = act {
        // The thief's Silent tread: quieter attacks.
        if actor.rare().talents.is_empty() {
            return Some(plain);
        }
        let percent = actor.talent_mods(content).stealth.attack_noise_percent;
        let loudness = TalentMods::scaled(u64::from(plain.loudness), percent) as u16;
        return (loudness > 0).then_some(Noise { loudness, ..plain });
    }
    if matches!(
        act,
        Act::Mutter
            | Act::Cackle
            | Act::ThrowVoice(_)
            | Act::Howl
            | Act::Cry(_)
            | Act::Sing
            | Act::Order
            | Act::Clang(_)
    ) {
        return Some(plain);
    }
    let loudness = u32::from(plain.loudness);
    // Then its talents (the profane feet's footsteps percent, Lockbreaker's quieter kicks).
    let talents = actor.talent_mods(content);
    let loudness = match act {
        // Silent tread: no footsteps at all while Unburdened.
        Act::Step(_) if talents.stealth.silent_unburdened && burden == Burden::Unburdened => 0,
        // So are a unique's with the Approach power (the Stampers, #2120).
        Act::Step(_) if burden == Burden::Unburdened && actor.approach(content).is_some() => 0,
        Act::Step(_) => {
            let quieter = actor.mods().get(ItemEffect::Stealth);
            let loudness = crate::magic::mods::less(u64::from(loudness), quieter);
            let loudness = TalentMods::scaled(loudness, talents.stealth.footsteps_percent);
            // Bare feet under a unique's Barefoot power (Hushfoot's: silent, #2133).
            let bare = actor.barefoot(content).map_or(100, |b| u64::from(b.noise));
            (loudness * bare / 100) as u32
        }
        Act::Kick(_) => {
            TalentMods::scaled(u64::from(loudness), talents.delving.kick_noise_percent) as u32
        }
        _ => loudness,
    } as u16;
    (loudness > 0).then_some(Noise { loudness, ..plain })
}

/// How loud `act` by `actor` is before what it wears and its talents: what [`noise`] makes of
/// it, a special room's effect included.
pub fn plain_noise(
    content: &Content,
    level: &LevelState,
    actor: &Actor,
    burden: Burden,
    act: Act,
) -> Option<Noise> {
    let terrain = |p: Pos| level.terrain.get(p).map(|t| content.terrain(*t));
    let (kind, at, loudness) = match act {
        Act::Step(to) => {
            let footsteps = u32::from(content.creature(actor.creature).footsteps);
            // Its talents may sound the terrain as another (Cold-blooded's quiet wading).
            let sounds_as = |t: TerrainId| {
                if actor.rare().talents.is_empty() {
                    return t;
                }
                (actor.talent_mods(content).movement.sounds_as.iter())
                    .find(|(from, _)| *from == t)
                    .map_or(t, |&(_, like)| like)
            };
            // The weightless sound the same over every terrain.
            let weightless = actor.is(Trait::Weightless);
            let percent = (level.terrain.get(to))
                .filter(|_| !weightless)
                .map_or(100, |t| {
                    u32::from(content.terrain(sounds_as(*t)).step_noise)
                });
            let load = burden.footsteps();
            (
                SoundKind::Footsteps,
                to,
                footsteps * percent * load / 10_000,
            )
        }
        Act::OpenDoor(p) => (
            SoundKind::DoorOpened,
            p,
            terrain(p).map_or(0, |t| u32::from(t.toggle_noise)),
        ),
        Act::CloseDoor(p) => (
            SoundKind::DoorClosed,
            p,
            terrain(p).map_or(0, |t| u32::from(t.toggle_noise)),
        ),
        Act::Attack(kind) => {
            let (sound, loudness) = match kind {
                AttackKind::Melee => (SoundKind::Fighting, MELEE_NOISE),
                AttackKind::Ranged => (SoundKind::Bowstring, SHOT_NOISE),
                AttackKind::Thrown => (SoundKind::Fighting, THROW_NOISE),
                AttackKind::Spell => (SoundKind::Chanting, SPELL_NOISE),
            };
            (sound, actor.pos, u32::from(loudness))
        }
        Act::Mutter => (SoundKind::Voice, actor.pos, u32::from(VOICE_NOISE)),
        Act::Cackle => {
            let cackle = actor.talent_mods(content).magic.cackle;
            let loudness = cackle.map_or(VOICE_NOISE, |c| c.noise);
            (SoundKind::Voice, actor.pos, u32::from(loudness))
        }
        Act::ThrowVoice(at) => (SoundKind::Voice, at, u32::from(VOICE_NOISE)),
        Act::Howl => (SoundKind::Howl, actor.pos, u32::from(HOWL_NOISE)),
        Act::Roar => (SoundKind::Roar, actor.pos, u32::from(ROAR_NOISE)),
        Act::Cry(kind) => {
            let cry = content.creature(actor.creature).cry;
            let loudness = cry.filter(|c| c.kind == kind).map_or(0, |c| c.loudness);
            (kind, actor.pos, u32::from(loudness))
        }
        Act::Sing => (SoundKind::Voice, actor.pos, u32::from(SONG_NOISE)),
        Act::Order => {
            let loudness = content.allies().map_or(VOICE_NOISE, |r| r.order_noise);
            (SoundKind::Voice, actor.pos, u32::from(loudness))
        }
        Act::Kick(p) => (SoundKind::Banging, p, u32::from(KICK_NOISE)),
        Act::Clang(loudness) => (SoundKind::Clang, actor.pos, u32::from(loudness)),
        Act::Dig => (SoundKind::Digging, actor.pos, u32::from(DIG_NOISE)),
    };
    // A special room scales every noise made inside it: an echoing
    // hall makes it louder, so it carries farther; a hushed chamber quieter.
    let loudness = loudness * level.effects_at(content, at).noise() / 100;
    let loudness = loudness.min(u32::from(MAX_LOUDNESS)) as u16;
    (loudness > 0).then_some(Noise {
        kind,
        at,
        loudness,
        maker: Some(actor.id),
    })
}

/// Loudness of one noise around where it was made (see [`propagate`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SoundField {
    /// Top-left cell of the square searched.
    min: Pos,
    side: i32,
    loudness: Vec<u16>,
}

impl SoundField {
    /// Loudness at `p`; 0 where the sound does not reach (or is below the search's floor).
    pub fn at(&self, p: Pos) -> u16 {
        self.index(p).map_or(0, |i| self.loudness[i])
    }

    fn index(&self, p: Pos) -> Option<usize> {
        let (x, y) = (p.x - self.min.x, p.y - self.min.y);
        ((0..self.side).contains(&x) && (0..self.side).contains(&y))
            .then(|| (y * self.side + x) as usize)
    }
}

/// How much loudness a sound loses entering `p`: `None` if it cannot (solid terrain, outside the
/// level).
fn muffle(level: &LevelState, content: &Content, p: Pos) -> Option<u16> {
    level
        .terrain
        .get(p)
        .and_then(|t| content.terrain(*t).muffle)
}

/// Whether sound may step diagonally from `p` by `(dx, dy)`: one of the two cells beside the step
/// lets sound through unmuffled.
fn corner_open(level: &LevelState, content: &Content, p: Pos, dx: i32, dy: i32) -> bool {
    let free = |q: Pos| muffle(level, content, q) == Some(0);
    free(Pos::new(p.x + dx, p.y)) || free(Pos::new(p.x, p.y + dy))
}

/// Spreads a noise of `loudness` made at `at` over `level` (see the module docs). Cells it reaches
/// with less than `floor` (at least 1) are not searched.
pub fn propagate(
    level: &LevelState,
    content: &Content,
    at: Pos,
    loudness: u16,
    floor: u16,
) -> SoundField {
    spread(level, content, at, loudness, floor, None)
}

/// [`propagate`] (floor 1) for a reader that wants the loudness at `targets` only: the search
/// stops once each is final, so the field is exact there and may fall short elsewhere.
pub(crate) fn propagate_to(
    level: &LevelState,
    content: &Content,
    at: Pos,
    loudness: u16,
    targets: &[Pos],
) -> SoundField {
    spread(level, content, at, loudness, 1, Some(targets))
}

/// [`propagate`], stopping early with `until` once each of its cells is final: the loudest
/// sound left to spread is no louder than any of them, and a step only loses loudness.
fn spread(
    level: &LevelState,
    content: &Content,
    at: Pos,
    loudness: u16,
    floor: u16,
    until: Option<&[Pos]>,
) -> SoundField {
    let reach = i32::from(loudness / STEP_LOSS);
    let side = 2 * reach + 1;
    let mut field = SoundField {
        min: Pos::new(at.x - reach, at.y - reach),
        side,
        loudness: vec![0; (side * side) as usize],
    };
    let floor = floor.max(1);
    let Some(start) = field.index(at) else {
        return field;
    };
    if loudness < floor {
        return field;
    }
    field.loudness[start] = loudness;
    // Loudest first: Dijkstra over the loudness lost.
    let mut queue = BinaryHeap::from([(loudness, at)]);
    // The loudness `until` was last checked at: what is popped only grows quieter.
    let mut checked = u16::MAX;
    while let Some((l, p)) = queue.pop() {
        if l < field.at(p) {
            continue;
        }
        if let Some(targets) = until
            && l < checked
        {
            checked = l;
            if targets.iter().all(|&t| field.at(t) >= l) {
                break;
            }
        }
        for dir in Dir::ALL {
            let q = p.step(dir);
            let (Some(i), Some(m)) = (field.index(q), muffle(level, content, q)) else {
                continue;
            };
            let (dx, dy) = dir.delta();
            let step = if dx != 0 && dy != 0 {
                if !corner_open(level, content, p, dx, dy) {
                    continue;
                }
                DIAGONAL_LOSS
            } else {
                STEP_LOSS
            };
            let left = l.saturating_sub(step.saturating_add(m));
            if left >= floor && left > field.loudness[i] {
                field.loudness[i] = left;
                queue.push((left, q));
            }
        }
    }
    field
}

/// An actor a noise arrives at ([`hearers`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Reached {
    pub id: ActorId,
    /// How loud it is where the actor stands (above 0).
    pub loudness: u16,
    /// The player is listening at a door ([`Listening`]) and the sound comes by it: their check
    /// gets the door's `keener`.
    pub by_door: bool,
}

/// The actors on the current level, but its maker, that `noise` arrives at (loudness left above
/// 0 where each stands) and that are not deaf ([`Actor::listen`]): who makes the hearing check.
/// None on the overworld, which is silent.
pub(crate) fn hearers(state: &WorldState, content: &Content, noise: Noise) -> Vec<Reached> {
    let level = state.current();
    if level.record.kind == crate::content::LevelKind::Overworld {
        return Vec::new();
    }
    let reach = i32::from(noise.loudness / STEP_LOSS);
    // A listener outside focus is frozen: it does not hear, then or later (§5.4).
    let near = state.in_focus_near(&level.record.id, noise.at, reach);
    let listeners: Vec<(ActorId, Pos)> = (state.actors.of_near(&near))
        .filter(|a| Some(a.id) != noise.maker)
        .filter(|a| a.pos.chebyshev(noise.at) <= reach)
        .filter(|a| content.creature(a.creature).ears.is_some())
        .map(|a| (a.id, a.pos))
        .collect();
    if listeners.is_empty() {
        return Vec::new();
    }
    // The player listening at a door: the sound whose loudest path comes by it.
    let listening = state.listening;
    let targets: Vec<Pos> = (listeners.iter().map(|&(_, pos)| pos))
        .chain(listening.map(|door| door.at))
        .collect();
    let field = propagate_to(level, content, noise.at, noise.loudness, &targets);
    (listeners.into_iter())
        .filter_map(|(id, pos)| {
            let loudness = field.at(pos);
            let by_door = listening
                .filter(|_| id == state.player)
                .is_some_and(|door| {
                    let step = if door.at.x != pos.x && door.at.y != pos.y {
                        DIAGONAL_LOSS
                    } else {
                        STEP_LOSS
                    };
                    field.at(door.at) > 0 && field.at(door.at).saturating_sub(step) >= loudness
                });
            (loudness > 0).then_some(Reached {
                id,
                loudness,
                by_door,
            })
        })
        .collect()
}

/// The middle of 2d12: the roll a steady sound is heard by ([`steady`]).
const EVEN_ROLL: i32 = 13;

/// The stage `listener` hears a steady sound at (a performance, `perception/played.rs`): one
/// `at_source` loud where it is made and `at_listener` where the listener stands, by the hearing
/// check's terms with the middle roll of 2d12 for the dice, no maker and nobody busy (no draw:
/// the perception reads it). `None`: not heard (deaf, out of reach, or the even roll misses);
/// loud without the rules.
pub(crate) fn steady(
    content: &Content,
    listener: &Actor,
    at_source: u16,
    at_listener: u16,
) -> Option<Volume> {
    let listen = listener.listen(content)?;
    if at_listener == 0 {
        return None;
    }
    let surprise = content.surprise();
    let (Some(rules), Some(heard)) = (
        surprise.and_then(|s| s.notice),
        surprise.and_then(|s| s.heard),
    ) else {
        return Some(Volume::Loud);
    };
    let cells = i32::from(at_source.saturating_sub(at_listener) / STEP_LOSS);
    let needed = rules.base + rules.distance(cells, false) + heard.loudness(i32::from(at_source));
    let will = (listener.effective_stats()).modifier(crate::stats::Stat::Willpower);
    let margin = crate::check::margin(EVEN_ROLL, will + listen, needed);
    (margin >= 0).then(|| heard.stage(margin))
}

/// A player listening at a closed door for a turn (`world/skills/listen.rs`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Listening {
    /// The door's cell.
    pub at: Pos,
    /// What the player's hearing check gets for a sound that comes by it.
    pub keener: i32,
}

/// The sounds in `heard` (the player's during one turn) the player perceives: those whose
/// source cell is `hidden` from them, each on the cell their hearing check placed it and at its
/// stage. A sound followed by one of the same kind made within [`ONE_SOURCE`] cells is the same
/// walker's earlier step and is left out.
pub(crate) fn perceive(heard: &[Heard], hidden: impl Fn(Pos) -> bool) -> Vec<PerceivedSound> {
    let followed = |i: usize| {
        let h = &heard[i];
        heard[i + 1..]
            .iter()
            .any(|l| l.kind == h.kind && l.source.chebyshev(h.source) <= ONE_SOURCE)
    };
    heard
        .iter()
        .enumerate()
        .filter(|&(i, h)| hidden(h.source) && !followed(i))
        .map(|(_, h)| PerceivedSound {
            kind: h.kind,
            pos: h.at,
            volume: h.volume,
        })
        .collect()
}

/// The cells a sound made at `at` and heard at stage `volume` may be placed on (the hearing
/// check's pick, `world/turn/hearing.rs`): the source's cell, and for a clear sound its 4
/// orthogonal neighbours, for a faint one its 8 neighbours, of those that pass sound unmuffled
/// (never a wall; a diagonal one only round an open corner), in the order of [`Dir::ALL`].
pub fn guess_cells(level: &LevelState, content: &Content, at: Pos, volume: Volume) -> Vec<Pos> {
    let mut cells = vec![at];
    if volume == Volume::Loud {
        return cells;
    }
    for dir in Dir::ALL {
        let q = at.step(dir);
        let (dx, dy) = dir.delta();
        let diagonal = dx != 0 && dy != 0;
        if diagonal && (volume == Volume::Clear || !corner_open(level, content, at, dx, dy)) {
            continue;
        }
        if muffle(level, content, q) == Some(0) {
            cells.push(q);
        }
    }
    cells
}

/// The sounds of `sounds` (perceived on `turn`) that are news: no sound of the same kind was
/// perceived near its place lately ([`Recent`]). Updates `recent`: forgets sounds older than
/// [`RECALL_TURNS`] and remembers these.
pub(crate) fn news(
    recent: &mut Vec<Recent>,
    sounds: &[PerceivedSound],
    turn: u64,
) -> Vec<PerceivedSound> {
    recent.retain(|r| turn.saturating_sub(r.turn) <= RECALL_TURNS);
    let known = |s: &PerceivedSound| {
        recent.iter().any(|r| {
            let since = turn.saturating_sub(r.turn) as i64;
            let reach = SAME_PLACE + MOVED_PER_TURN * since;
            r.kind == s.kind && i64::from(r.pos.chebyshev(s.pos)) <= reach
        })
    };
    let news: Vec<PerceivedSound> = sounds.iter().filter(|s| !known(s)).copied().collect();
    for s in sounds {
        let entry = Recent {
            kind: s.kind,
            pos: s.pos,
            turn,
        };
        if !recent.contains(&entry) {
            recent.push(entry);
        }
    }
    news
}

impl PerceivedSound {
    /// "You hear footsteps", or for a faint sound "You faintly hear footsteps"
    /// (`noise.you_hear`, `noise.you_faintly_hear`): a clause a line says it in.
    pub fn you_hear(&self) -> Msg {
        let hear = match self.volume {
            Volume::Faint => msg::noise::YOU_FAINTLY_HEAR,
            Volume::Clear | Volume::Loud => msg::noise::YOU_HEAR,
        };
        Msg::new(hear).role("sound", self.kind.heard_as())
    }

    /// The message for this sound heard from `viewer`: "You hear footsteps to the north-east."
    /// (`noise.heard_from`; `noise.heard` with no direction).
    pub fn message(&self, viewer: Pos) -> Msg {
        match Dir::toward(viewer, self.pos) {
            Some(dir) => (Msg::new(msg::noise::HEARD_FROM).role("hear", self.you_hear()))
                .role("dir", dir.compass_word()),
            None => Msg::new(msg::noise::HEARD).role("hear", self.you_hear()),
        }
    }
}

#[cfg(test)]
mod tests;
