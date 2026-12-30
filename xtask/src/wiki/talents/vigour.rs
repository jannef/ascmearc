//! What the vigour talents do, in the wiki's words (`ascmearc_simulation::talent::VigourEffect`):
//! one arm a variant, beside the area's enum and sum in `ascmearc-simulation/src/talent/vigour.rs`.

use super::super::util::stat_name;
use crate::wiki::util::{Term, link, signed};
use ascmearc_simulation::content::{Content, Ref, StatusDef};
use ascmearc_simulation::talent::VigourEffect;

/// What `effect` does, as the talents' tables say it.
pub(super) fn text(content: &Content, effect: &VigourEffect) -> String {
    let percent = |v: i32| format!("{} %", signed(v));
    let status = |id: &Ref<StatusDef>| content.status(id.id()).name.clone();
    match effect.clone() {
        VigourEffect::MaxHpPerLevels { per_levels: 1, .. } => "+1 maximum hit point a level".into(),
        VigourEffect::MaxHpPerLevels {
            per_levels,
            at_least,
        } => format!("+1 maximum hit point per {per_levels} levels, at least +{at_least}"),
        VigourEffect::MaxHpPercent { value } => {
            format!(
                "maximum hit points {} (rounded down, at least 1)",
                percent(value)
            )
        }
        VigourEffect::Stat { stat, value } => {
            format!(
                "{} {} (score and potential)",
                stat_name(stat),
                signed(value)
            )
        }
        VigourEffect::HealingPercent { value } => format!("healing pace {}", percent(value)),
        VigourEffect::DiseaseImmune => "you never catch a disease".to_string(),
        VigourEffect::Immune { to } => match content.damage_type_id(&to) {
            Some(kind) => format!(
                "immune to {} damage (it does nothing, whatever lowers your resistance)",
                content.damage_type(kind).name
            ),
            None => format!(
                "immune to {}: it never takes",
                (content.status_id(&to)).map_or(to.clone(), |s| content.status(s).name.clone())
            ),
        },
        VigourEffect::NoPenaltyTo { stat } => {
            format!("no status lowers your {}", stat_name(stat))
        }
        VigourEffect::WoundMore { value } => {
            format!("a big hit that wounds you wounds {value} degree more")
        }
        VigourEffect::RestingPercent { value } => {
            format!("healing pace while resting {}", percent(value))
        }
        VigourEffect::RiseFromAshes {
            hp_percent,
            status: id,
            radius,
            damage,
            damage_type,
            ..
        } => format!(
            "once in your life, a hit, a trap, or a status that would kill you does not (starving \
             and choking still do): you rise with {hp_percent} % of your maximum hit points \
             (Ashen ones) and any bleeding stops, {damage} {} damage strikes every \
             creature within {radius} cell (one roll; no roll to hit) and the ice there melts, \
             and you are {}",
            content.damage_type(damage_type.id()).id,
            status(&id)
        ),
        VigourEffect::RebornWhole => "rising from the ashes brings you back whole: every hit \
             point, every status effect and disease gone (nothing follows them), and no Ashen"
            .to_string(),
        VigourEffect::SecondRising => {
            "you may rise from the ashes a second time in your life".to_string()
        }
        VigourEffect::InsideOut { status, hp } => {
            let status = content.status(status.id());
            format!(
                "[magical healing](healing.md#magical-healing) takes the hit points it would \
                 have given, can kill you, and stops no bleeding; each time {} would harm you, you \
                 get {hp} hit points back in place of the harm. Your wounds still close by \
                 themselves",
                link(Term::Status, &status.id, &status.name)
            )
        }
        VigourEffect::DeathDebt { percent } => format!(
            "whenever you would die, starved, drowned, or choked too, you rise at once with all your \
             hit points, and your maximum is {percent} % of what it was (rounded down) for good; \
             later gains count at that share too. Once your maximum is 1, you die. Other ways to \
             cheat death are used up first"
        ),
        VigourEffect::StarvingHeals => {
            "hit points come back while you are Starving too (at your usual pace)".to_string()
        }
        VigourEffect::Vigour {
            per_level,
            at_least,
            cooldown,
        } => format!(
            "active (the time of a wait): {per_level} hit point per level back at once, at \
             least {at_least}; then {} (no Vigour while it lasts)",
            status(&cooldown)
        ),
        VigourEffect::StatusEases { status: id, value } => {
            format!("{} eases {value} % faster", status(&id))
        }
        VigourEffect::StatusLasts { status: id, value } => {
            format!("{} lasts {value} % longer", status(&id))
        }
        VigourEffect::NoPenalty { status: id } => {
            format!("{} never lowers your scores", status(&id))
        }
        VigourEffect::Clotting => {
            "a big hit wounds you no more; a confirmed critical one degree less".to_string()
        }
        VigourEffect::PenaltyPercent { value } => format!(
            "what statuses take off your scores {} (each, rounded toward 0)",
            percent(value)
        ),
        VigourEffect::DiseaseChecks { value } => {
            format!("disease checks (catching, progressions) {}", signed(value))
        }
        VigourEffect::DrainChecks { value } => {
            format!("checks against a drain {}", signed(value))
        }
        VigourEffect::Checks { stat, value } => {
            format!("every {} check {}", stat_name(stat), signed(value))
        }
        VigourEffect::DiseaseIntervalPercent { value } => format!(
            "a disease's progressions come {} further apart",
            percent(value)
        ),
        VigourEffect::DiseaseRecovery { value } => format!(
            "a disease goes after {value} fewer checks won in a row (at least 1; never \
             one that does not recover)"
        ),
        VigourEffect::Reprieve {
            status: id,
            stat,
            by,
            ..
        } => {
            let stat = stat.map_or_else(String::new, |s| {
                format!(", and {} {} for good", stat_name(s), signed(by))
            });
            format!(
                "once in a life, what would kill you (not starving or choking) leaves you at 1 hit \
                 point, {}{stat}",
                status(&id)
            )
        }
    }
}
