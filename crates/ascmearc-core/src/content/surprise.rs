//! Surprise (`assets/data/surprise.toml`): the numbers of
//! being caught unawares.
//!
//! The rule itself lives in `world/combat/surprise.rs`: who is unaware of whom, the initiative check,
//! and the status a failed check brings; the sneak attack's multiplier (`[sneak]`) in
//! `world/combat/ambush.rs`. The file is optional: without it nobody is surprised and nothing is a
//! sneak attack (fixtures).

use super::{Content, ContentError, CreatureId, StatusId};
use serde::Deserialize;

/// The rules of surprise that live in data.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SurpriseRules {
    /// The status an actor caught unawares suffers when it fails its initiative check (and a
    /// sleeper or a disguised mimic with no check): `per_action`, one degree (Surprised).
    pub status: StatusId,
    /// The initiative check's difficulty before the attacker's craft.
    pub difficulty: i32,
    /// How far a shot, a throw, or an attack spell is still a sneak attack, in cells
    /// (`[sneak]`, `World::sneaks`).
    pub missile_reach: i32,
    /// How many times a sneak attack rolls its damage before the attacker's steps (`[sneak]`,
    /// `World::sneak_multiplier`).
    pub multiplier: u32,
    /// How much less the sneak multiplier and the critical multiplier are against a target
    /// with no vitals, each never below ×1 (`[sneak]`, `combat::Target::vitals_less`).
    pub no_vitals_less: u32,
    /// How many turns the player stays aware of a creature they have seen.
    pub memory_turns: u64,
    /// The tags of what has no vitals to find: its sneak and critical multipliers are
    /// `no_vitals_less` lower ([`Content::has_vitals`]).
    pub no_vitals: Vec<String>,
    /// Noticing (`[notice]`, `world/combat/notice.rs`): the check a watcher makes for a hostile
    /// its sight reaches; `None` when nobody hides from anyone (no table, or `enabled = false`):
    /// whoever sight reaches is seen.
    pub notice: Option<NoticeRules>,
    /// The hearing check's stages and loudness term (`[heard]`, `world/turn/hearing.rs`): read
    /// only with `notice` (whose `base`, distance, and `busy` it shares); `None` with it.
    pub heard: Option<HeardRules>,
}

/// The numbers of the noticing check (`[notice]`; `docs/dev/surprise.md` "Noticing"): the
/// watcher rolls 2d12 + its Willpower modifier + its Notice and notices the hider on `base` + the
/// hider's passive or more.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NoticeRules {
    #[serde(default = "yes")]
    enabled: bool,
    /// What the watcher needs at even sides (every term 0).
    pub base: i32,
    /// The distance, in cells (Chebyshev), at which distance adds nothing.
    pub neutral: i32,
    /// What each cell farther adds to the hider's passive (and each nearer takes off).
    pub per_cell: i32,
    /// The least the distance gives (beside the watcher).
    pub least: i32,
    /// The most the distance gives (no bonus while the hider gives off light).
    pub most: i32,
    /// What a cell under the watcher's eye's threshold gives (not while the hider gives off light).
    pub dark: i32,
    /// Light over the eye's threshold takes 1 off per this much.
    pub light_step: i32,
    /// The most light over the threshold takes off.
    pub light_most: i32,
    /// What a light the hider gives off takes off when its preset names no `beacon`.
    pub beacon: i32,
    /// What a busy watcher (one that saw another hostile it noticed within `busy_turns` turns)
    /// gives the hider.
    pub busy: i32,
    /// How recently the watcher must have seen another noticed hostile to be busy.
    pub busy_turns: u64,
    /// What a hider whose last action was a wait gets (stillness).
    pub still: i32,
    /// How many turns a watcher keeps an actor it noticed but has not seen since.
    pub memory_turns: u64,
}

/// The numbers only the hearing check has (`[heard]`; `docs/dev/hearing.md` "The hearing
/// check"): the listener rolls 2d12 + its Willpower modifier + its Listen against `[notice]
/// base` + the noise's passive, and the margin it makes it by is the stage it hears at.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HeardRules {
    /// The least margin heard clear (under it: faint).
    pub clear: i32,
    /// The least margin heard loud.
    pub loud: i32,
    /// The loudness at the source that adds nothing to the passive.
    pub reference: i32,
    /// Every this much quieter than `reference` adds 1 (louder takes 1 off), rounded down.
    pub per_loudness: i32,
}

impl HeardRules {
    /// The loudness term for a noise `loudness` loud at its source: `(reference − loudness) /
    /// per_loudness`, rounded down.
    pub fn loudness(&self, loudness: i32) -> i32 {
        (self.reference - loudness).div_euclid(self.per_loudness.max(1))
    }

    /// The stage a hearing check made by `margin` (0 or more) is heard at.
    pub fn stage(&self, margin: i32) -> crate::noise::Volume {
        use crate::noise::Volume;
        match crate::check::band(margin, &[self.clear, self.loud]) {
            0 => Volume::Faint,
            1 => Volume::Clear,
            _ => Volume::Loud,
        }
    }
}

fn yes() -> bool {
    true
}

impl NoticeRules {
    /// The distance term for a hider `cells` away (Chebyshev): `(cells − neutral) × per_cell`
    /// between `least` and `most`, and never above 0 for a `beacon`.
    pub fn distance(&self, cells: i32, beacon: bool) -> i32 {
        let term = ((cells - self.neutral) * self.per_cell).clamp(self.least, self.most);
        if beacon { term.min(0) } else { term }
    }

    /// The light term for a hider whose cell holds `brightness` (as the watcher's eye takes it,
    /// leaving out the hider's own light) against the eye's `threshold`: `dark` under it (0 for
    /// a `beacon`), else −1 per `light_step` over it, at most −`light_most`.
    pub fn light(&self, brightness: i32, threshold: i32, beacon: bool) -> i32 {
        if brightness < threshold {
            return if beacon { 0 } else { self.dark };
        }
        -((brightness - threshold) / self.light_step.max(1)).min(self.light_most)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SurpriseFile {
    surprise: SurpriseTable,
    sneak: SneakTable,
    #[serde(default)]
    notice: Option<NoticeRules>,
    #[serde(default)]
    heard: Option<HeardRules>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SneakTable {
    multiplier: u32,
    no_vitals_less: u32,
    missile_reach: i32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SurpriseTable {
    status: String,
    difficulty: i32,
    memory_turns: u64,
    #[serde(default)]
    no_vitals: Vec<String>,
}

impl SurpriseRules {
    /// Parses `data/surprise.toml`: the status must be known, and each tag of the tag form.
    pub(super) fn parse(file: &str, text: &str, content: &Content) -> Result<Self, ContentError> {
        let err = |m: String| ContentError::new(file, m);
        let parsed: SurpriseFile = toml::from_str(text).map_err(|e| err(e.to_string()))?;
        let table = &parsed.surprise;
        let status = (content.status_id(&table.status))
            .ok_or_else(|| err(format!("unknown status `{}`", table.status)))?;
        for tag in &table.no_vitals {
            super::tag::check(tag).map_err(|m| err(format!("`no_vitals`: {m}")))?;
        }
        Ok(Self {
            status,
            difficulty: table.difficulty,
            missile_reach: parsed.sneak.missile_reach,
            multiplier: parsed.sneak.multiplier,
            no_vitals_less: parsed.sneak.no_vitals_less,
            memory_turns: table.memory_turns,
            no_vitals: table.no_vitals.clone(),
            notice: (parsed.notice).filter(|n| n.enabled),
            heard: parsed
                .heard
                .filter(|_| parsed.notice.is_some_and(|n| n.enabled)),
        })
    }
}

impl super::RulesFile for SurpriseRules {
    const PATH: &'static str = "data/surprise.toml";

    fn parse(path: &str, text: &str, content: &Content) -> Result<Self, ContentError> {
        Self::parse(path, text, content)
    }
}

impl Content {
    /// Whether creature type `id` has vitals to find: the one reader of what has none. Without
    /// vitals its sneak and critical multipliers are lower ([`Content::vitals_less`]): an
    /// incorporeal type; one that says
    /// `vitals = false`; an animated object or a type carrying a `no_vitals` tag. Everything has
    /// vitals without the surprise rules (fixtures).
    pub fn has_vitals(&self, id: CreatureId) -> bool {
        let Some(rules) = self.surprise() else {
            return true;
        };
        let def = self.creature(id);
        if def.incorporeal.is_some() || !def.vitals {
            return false;
        }
        def.animated.is_none() && !rules.no_vitals.iter().any(|t| self.has_tag(id, t))
    }

    /// How much less the sneak and critical multipliers are against creature type `id`: the
    /// rules' `no_vitals_less` when it has no vitals ([`Content::has_vitals`]), else 0.
    pub fn vitals_less(&self, id: CreatureId) -> u32 {
        match self.surprise() {
            Some(rules) if !self.has_vitals(id) => rules.no_vitals_less,
            _ => 0,
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::content::{Content, ContentFiles};

    const PATH: &str = "data/surprise.toml";

    #[test]
    fn the_shipped_rules_parse() {
        let content = crate::test_support::builtin();
        let rules = content.surprise().expect("surprise is in the game");
        assert_eq!(content.status(rules.status).id, "surprised");
        assert_eq!(rules.difficulty, 13);
        assert_eq!(rules.missile_reach, 6);
        assert_eq!((rules.multiplier, rules.no_vitals_less), (2, 1));
        assert_eq!(rules.memory_turns, 20);
        assert!(rules.no_vitals.iter().any(|t| t == "skeleton"));
        let notice = rules.notice.expect("noticing is in the game");
        assert_eq!((notice.base, notice.memory_turns, notice.still), (4, 20, 2));
        let heard = rules.heard.expect("hearing is in the game");
        assert_eq!((heard.clear, heard.loud), (5, 10));
    }

    #[test]
    fn the_loudness_term_and_the_stages_are_the_designs() {
        use crate::noise::Volume;
        let content = crate::test_support::builtin();
        let heard = content.surprise().and_then(|r| r.heard).expect("hearing");
        // A darkling's 15, a step's 60, a fighter in mail's 75, a goblin's 120.
        assert_eq!([15, 60, 75, 120].map(|l| heard.loudness(l)), [4, 0, -2, -6]);
        let stages = [0, 4, 5, 9, 10, 20].map(|m| heard.stage(m));
        use Volume::{Clear, Faint, Loud};
        assert_eq!(stages, [Faint, Faint, Clear, Clear, Loud, Loud]);
    }

    #[test]
    fn bad_rules_are_refused_and_the_file_is_optional() {
        let good = ContentFiles::builtin()
            .get(PATH)
            .expect("shipped")
            .to_string();
        for (from, to, why) in [
            ("\"surprised\"", "\"nothing\"", "unknown status `nothing`"),
            ("\"skeleton\"", "\"skel eton\"", "a word without"),
        ] {
            assert!(good.contains(from), "{from}");
            let mut files = ContentFiles::builtin();
            files.insert(PATH, &good.replacen(from, to, 1));
            let err = Content::load(&files).expect_err(to);
            assert!(err.message.contains(why), "{to}: {}", err.message);
        }
        let mut files = ContentFiles::builtin();
        files.insert(PATH, &good.replacen("enabled = true", "enabled = false", 1));
        let content = Content::load(&files).expect("noticing switched off");
        assert_eq!(content.surprise().expect("rules").notice, None);
        let mut files = ContentFiles::builtin();
        files.remove(PATH);
        let content = Content::load(&files).expect("surprise is optional");
        assert!(content.surprise().is_none());
    }

    #[test]
    fn the_distance_and_light_terms_are_the_designs() {
        let content = crate::test_support::builtin();
        let n = content.surprise().and_then(|r| r.notice).expect("noticing");
        let by_cells: Vec<i32> = [1, 2, 3, 4, 6, 9].map(|c| n.distance(c, false)).to_vec();
        assert_eq!(by_cells, [-4, -2, 0, 2, 6, 6]);
        let beacon: Vec<i32> = [1, 2, 3, 4, 6, 9].map(|c| n.distance(c, true)).to_vec();
        assert_eq!(
            beacon,
            [-4, -2, 0, 0, 0, 0],
            "a beacon gets no distance bonus"
        );
        let normal: Vec<i32> = [30, 50, 79, 100, 193, 240]
            .map(|b| n.light(b, 40, false))
            .to_vec();
        assert_eq!(normal, [2, 0, -1, -3, -7, -10]);
        assert_eq!(n.light(30, 40, true), 0, "a beacon gets no dark bonus");
        assert_eq!(n.light(400, 40, true), -10, "at most −10");
        let low: Vec<i32> = [10, 30, 50, 100].map(|b| n.light(b, 12, false)).to_vec();
        assert_eq!(
            low,
            [2, 0, -1, -4],
            "low-light eyes find everything brighter"
        );
    }
}
