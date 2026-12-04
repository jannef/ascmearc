//! The stealth talents (#1495): what a talent does to the holder's stealth and surprise: noise,
//! sneak attacks, the feint, and the rogue's skill abilities.
//! [`StealthEffect`] is the data (a talent's `[[effect]]` of one of [`StealthEffect::KINDS`]),
//! [`StealthMods`] the sum every rule reads (`TalentMods::stealth`). A new effect of the area is a
//! variant here, its field and its arm in [`StealthMods::add`] here, its wiki text in
//! `xtask/src/wiki/talents/stealth.rs`, and its one read.

use crate::content::{Content, Fading, StatusId};
use serde::Deserialize;

/// What a talent of the area does, one typed effect, read by one rule each.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum StealthEffect {
    /// Footsteps this percent louder (negative: quieter): the noise itself, which every listener
    /// hears alike (the profane feet, the of Stealth affix).
    FootstepsPercent { value: i32 },
    /// Points added to its Hide, on its side of every noticing check against it (Shadow-wise,
    /// Skulk; `Actor::hiding`, `world/combat/notice.rs`).
    Hide { value: i32 },
    /// Points added to its Quiet, on its side of the hearing checks of its steps and doors
    /// (Light step, Skulk, Silent tread, Heavy-footed; `Actor::quiet`, `world/turn/hearing.rs`).
    Quiet { value: i32 },
    /// This much added to its sneak multiplier (Ambusher, Improved sneak attack;
    /// `World::sneak_multiplier`, `world/combat/ambush.rs`).
    SneakStep { value: u32 },
    /// Its shots, throws, and attack spells sneak-attack this many cells farther than the
    /// rules' `missile_reach` (Long reach; `World::sneaks`).
    SneakReach { value: i32 },
    /// A sneak attack of its that kills leaves it a degree of `status` (Vanishing act:
    /// Light-footed; read in `World::resolve` where a sneak attack's blow kills, `world/classes/thief.rs`).
    SneakKillStatus { status: String },
    /// The perception snapshot tells which creatures in view have not noticed it, and they are
    /// drawn with the unaware mark (Stalker's eye; `SeenActor::unaware`).
    SeesUnaware,
    /// Its steps make no sound while it is Unburdened (Silent tread).
    SilentUnburdened,
    /// Its attacks are this percent louder (negative: quieter).
    AttackNoisePercent { value: i32 },
    /// It can pick locks (the Pick lock ability) without Open lock.
    PickLock,
    /// It can steal (the Steal ability) without the Steal skill.
    Steal,
    /// It can throw its voice (the Throw your voice ability; the bard's).
    ThrowVoice,
    /// This much added to its feint rider's roll (Practised feint; `world/skills/feint.rs`).
    Feint { value: i32 },
    /// Its attacks on a creature that has not seen it threaten a critical this many points
    /// lower (Master thief).
    AmbushThreat { value: u8 },
    /// Lurk, a passive: on a wait turn this much more Hide (`world/combat/notice.rs`), and a
    /// hostile stepping up beside it unnoticing takes its free sneak blow, one a turn
    /// (`world/classes/thief.rs`).
    Lurk { hide: i32 },
    /// The racial active Invisibility (the duergar's): it fades from sight as a creature with
    /// `[creature.invisible]` does, the same rule (`content::fading`): the Invisible status, and
    /// the cooldown status (Invisibility spent) for `cooldown` seconds, while which it cannot fade
    /// again (`world/character/fade.rs`).
    Fade { cooldown: u32 },
}

impl StealthEffect {
    /// The `kind`s of the data that are effects of the area, one a variant (`TalentEffect`'s
    /// deserializer hands these to [`StealthEffect`]).
    pub const KINDS: [&'static str; 16] = [
        "ambush_threat",
        "attack_noise_percent",
        "fade",
        "feint",
        "footsteps_percent",
        "hide",
        "lurk",
        "pick_lock",
        "quiet",
        "sees_unaware",
        "silent_unburdened",
        "sneak_kill_status",
        "sneak_reach",
        "sneak_step",
        "steal",
        "throw_voice",
    ];
}

/// What an actor's talents of the area do, summed: one field per effect kind, read by one
/// rule each.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StealthMods {
    /// Percent louder footsteps (negative: quieter).
    pub footsteps_percent: i32,
    /// Points added to its Hide (Shadow-wise, Skulk).
    pub hide: i32,
    /// Points added to its Quiet (Light step, Skulk, Silent tread; negative: Heavy-footed).
    pub quiet: i32,
    /// Added to its sneak multiplier (Ambusher, Improved sneak attack).
    pub sneak_step: u32,
    /// Cells farther its shots, throws, and attack spells sneak-attack (Long reach).
    pub sneak_reach: i32,
    /// The status a sneak attack of its that kills leaves it (Vanishing act).
    pub sneak_kill_status: Option<StatusId>,
    /// It sees which creatures in view have not noticed it (Stalker's eye).
    pub sees_unaware: bool,
    /// Its steps are silent while it is Unburdened (Silent tread).
    pub silent_unburdened: bool,
    /// Percent more loudness of its attacks.
    pub attack_noise_percent: i32,
    /// It has the Pick lock ability without Open lock.
    pub pick_lock: bool,
    /// It has the Steal ability without the Steal skill.
    pub steal: bool,
    /// It has the Throw your voice ability.
    pub throw_voice: bool,
    /// Added to its feint rider's roll (Practised feint).
    pub feint: i32,
    /// Points lower its attacks on a creature that has not seen it threaten (Master thief).
    pub ambush_threat: u8,
    /// Lurk: the Hide it adds on a wait turn; `Some` with Lurk, which brings the free blow.
    pub lurk: Option<i32>,
    /// The racial active Invisibility, its fading resolved, if it has it.
    pub fade: Option<Fading>,
}

impl StealthMods {
    /// Adds what `effect` does.
    pub(crate) fn add(&mut self, content: &Content, effect: StealthEffect) {
        match effect {
            StealthEffect::FootstepsPercent { value } => self.footsteps_percent += value,
            StealthEffect::Hide { value } => self.hide += value,
            StealthEffect::Quiet { value } => self.quiet += value,
            StealthEffect::SneakStep { value } => self.sneak_step += value,
            StealthEffect::SneakReach { value } => self.sneak_reach += value,
            StealthEffect::SeesUnaware => self.sees_unaware = true,
            StealthEffect::SneakKillStatus { status } => {
                self.sneak_kill_status = content.status_id(&status).or(self.sneak_kill_status);
            }
            StealthEffect::SilentUnburdened => self.silent_unburdened = true,
            StealthEffect::AttackNoisePercent { value } => self.attack_noise_percent += value,
            StealthEffect::PickLock => self.pick_lock = true,
            StealthEffect::Steal => self.steal = true,
            StealthEffect::ThrowVoice => self.throw_voice = true,
            StealthEffect::Feint { value } => self.feint += value,
            StealthEffect::AmbushThreat { value } => self.ambush_threat += value,
            StealthEffect::Lurk { hide } => self.lurk = Some(self.lurk.unwrap_or(0) + hide),
            StealthEffect::Fade { cooldown } => {
                self.fade = crate::content::fading(content, cooldown).ok().or(self.fade);
            }
        }
    }
}
