//! Material stock in the world (docs/dev/items.md "Stock"):
//! the profession that works a material, as `data/stock.toml` names it. Salvage and recipes read
//! it; nothing in code names a group or a skill.

use crate::content::MaterialId;
use crate::skills::SkillId;
use crate::stats::Stat;
use crate::world::World;

impl World {
    /// The skill that works `material` and the stat its checks are made by: the gems' profession
    /// for a gem, else its group's; none for a material no profession takes.
    pub fn profession_of(&self, material: MaterialId) -> Option<(SkillId, Stat)> {
        let p = self
            .content
            .stock()
            .profession_of(&self.content, material)?;
        Some((p.skill, p.stat))
    }
}

#[cfg(test)]
mod tests {

    use crate::stats::Stat;

    #[test]
    fn a_material_is_worked_by_its_groups_profession() {
        let world = crate::test_support::world("arena");
        let of = |id: &str| {
            let m = world.content.material_id(id).expect(id);
            (world.profession_of(m)).map(|(s, stat)| (world.content.skill(s).id.clone(), stat))
        };
        assert_eq!(of("iron"), Some(("metalcraft".into(), Stat::Strength)));
        assert_eq!(of("ironwood"), Some(("woodcraft".into(), Stat::Dexterity)));
        assert_eq!(of("fur"), Some(("woodcraft".into(), Stat::Dexterity)));
        assert_eq!(of("silk"), None);
    }
}
