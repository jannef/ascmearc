//! `then` chains (docs/design/particles.md §3.1, §4.3, §9.7): a kind may name the kind born
//! where and when each of its particles dies, and that one a follow-up of its own. A chain is a
//! line of kinds with fixed counts: never a cycle, at most `chain_depth` steps below a kind that
//! is placed, and with its whole tree inside the emitter limit.

use super::kind::{ParticleKind, THEN_COUNT};
use super::{ParticleKindId, Particles, reach};
use crate::content::ContentError;
use std::collections::BTreeMap;

/// Resolves every kind's `then` (`names`, in the kinds' order) and refuses a cycle, naming it,
/// and a follow-up that is not a burst of 1 to [`THEN_COUNT`]. `files` are the kinds' files.
pub(super) fn link(
    kinds: &mut [ParticleKind],
    names: &[Option<String>],
    files: &[String],
    ids: &BTreeMap<String, ParticleKindId>,
) -> Result<(), ContentError> {
    for (i, name) in names.iter().enumerate() {
        let Some(name) = name else {
            continue;
        };
        let then = ids.get(name).copied().ok_or_else(|| {
            let id = &kinds[i].id;
            ContentError::new(
                &files[i],
                format!("particle `{id}`: `then` names no particle kind `{name}`"),
            )
        })?;
        kinds[i].then = Some(then);
    }
    for start in 0..kinds.len() {
        let mut path = vec![start];
        while let Some(next) = kinds[path[path.len() - 1]].then {
            let next = usize::from(next.0);
            if let Some(from) = path.iter().position(|k| *k == next) {
                let cycle = &path[from..];
                let line: Vec<&str> = (cycle.iter().chain([&next]))
                    .map(|k| kinds[*k].id.as_str())
                    .collect();
                let mut defined: Vec<&str> = Vec::new();
                for k in cycle {
                    if !defined.contains(&files[*k].as_str()) {
                        defined.push(&files[*k]);
                    }
                }
                return Err(ContentError::new(
                    &files[cycle[0]],
                    format!(
                        "particle kinds form a cycle: {} (defined in {})",
                        line.join(" → "),
                        defined.join(", ")
                    ),
                ));
            }
            path.push(next);
        }
    }
    for (i, kind) in kinds.iter().enumerate() {
        let Some(then) = kind.then.map(|id| &kinds[usize::from(id.0)]) else {
            continue;
        };
        if !(1..=THEN_COUNT).contains(&then.count) {
            return Err(ContentError::new(
                &files[i],
                format!(
                    "particle `{}`: `then` names `{}`, which is not a burst of `count` 1 to \
                     {THEN_COUNT}",
                    kind.id, then.id
                ),
            ));
        }
    }
    Ok(())
}

impl Particles {
    /// The chain the kind `root` starts: itself (level 0), then each follow-up in turn.
    pub fn chain(&self, root: ParticleKindId) -> Vec<ParticleKindId> {
        let mut chain = vec![root];
        // No chain comes back to a kind already in it: `link` refused the cycles.
        while let Some(then) = self.kind(chain[chain.len() - 1]).then {
            chain.push(then);
        }
        chain
    }

    /// The instances one emitter of the kind `root` needs at each level of its chain, level 0
    /// first: the root slots whose particles of that level could be alive, times the product of
    /// the counts along the chain to it.
    pub fn chain_instances(&self, root: ParticleKindId) -> Vec<u64> {
        let first = self.kind(root);
        let (mut seconds, mut counts) = (0.0, 1u64);
        (self.chain(root).into_iter().enumerate())
            .map(|(level, id)| {
                let kind = self.kind(id);
                seconds += kind.life[1] + kind.stagger;
                if level > 0 {
                    counts = counts.saturating_mul(u64::from(kind.count));
                }
                first.slots_over(seconds).saturating_mul(counts)
            })
            .collect()
    }

    /// The reach of the kind `root` with its chain, `[x, y]` in cells: the sum of its levels'
    /// reaches, whatever their counts.
    pub fn reach(&self, root: ParticleKindId) -> [f32; 2] {
        (self.chain(root).into_iter()).fold([0.0, 0.0], |sum, id| {
            let own = reach::of_kind(self.kind(id));
            [sum[0] + own[0], sum[1] + own[1]]
        })
    }

    /// Checks the kind `root` as one that is placed (on a field, if `field`), against the limits
    /// file: its chain's depth, its whole tree against the emitter limit, and on a field its
    /// slots a cell and its reach.
    pub(in crate::content) fn check_placed(
        &self,
        root: ParticleKindId,
        field: bool,
    ) -> Result<(), String> {
        let limits = &self.limits;
        let id = &self.kind(root).id;
        let chain = self.chain(root);
        let line = || {
            let ids: Vec<&str> = chain.iter().map(|k| self.kind(*k).id.as_str()).collect();
            ids.join(" → ")
        };
        let depth = chain.len() - 1;
        if depth > limits.chain_depth as usize {
            return Err(format!(
                "particle kind `{id}` chains {depth} steps deep ({}): the limit `chain_depth` \
                 is {}",
                line(),
                limits.chain_depth
            ));
        }
        let instances = self.chain_instances(root);
        let tree = instances.iter().fold(0u64, |sum, n| sum.saturating_add(*n));
        if tree > u64::from(limits.emitter) {
            return Err(format!(
                "particle kind `{id}` needs {tree} particles an emitter with its `then` chain \
                 ({}): the limit `emitter` is {}",
                line(),
                limits.emitter
            ));
        }
        if !field {
            return Ok(());
        }
        let slots = u64::from(limits.field_slots);
        if instances[0] > slots {
            return Err(format!(
                "particle kind `{id}` needs {} time slots a cell on a field: the limit \
                 `field_slots` is {slots}",
                instances[0]
            ));
        }
        if let Some(level) = instances.iter().position(|n| *n > 2 * slots) {
            return Err(format!(
                "particle kind `{id}` on a field: its follow-up `{}` needs {} particles a \
                 cell, and twice the limit `field_slots` is {}",
                self.kind(chain[level]).id,
                instances[level],
                2 * slots
            ));
        }
        let [x, y] = self.reach(root);
        if x.max(y) > limits.margin as f32 {
            return Err(format!(
                "particle kind `{id}` on a field reaches {x:.2} cells across and {y:.2} up or \
                 down from its cell: the limit `margin` is {}",
                limits.margin
            ));
        }
        Ok(())
    }
}
