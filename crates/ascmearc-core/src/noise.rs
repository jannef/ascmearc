//! Noise and hearing.
//!
//! **Noise**: actions make noise. A step makes the walker's `footsteps` (creature data) scaled by
//! the `step_noise` percent of the terrain stepped onto (water splashes, grass is soft; a talent may
//! sound it as another, Cold-blooded's quiet wading) and by its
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
//! the one function that decides how loud an action is: the actor's skills (stealth) make its steps
//! and doors quieter there ([`plain_noise`] is the noise without them). A trap going off makes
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
//! depend on search order). The search stops below the quietest threshold of the listeners in
//! reach and never leaves the square `loudness / STEP_LOSS` cells around the noise, so its cost
//! follows the loudness, not the level size. The overworld is silent: its steps are journeys.
//!
//! **Listeners**: every actor whose creature type has `hearing` (the faintest loudness it hears;
//! the player too; its skills, listen, lower it: [`Actor::hearing`]) hears a noise made by another
//! actor on its level when the loudness at its cell is at least that. It keeps what it heard
//! ([`Heard`]: kind, where, how loud) in [`crate::world::Actor::heard`] until it next acts: a
//! creature as its turn starts (the input the creature AI reads, #77), the player when the next
//! turn starts passing. `World::spread_noise` (`world/creatures/den.rs`) keeps them, and wakes the sleepers a
//! noise is loud enough for (teeming dens).
//!
//! **The player** perceives heard sounds whose source they do not see through
//! [`crate::perception::PerceptionView::sounds`]: the kind, how loud ([`Volume`]), and roughly
//! where ([`rough_place`]); never who made them. [`Recent`] sounds decide which are news worth a
//! message (and so stop a rest).

use crate::action::AttackKind;
use crate::burden::Burden;
use crate::content::Effect as ItemEffect;
use crate::content::{Content, TerrainId};
use crate::geom::{Dir, Pos};
use crate::lang::{MessageId, Msg};
use crate::msg;
use crate::skills::Effect;
use crate::talent::TalentMods;
use crate::world::{Actor, ActorId, LevelState, WorldState, fnv1a};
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
/// How far apart (Chebyshev) two rough places of the same sound can be, on the same turn, and
/// still be the same sound: two rough places up to 2 cells off each.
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
    /// Cackles, where it stands (the witch's Cackle, `world/classes/witch.rs`): a voice, as loud as its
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
    /// Sings a song, where it stands (the bard's songs, `world/classes/song.rs`): a voice.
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

/// A noise an actor heard (see [`crate::world::Actor::heard`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Heard {
    pub kind: SoundKind,
    /// Where the noise was made (exact: creatures may go there to investigate; the player
    /// perceives only a rough place).
    pub at: Pos,
    /// How loud it was at the listener: at least its hearing threshold.
    pub loudness: u16,
}

/// How loud a sound is to the player, by how far it is above their hearing threshold.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Volume {
    /// Less than a cell's worth of loudness above the threshold: placed up to 2 cells off.
    Faint,
    /// Placed up to a cell off.
    Clear,
    /// Three cells' worth above the threshold or more: placed where it was made.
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

    pub(crate) fn of(loudness: u16, threshold: u16) -> Self {
        match loudness.saturating_sub(threshold) {
            m if m >= 3 * STEP_LOSS => Volume::Loud,
            m if m >= STEP_LOSS => Volume::Clear,
            _ => Volume::Faint,
        }
    }

    /// How many cells off its rough place may be.
    fn blur(self) -> i32 {
        match self {
            Volume::Faint => 2,
            Volume::Clear => 1,
            Volume::Loud => 0,
        }
    }
}

/// A sound the player heard during the last turn from a source they do not see.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct PerceivedSound {
    pub kind: SoundKind,
    /// Roughly where it came from ([`rough_place`]): a cell the player does not see.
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
/// ([`plain_noise`]): the one place an action's noise is decided. The actor's skills (stealth,
/// [`Effect::Quiet`]) take their percent off its steps and doors (not its attacks or its voice,
/// thrown or not), rounded down, and the stealth affixes of what it wears off its steps, rounded
/// down; then its talents' percents (attacks too: Hide in plain sight).
/// `None` if it is silent.
pub fn noise(
    content: &Content,
    level: &LevelState,
    actor: &Actor,
    burden: Burden,
    act: Act,
) -> Option<Noise> {
    let plain = plain_noise(content, level, actor, burden, act)?;
    if let Act::Attack(_) = act {
        // The thief's Hide in plain sight: quieter attacks.
        if actor.talents.is_empty() {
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
    let quiet = actor.skill_effect(content, Effect::Quiet).clamp(0, 100) as u16;
    let loudness = u32::from(plain.loudness) * u32::from(100 - quiet) / 100;
    // Then its talents (Light step's quieter steps and silent doors,
    // Lockbreaker's quieter kicks).
    let talents = actor.talent_mods(content);
    let loudness = match act {
        // Hide in plain sight: no footsteps at all while Unburdened.
        Act::Step(_) if talents.stealth.silent_unburdened && burden == Burden::Unburdened => 0,
        // So are a unique's with the Approach power (the Stampers, #2120).
        Act::Step(_) if burden == Burden::Unburdened && actor.approach(content).is_some() => 0,
        Act::Step(_) => {
            let quieter = actor.mods(content).get(ItemEffect::Stealth);
            let loudness = crate::magic::mods::less(u64::from(loudness), quieter);
            let loudness = TalentMods::scaled(loudness, talents.stealth.footsteps_percent);
            // Bare feet under a unique's Barefoot power (Hushfoot's: silent, #2133).
            let bare = actor.barefoot(content).map_or(100, |b| u64::from(b.noise));
            (loudness * bare / 100) as u32
        }
        Act::OpenDoor(_) | Act::CloseDoor(_) if talents.stealth.silent_doors => 0,
        Act::Kick(_) => {
            TalentMods::scaled(u64::from(loudness), talents.delving.kick_noise_percent) as u32
        }
        _ => loudness,
    } as u16;
    (loudness > 0).then_some(Noise { loudness, ..plain })
}

/// How loud `act` by `actor` would be without its skills: what [`noise`] makes of it before
/// stealth, a special room's effect included. Training reads it (a creature that could hear the
/// step).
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
                if actor.talents.is_empty() {
                    return t;
                }
                (actor.talent_mods(content).movement.sounds_as.iter())
                    .find(|(from, _)| *from == t)
                    .map_or(t, |&(_, like)| like)
            };
            let percent = (level.terrain.get(to)).map_or(100, |t| {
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
    while let Some((l, p)) = queue.pop() {
        if l < field.at(p) {
            continue;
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

/// Whether anyone but its maker on the current level would hear `noise`.
pub(crate) fn heard_by_anyone(state: &WorldState, content: &Content, noise: Noise) -> bool {
    !hearers(state, content, noise).is_empty()
}

/// The actors on the current level, but its maker, that `noise` reaches at least at their
/// hearing threshold ([`Actor::hearing`]), with how loud it is where each stands. None on the
/// overworld, which is silent.
pub(crate) fn hearers(state: &WorldState, content: &Content, noise: Noise) -> Vec<(ActorId, u16)> {
    let level = state.current();
    if level.kind == crate::content::LevelKind::Overworld {
        return Vec::new();
    }
    let reach = i32::from(noise.loudness / STEP_LOSS);
    // The player listening at a door hears fainter sounds that come through it.
    let listening = state.listening;
    let listeners: Vec<(ActorId, Pos, u16)> = (state.actors.on_level(&level.id))
        .filter(|a| Some(a.id) != noise.maker)
        .filter(|a| a.pos.chebyshev(noise.at) <= reach)
        .filter_map(|a| {
            let threshold = a.hearing(content)?;
            let keener = listening
                .filter(|_| a.id == state.player)
                .map_or(0, |l| l.keener);
            let threshold = threshold.saturating_sub(keener).max(1);
            (threshold <= noise.loudness).then_some((a.id, a.pos, threshold))
        })
        .collect();
    let Some(floor) = listeners.iter().map(|&(_, _, t)| t).min() else {
        return Vec::new();
    };
    let field = propagate(level, content, noise.at, noise.loudness, floor);
    (listeners.into_iter())
        .filter_map(|(id, pos, threshold)| {
            let direct = field.at(pos);
            let plain = state.actors.get(&id).and_then(|a| a.hearing(content))?;
            if direct >= plain {
                return Some((id, direct));
            }
            // Only the sound that comes by the door is helped.
            let door = listening.filter(|_| id == state.player)?;
            let step = if door.at.x != pos.x && door.at.y != pos.y {
                DIAGONAL_LOSS
            } else {
                STEP_LOSS
            };
            let through = field.at(door.at).saturating_sub(step);
            (through >= threshold && field.at(door.at) > 0).then_some((id, through))
        })
        .collect()
}

/// A player listening at a closed door for a turn (`world/skills/listen.rs`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Listening {
    /// The door's cell.
    pub at: Pos,
    /// How much lower the hearing threshold is for a sound that comes through it.
    pub keener: u16,
}

/// Which sounds a listener places where they were made, not roughly ([`perceive`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Exact {
    /// None: every sound at its rough place.
    No,
    /// Footsteps (a birth sign's Watchful).
    Footsteps,
    /// Every sound (the ranger's Tracker).
    All,
}

impl Exact {
    fn places(self, kind: SoundKind) -> bool {
        match self {
            Exact::No => false,
            Exact::Footsteps => kind == SoundKind::Footsteps,
            // A heartbeat is felt, not heard: rough however sharp the ears.
            Exact::All => kind != SoundKind::Heartbeat,
        }
    }
}

/// The sounds in `heard` (the player's during one turn, with hearing `threshold`) the player
/// perceives: those whose source cell is not visible, each placed at its [`rough_place`], or at
/// their own cell for the kinds an `exact` listener places so (Watchful, Tracker). A sound
/// followed by one of the same kind within [`ONE_SOURCE`] cells is the same walker's earlier step
/// and is left out.
pub(crate) fn perceive(
    level: &LevelState,
    content: &Content,
    (heard, threshold, exact): (&[Heard], u16, Exact),
    turn: u64,
    hidden: impl Fn(Pos) -> bool,
) -> Vec<PerceivedSound> {
    let followed = |i: usize| {
        let h = &heard[i];
        heard[i + 1..]
            .iter()
            .any(|l| l.kind == h.kind && l.at.chebyshev(h.at) <= ONE_SOURCE)
    };
    heard
        .iter()
        .enumerate()
        .filter(|&(i, h)| hidden(h.at) && !followed(i))
        .map(|(_, h)| {
            let volume = Volume::of(h.loudness, threshold);
            let pos = if exact.places(h.kind) {
                h.at
            } else {
                rough_place(level, content, h.at, volume, turn, &hidden)
            };
            PerceivedSound {
                kind: h.kind,
                pos,
                volume,
            }
        })
        .collect()
}

/// Where the player places a sound made at `at`: a cell up to [`Volume`]'s blur steps from it (0
/// for loud sounds) through cells that pass sound unmuffled, which the player does not see (they
/// would see that nothing is there). Which one is picked by a hash of the source and the turn:
/// deterministic, the same for the same turn, and not the source more often than any other.
pub fn rough_place(
    level: &LevelState,
    content: &Content,
    at: Pos,
    volume: Volume,
    turn: u64,
    hidden: impl Fn(Pos) -> bool,
) -> Pos {
    // Breadth-first, `blur` steps out; the cells in the order found.
    let mut found = vec![at];
    let mut frontier = vec![at];
    for _ in 0..volume.blur() {
        let mut next = Vec::new();
        for &p in &frontier {
            for dir in Dir::ALL {
                let q = p.step(dir);
                let (dx, dy) = dir.delta();
                let diagonal_ok = dx == 0 || dy == 0 || corner_open(level, content, p, dx, dy);
                if diagonal_ok && muffle(level, content, q) == Some(0) && !found.contains(&q) {
                    found.push(q);
                    next.push(q);
                }
            }
        }
        frontier = next;
    }
    let candidates: Vec<Pos> = found.into_iter().filter(|&p| hidden(p)).collect();
    if candidates.is_empty() {
        return at;
    }
    let mut key = [0u8; 16];
    key[..4].copy_from_slice(&at.x.to_le_bytes());
    key[4..8].copy_from_slice(&at.y.to_le_bytes());
    key[8..].copy_from_slice(&turn.to_le_bytes());
    candidates[(fnv1a(&key) % candidates.len() as u64) as usize]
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
