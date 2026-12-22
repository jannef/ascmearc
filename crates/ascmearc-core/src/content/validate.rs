//! The cross-checks run once everything is loaded.

use super::particles::Host;
use super::{
    Content, ContentError, CreatureId, DangerRule, GlyphAnim, LevelKind, LevelTemplate, MAX_LEVEL,
    Particles, Placement, Spawning, StairsDir, danger,
};
use std::collections::{BTreeMap, BTreeSet};

impl Content {
    /// Every altar a campaign's level or a vault places has a side (`content/altar.rs`): a bare
    /// `altar` with no `side` or `faith` is for test content only (a test world's, or a level
    /// outside every campaign).
    fn check_altars(&self) -> Result<(), ContentError> {
        let Some(altar) = self.altars().terrain else {
            return Ok(());
        };
        let bare = |t: &LevelTemplate| {
            (t.terrain.iter())
                .find(|(p, terrain)| **terrain == altar && !t.altars.contains_key(p))
                .map(|(p, _)| p)
        };
        let shipped = |id: &str| {
            (self.level_campaign(id).and_then(|c| self.campaign(c)))
                .is_some_and(|c| c.kind != super::CampaignKind::Test)
        };
        let levels = (self.levels.iter())
            .filter(|l| shipped(&l.id))
            .map(|l| (self.level_file(&l.id).to_string(), l));
        let vaults = (self.vaults().iter()).map(|v| (v.file(), &v.template));
        for (file, template) in levels.chain(vaults) {
            if let Some(p) = bare(template) {
                return Err(ContentError::new(
                    &file,
                    format!("the altar at {p} has no `side` or `faith` (data/altars.toml)"),
                ));
            }
        }
        Ok(())
    }

    /// Cross-file checks: at most one overworld, stair and hidden location targets, and each scenario's start level,
    /// vision profile, and character's race and class exist. Levels of dungeon branches (`depths:3`) and local areas
    /// of the overworld (`local:12,30`) count as existing.
    pub(super) fn validate(&self) -> Result<(), ContentError> {
        self.check_altars()?;
        // At most one overworld a campaign (and one outside every campaign).
        let mut overworlds: BTreeMap<Option<&str>, &str> = BTreeMap::new();
        for level in (self.levels.iter()).filter(|l| l.kind == LevelKind::Overworld) {
            if overworlds
                .insert(self.level_campaign(&level.id), &level.id)
                .is_some()
            {
                return Err(ContentError::new(
                    self.level_file(&level.id),
                    "a campaign can have only one level of kind `overworld`",
                ));
            }
        }
        // A hidden location's id names one place in its campaign, whichever level holds it.
        let mut hidden_ids: BTreeMap<(&str, &str), &str> = BTreeMap::new();
        for level in self.levels.iter() {
            let campaign = self.level_campaign(&level.id).unwrap_or_default();
            for hidden in level.hidden.values() {
                if let Some(first) = hidden_ids.insert((campaign, &hidden.id), &level.id) {
                    return Err(ContentError::new(
                        self.level_file(&level.id),
                        format!(
                            "hidden location `{}` is placed on level `{first}` already",
                            hidden.id
                        ),
                    ));
                }
            }
        }
        for level in self.levels.iter() {
            let campaign = self.level_campaign(&level.id).unwrap_or_default();
            // Nothing leads into a Pit but a portal.
            let pit = (level.stairs.iter().filter_map(|l| l.to.as_deref()))
                .chain(level.hidden.values().filter_map(|h| h.to.as_deref()))
                .find(|to| self.is_portal_floor(to));
            if let Some(to) = pit {
                return Err(ContentError::new(
                    self.level_file(&level.id),
                    format!("leads to `{to}`, a Pit's floor: only a portal opens one"),
                ));
            }
            for link in &level.stairs {
                if let Some(to) = &link.to
                    && !self.has_level(campaign, to)
                {
                    return Err(ContentError::new(
                        self.level_file(&level.id),
                        format!("stairs at {} lead to unknown level `{to}`", link.pos),
                    ));
                }
            }
            for (pos, hidden) in &level.hidden {
                if let Some(to) = &hidden.to
                    && !self.has_level(campaign, to)
                {
                    return Err(ContentError::new(
                        self.level_file(&level.id),
                        format!(
                            "hidden location `{}` at {pos} leads to unknown level `{to}`",
                            hidden.id
                        ),
                    ));
                }
            }
        }
        // A way up: `below` names a level of another, bounded branch of the
        // same campaign.
        for def in self.dungeons.iter() {
            let Some(below) = &def.below else { continue };
            let fits = self.branch_level(below).is_some_and(|(other, _)| {
                other.id != def.id
                    && other.endless.is_none()
                    && other.portal.is_none()
                    && other.campaign == def.campaign
            });
            if !fits {
                return Err(ContentError::new(
                    "data/dungeons/",
                    format!(
                        "dungeon `{}`: `below = \"{below}\"` is no level of another bounded \
                         branch of its campaign",
                        def.id
                    ),
                ));
            }
        }
        // A bottom: `bottom` names a hand-made level of the same
        // campaign whose `<` leads back to the deepest level (or a hidden one will, once revealed:
        // the Skeul Hir's in Gimmwīc).
        for def in self.dungeons.iter() {
            let Some(bottom) = &def.bottom else { continue };
            let deepest = def.level_id(def.depth);
            let back = |l: &LevelTemplate| {
                let to = Some(deepest.as_str());
                let up = |t| self.terrain(t).stairs == Some(StairsDir::Up);
                (l.stairs.iter()).any(|s| s.dir == StairsDir::Up && s.to.as_deref() == to)
                    || (l.hidden.values()).any(|h| up(h.terrain) && h.to.as_deref() == to)
            };
            let fits = self.levels.named(bottom).is_some_and(back)
                && self.level_campaign(bottom) == def.campaign.as_deref();
            if !fits {
                return Err(ContentError::new(
                    "data/dungeons/",
                    format!(
                        "dungeon `{}`: `bottom = \"{bottom}\"` is no hand-made level of its \
                         campaign with a `<` back to `{deepest}`",
                        def.id
                    ),
                ));
            }
        }
        // A way above: `above` names a level of another, bounded branch of its campaign that keeps
        // a hidden way down into the branch's first level (`[[dungeon.levels]]`'s `hidden`).
        for def in self.dungeons.iter() {
            let Some(above) = &def.above else { continue };
            let first = def.level_id(1);
            let down = |h: &super::HiddenLocation| {
                h.to.as_deref() == Some(first.as_str())
                    && self.terrain(h.terrain).stairs == Some(StairsDir::Down)
            };
            let fits = self.branch_level(above).is_some_and(|(other, depth)| {
                other.id != def.id
                    && other.endless.is_none()
                    && other.portal.is_none()
                    && other.campaign == def.campaign
                    && other.hidden_location(depth).is_some_and(down)
            });
            if !fits {
                return Err(ContentError::new(
                    "data/dungeons/",
                    format!(
                        "dungeon `{}`: `above = \"{above}\"` is no level of another bounded \
                         branch of its campaign keeping a hidden way down to `{first}`",
                        def.id
                    ),
                ));
            }
        }
        // Checked after the branches' own ways, whose errors say more.
        self.check_generated_hidden(&hidden_ids)?;
        // A floor above the ground: `below` names a hand-made outdoor level of its size and
        // campaign (docs/dev/world.md), so its air cells show the ground cell for cell.
        for level in self.levels.iter() {
            let Some(below) = &level.below else { continue };
            let campaign = self.level_campaign(&level.id);
            let fits = self.levels.named(below).is_some_and(|under| {
                under.kind == LevelKind::Outdoor
                    && under.terrain.width() == level.terrain.width()
                    && under.terrain.height() == level.terrain.height()
                    && self.level_campaign(&under.id) == campaign
            });
            if !fits {
                return Err(ContentError::new(
                    self.level_file(&level.id),
                    format!(
                        "`below = \"{below}\"` is no hand-made outdoor level of its campaign and \
                         size ({}×{})",
                        level.terrain.width(),
                        level.terrain.height()
                    ),
                ));
            }
        }
        for (id, scenario) in self.scenarios.ids() {
            let file = self.scenarios.file(id);
            let campaign = scenario.campaign.as_deref().unwrap_or_default();
            // The surface is its campaign's map's (`world/levels/surface.rs`).
            let surface =
                scenario.start_level == super::SURFACE && self.overworld_of(campaign).is_some();
            if !surface && !self.has_level(campaign, &scenario.start_level) {
                return Err(ContentError::new(
                    file,
                    format!("unknown start level `{}`", scenario.start_level),
                ));
            }
            // A start on the walk at a place: one its square lays there (§9.6).
            if let Some(place) = &scenario.start_place
                && (!surface || self.walk_place(campaign, place).is_none())
            {
                return Err(ContentError::new(
                    file,
                    format!(
                        "`start_place = \"{place}\"`: no place of the walk (`world:0`) is named so"
                    ),
                ));
            }
            if let Some(level) = self.levels.named(&scenario.start_level)
                && level.player_start.is_none()
            {
                return Err(ContentError::new(
                    file,
                    format!("start level `{}` has no player start", level.id),
                ));
            }
            if let Some(character) = &scenario.character {
                character
                    .check(self)
                    .map_err(|m| ContentError::new(file, format!("character: {m}")))?;
            }
        }
        self.check_populations()
    }

    /// Every type of an area's `population` is one its draws may give ([`danger::comes`]) on some
    /// floor, at some level of the player's where the area grows with them.
    fn check_populations(&self) -> Result<(), ContentError> {
        for def in self.dungeons.iter() {
            // A branch whose danger never rises has no roster's top.
            let top = |e: super::Endless| e.roster_depth.min(danger::MAX_DANGER.into());
            let floors = 1..=def.endless.map_or(def.depth, top);
            let areas = floors.filter_map(|depth| {
                let plan = def.plan(depth)?;
                Some((plan.danger?, depth, plan.spawning.as_ref()?))
            });
            self.check_population(areas).map_err(|m| {
                ContentError::new("data/dungeons/", format!("dungeon `{}`: {m}", def.id))
            })?;
        }
        for level in self.levels.iter() {
            let area = level.spawning.iter().map(|(rule, s)| (*rule, 1, s));
            (self.check_population(area))
                .map_err(|m| ContentError::new(self.level_file(&level.id), m))?;
        }
        Ok(())
    }

    /// [`Content::check_populations`] for one area: its floors' danger rules, depths, and folk.
    fn check_population<'a>(
        &self,
        floors: impl Iterator<Item = (DangerRule, u32, &'a Spawning)>,
    ) -> Result<(), String> {
        let mut comes: BTreeMap<CreatureId, bool> = BTreeMap::new();
        for (rule, depth, s) in floors {
            let levels = 1..=if rule.scales() { MAX_LEVEL } else { 1 };
            let candidates = self.candidates(&s.population, &BTreeSet::new());
            for (&kind, candidate) in s.population.iter().zip(candidates) {
                let comes = comes.entry(kind).or_default();
                *comes = *comes
                    || (levels.clone())
                        .any(|l| danger::comes(candidate, rule.at(depth, l), &s.odds));
            }
        }
        match comes.iter().find(|(_, comes)| !**comes) {
            None => Ok(()),
            Some((&kind, _)) => Err(format!(
                "`population`: no draw gives `{}` at any danger here",
                self.creature(kind).id
            )),
        }
    }

    /// A generated level's hidden location (`[[dungeon.levels]]`'s `hidden`) is the far end of a
    /// hidden way: a hand-made level of its campaign hides one of the same id (`placed`, by
    /// campaign and id), the two lead to each other's levels or both to the one floor of a
    /// branch between them (its `above` the generated end's level, its `bottom` the hand-made
    /// one's: the Skeul Hir), and no other generated level hides that id. One reveal opens both
    /// ends (`world/levels/reveal.rs`).
    fn check_generated_hidden(
        &self,
        placed: &BTreeMap<(&str, &str), &str>,
    ) -> Result<(), ContentError> {
        let mut seen: BTreeMap<(&str, &str), String> = BTreeMap::new();
        for def in self.dungeons.iter() {
            let campaign = def.campaign.as_deref().unwrap_or_default();
            for (level, hidden) in def.hidden_locations() {
                let err = |m: String| {
                    ContentError::new(
                        "data/dungeons/",
                        format!("dungeon `{}`: hidden location `{}` {m}", def.id, hidden.id),
                    )
                };
                if let Some(first) = seen.insert((campaign, &hidden.id), level.clone()) {
                    return Err(err(format!("is kept on level `{first}` already")));
                }
                let twin = placed.get(&(campaign, hidden.id.as_str())).copied();
                let back = twin.and_then(|l| self.levels.named(l)).and_then(|l| {
                    (l.hidden.values())
                        .find(|h| h.id == hidden.id && h.to.as_deref() == Some(level.as_str()))
                });
                let between = hidden.to.as_deref().and_then(|to| {
                    let (branch, _) = self.branch_level(to)?;
                    let both = twin.and_then(|l| self.levels.named(l)).and_then(|l| {
                        (l.hidden.values())
                            .find(|h| h.id == hidden.id && h.to.as_deref() == Some(to))
                    });
                    (branch.depth == 1
                        && branch.above.as_deref() == Some(level.as_str())
                        && branch.bottom.as_deref() == twin)
                        .then_some(both)
                        .flatten()
                });
                let each_other = back.is_some() && twin == hidden.to.as_deref();
                if !each_other && between.is_none() {
                    return Err(err(format!(
                        "is no far end: a hand-made level of its campaign hides the same id, \
                         leading to `{level}` (or both to the one floor of a branch between \
                         them), and it leads there"
                    )));
                }
            }
        }
        Ok(())
    }
}

/// Checks the presentation-only animation and effect fields of a terrain, creature, or object
/// type, and gives its particle placements checked and resolved against the particle `table`.
#[allow(clippy::too_many_arguments)]
pub(super) fn check_effects(
    file: &str,
    kind: &str,
    id: &str,
    anim: Option<&GlyphAnim>,
    glow: f32,
    haze: f32,
    particles: &[Placement],
    table: &Particles,
) -> Result<Vec<Placement>, ContentError> {
    let err = |m: String| ContentError::new(file, format!("{kind} `{id}`: {m}"));
    if let Some(anim) = anim {
        anim.check().map_err(err)?;
    }
    if !glow.is_finite() || !haze.is_finite() {
        return Err(err("`glow` and `haze` must be numbers".into()));
    }
    let host = match kind {
        "terrain" => Host::Terrain {
            flows: anim.is_some_and(GlyphAnim::is_flow),
        },
        "creature" => Host::Creature,
        _ => Host::Object,
    };
    let mut placed = particles.to_vec();
    for placement in &mut placed {
        (table.place(placement, host)).map_err(|m| err(format!("particles: {m}")))?;
    }
    Ok(placed)
}
