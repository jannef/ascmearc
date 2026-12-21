//! Content's accessors for damage, resources, statuses, and diseases.

use super::{Content, DamageTypeId, Healing, ResourceId, StatusId};

impl Content {
    /// The resource every character holds from creation (`everyone`: stamina), if any.
    pub fn everyone_resource(&self) -> Option<ResourceId> {
        let i = self.resources.iter().position(|r| r.everyone)?;
        u16::try_from(i).ok().map(ResourceId)
    }

    /// The kind of damage bare hands, kicks, and shield bashes do (the type marked `unarmed`),
    /// if content names one.
    pub fn unarmed_damage(&self) -> Option<DamageTypeId> {
        let i = self.damage_types.iter().position(|t| t.unarmed)?;
        u8::try_from(i).ok().map(DamageTypeId)
    }

    /// The kinds `names` name (`damage_type` in data: one or two type ids), checked; none
    /// named is an untyped attack (soaked and wounding as every blow did before damage had
    /// types; the built-in data names one everywhere, a test checks).
    pub(crate) fn resolve_kinds(
        &self,
        names: Option<&super::de::OneOrMany<String>>,
    ) -> Result<crate::damage::Kinds, String> {
        use crate::damage::{Kinds, MAX_KINDS};
        let Some(names) = names else {
            return Ok(Kinds::NONE);
        };
        if self.damage_types.is_empty() {
            return Err("`damage_type` needs data/damage_types.toml".into());
        }
        let mut kinds = Vec::new();
        for name in names.as_slice() {
            let id = self
                .damage_type_id(name)
                .ok_or_else(|| format!("unknown damage type `{name}`"))?;
            kinds.push(id);
        }
        Kinds::of(&kinds).ok_or_else(|| format!("`damage_type` names at most {MAX_KINDS} types"))
    }

    /// The first status that makes its sufferer sleep (`sleeps`: Asleep), if any: the one a
    /// teeming den's sleepers are placed with.
    pub fn sleep_status(&self) -> Option<StatusId> {
        (self.status_ids()).find_map(|(id, def)| def.sleeps.then_some(id))
    }

    /// The first status that hides its sufferer (`hides`: Disguised), if any: the one a mimic is
    /// placed with.
    pub fn disguise_status(&self) -> Option<StatusId> {
        (self.status_ids()).find_map(|(id, def)| def.hides.then_some(id))
    }

    /// The passive healing rules (`[healing]` in `data/status.toml`).
    pub fn healing(&self) -> &Healing {
        &self.healing
    }

    /// The status diseases show as ("Diseased"); `None` without diseases.
    pub fn disease_status(&self) -> Option<StatusId> {
        self.disease_status
    }
}
