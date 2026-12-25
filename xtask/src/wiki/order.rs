//! The order the tables list content in. The creature, object, material, and affix tables are
//! directories read in path order (docs/dev/content.md), so no table follows that order: each
//! list here sorts by an explicit key, the group a page reads by first, then the name.

use ascmearc_simulation::content::{
    AffixDef, AffixKind, CampaignDef, CampaignKind, Content, CreatureDef, CreatureId, MaterialDef,
    MaterialId, ObjectDef, ObjectId,
};
use std::collections::BTreeSet;

/// The campaigns the wiki describes, in content order: those of kind `campaign`, the test world
/// left out; while content has none, every campaign.
pub(super) fn campaigns(content: &Content) -> Vec<&CampaignDef> {
    let all = content.campaigns();
    let playable: Vec<_> = (all.iter())
        .filter(|c| c.kind == CampaignKind::Campaign)
        .collect();
    if playable.is_empty() {
        all.iter().collect()
    } else {
        playable
    }
}

/// Whether the wiki describes what campaign `owner` owns (`None`: shared, always).
pub(super) fn described(content: &Content, owner: Option<&str>) -> bool {
    owner.is_none_or(|id| campaigns(content).iter().any(|c| c.id == id))
}

/// Every object with its id: by item class (the order of `item_classes.toml`, as item lists in
/// the game group), then by weapon skill (the order of `weapon_skills.toml`, so the weapons of one skill
/// stand together), then by value (the humble before the fine: leather cap, iron helm, great
/// helm), then by name.
pub(super) fn objects(content: &Content) -> Vec<(ObjectId, &ObjectDef)> {
    let mut all: Vec<_> = (content.object_defs().iter().enumerate())
        .map(|(i, o)| (ObjectId(i as u16), o))
        .collect();
    all.sort_by_cached_key(|(_, o)| {
        let class = o.class;
        let skill = o.skill.map_or(usize::MAX, |s| usize::from(s.0));
        (class, skill, o.value, o.name.to_lowercase())
    });
    all
}

/// Every creature type the wiki describes ([`described`]) with its id, by name. A family of
/// animated types (animated blades) is one row, its first member's: the animated objects page
/// gives every level's numbers. Of the templated types ("ogre zombie"), those a place names.
pub(super) fn creatures(content: &Content) -> Vec<(CreatureId, &CreatureDef)> {
    let mut all: Vec<_> = (content.creature_defs().iter().enumerate())
        .filter(|(_, c)| described(content, c.campaign.as_deref()))
        .map(|(i, c)| (CreatureId(i as u16), c))
        .filter(|&(id, _)| content.family(id) == id)
        .collect();
    let living = living(content);
    all.extend((content.layered_creatures()).filter(|(id, _)| living.contains(id)));
    all.sort_by_cached_key(|(_, c)| c.name.to_lowercase());
    all
}

/// The creature types the wiki's dungeons, levels, and encounters name as living there, and
/// those of a calling.
fn living(content: &Content) -> BTreeSet<CreatureId> {
    let mut living: BTreeSet<_> = content.called().collect();
    for view in campaigns(content).iter().map(|c| content.view(&c.id)) {
        let floors = view.dungeons().flat_map(|d| {
            let plans = d.plans().filter_map(|p| p.spawning.as_ref());
            d.spawning.iter().chain(plans)
        });
        let levels = (content.levels())
            .filter(|l| content.level_campaign(&l.id) == Some(view.campaign()))
            .filter_map(|l| Some(&l.spawning.as_ref()?.1));
        living.extend((floors.chain(levels)).flat_map(|s| s.population.iter().copied()));
        let met = view.encounter_tables().flat_map(|t| &t.entries);
        living.extend(met.flat_map(|e| e.group.iter().map(|&(c, _)| c)));
    }
    living
}

/// Every material with its id, by name.
pub(super) fn materials(content: &Content) -> Vec<(MaterialId, &MaterialDef)> {
    let mut all: Vec<_> = (content.materials().iter().enumerate())
        .map(|(i, m)| (MaterialId(i as u16), m))
        .collect();
    all.sort_by_cached_key(|(_, m)| m.name.to_lowercase());
    all
}

/// The affixes of `kind`, by name ("of Balance" before "of the Bear", case ignored).
pub(super) fn affixes(content: &Content, kind: AffixKind) -> Vec<&AffixDef> {
    let mut all: Vec<_> = (content.affixes().all().iter())
        .filter(|a| a.kind == kind)
        .collect();
    all.sort_by_cached_key(|a| a.name.to_lowercase());
    all
}
