//! Loading statuses and diseases.

use super::{Content, ContentError, ContentFiles, disease, status};

impl Content {
    /// Statuses (optional: none): `data/status.toml` (the healing rules) and a file per status in
    /// `data/status/`, in path order (`NNN-<id>.toml`: the number keeps their order).
    pub(super) fn load_statuses(&mut self, files: &ContentFiles) -> Result<(), ContentError> {
        let path = "data/status/";
        let (healing, mut list) = status::parse_table(files.table("status"))?;
        for def in list.iter_mut() {
            def.grants = (self.traits.granted(&def.grants_spec))
                .map_err(|m| ContentError::new(path, format!("status `{}`: {m}", def.id)))?;
        }
        self.healing = healing;
        self.statuses = list;
        Ok(())
    }

    /// Diseases (`data/diseases.toml`). Their status must be one that nothing but diseases gives or
    /// takes away: no ticks, no easing, no wounds, no cures of its own.
    pub(super) fn load_diseases(&mut self, files: &ContentFiles) -> Result<(), ContentError> {
        let path = "data/diseases.toml";
        let text = files.get(path)?;
        let (status, list) = disease::parse(path, text)?;
        if let Some(status) = status {
            let def = self.status(status);
            if def.tick.is_some()
                || def.eases.is_some()
                || def.wound.is_some()
                || !def.cured_by.is_empty()
                || def.follows.is_some()
            {
                return Err(ContentError::new(
                    path,
                    format!(
                        "status `{}`: the status diseases show as lasts while they do: no \
                         `tick`, `eases`, `wound`, `cured_by`, or `follows` (cure the diseases \
                         instead)",
                        def.id
                    ),
                ));
            }
            if let Some(other) = self
                .statuses
                .iter()
                .find(|s| s.follows.map(|r| r.id()) == Some(status))
            {
                return Err(ContentError::new(
                    path,
                    format!(
                        "status `{}`: follows `{}`, the status diseases show as (only diseases \
                         give it)",
                        other.id, def.id
                    ),
                ));
            }
        }
        self.disease_status = status;
        self.diseases = list;
        Ok(())
    }
}
