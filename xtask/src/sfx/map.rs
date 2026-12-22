//! `cargo xtask sfx --map`: the event map as the game loads it (docs/design/audio.md §5.1):
//! each trigger's rules, and what of each trigger no rule answers, so that the sound PRs can
//! see what is left. Writes nothing.
//!
//! "Not answered" is read off a trigger's main selector (an act, a strike, an effect, a trap, a
//! status, a heard sound's kind): a value is answered when some rule of the trigger names it or leaves the selector
//! out. A rule's other selectors may still narrow it (a spell's `phase`): the rules above say so.

use ascmearc_core::content::Content;
use ascmearc_core::noise::SoundKind;
use ascmearc_sfx::files::{Key, Rule, SoundMap, Trigger};

/// The selector a trigger's coverage is read by, and every value it can take in `content`.
fn domain(trigger: Trigger, content: &Content) -> Option<(Key, Vec<String>)> {
    let owned = |words: &[&str]| words.iter().map(|w| w.to_string()).collect();
    let key = match trigger {
        Trigger::Ui => Key::UiAct,
        Trigger::Step | Trigger::Death => Key::Who,
        Trigger::Door => Key::DoorAct,
        Trigger::Break => Key::What,
        Trigger::Attack => Key::Strike,
        Trigger::Spell => Key::Effect,
        Trigger::Trap => Key::Trap,
        Trigger::Status => Key::Status,
        Trigger::Heard => Key::Heard,
        Trigger::Launch | Trigger::Level | Trigger::Fall | Trigger::Message => return None,
    };
    let values = match key {
        Key::Effect => content.effects().iter().map(|e| e.id.clone()).collect(),
        Key::Trap => content.trap_defs().iter().map(|t| t.id.clone()).collect(),
        Key::Status => content.status_ids().map(|(_, s)| s.id.clone()).collect(),
        Key::Heard => owned(&SoundKind::NAMES),
        _ => owned(key.words()?),
    };
    Some((key, values))
}

/// A rule in a line: its selectors, then its sounds.
fn line(rule: &Rule) -> String {
    let selectors: Vec<String> = (rule.selectors.iter())
        .map(|s| format!("{} = {}", s.key.name(), s.names.join("|")))
        .collect();
    let plays: Vec<String> = (rule.plays.iter())
        .map(|e| {
            let mut play = e.sound.clone();
            if e.gain != 0.0 {
                play += &format!(" {:+} dB", e.gain);
            }
            if e.delay != 0.0 {
                play += &format!(" +{} s", e.delay);
            }
            if e.delay_per_cell != 0.0 {
                play += &format!(" +{} s a cell", e.delay_per_cell);
            }
            play
        })
        .collect();
    let when = if selectors.is_empty() {
        "always".to_string()
    } else {
        selectors.join(", ")
    };
    format!("{when} -> {}", plays.join(", "))
}

/// The report of `map`, over what `content` has.
pub fn report(content: &Content, map: &SoundMap) -> String {
    let mut out = format!(
        "sfx map: {} rules (data/sounds/map.toml)\n",
        map.rules().len()
    );
    for &trigger in Trigger::ALL {
        let rules: Vec<&Rule> = (map.rules().iter())
            .filter(|r| r.trigger == trigger)
            .collect();
        out += &format!("{}\n", trigger.name());
        if rules.is_empty() {
            out += "    silent: no rule\n";
            continue;
        }
        for rule in &rules {
            out += &format!("    {}\n", line(rule));
        }
        let Some((key, values)) = domain(trigger, content) else {
            continue;
        };
        let answered = |value: &String| {
            rules.iter().any(|rule| {
                (rule.selectors.iter().find(|s| s.key == key))
                    .is_none_or(|s| s.names.contains(value))
            })
        };
        let silent: Vec<&str> = (values.iter())
            .filter(|v| !answered(v))
            .map(String::as_str)
            .collect();
        if !silent.is_empty() {
            out += &format!(
                "    no rule for {} of {}: {}\n",
                key.name(),
                values.len(),
                silent.join(", ")
            );
        }
    }
    out
}

pub fn run() -> Result<(), String> {
    let content = ascmearc_assets::content().map_err(|e| e.to_string())?;
    print!("{}", report(&content, super::shipped()?.map()));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_report_lists_the_rules_and_what_no_rule_answers() {
        let content = ascmearc_assets::content().expect("the game's content loads");
        let sounds = crate::sfx::shipped().expect("the sounds load");
        let report = report(&content, sounds.map());
        assert!(report.contains("    act = volume -> beep\n"), "{report}");
        assert!(
            report.contains("    who = player -> step -6 dB\n"),
            "{report}"
        );
        assert!(
            report.contains("    no rule for act of 6: choose, back, open, more\n"),
            "{report}"
        );
        assert!(
            report.contains("level\n    always -> descend\n"),
            "{report}"
        );
        assert!(report.contains("fall\n    silent: no rule\n"), "{report}");
        // The spells: those with a rule are not listed as left.
        let spells = report
            .lines()
            .find(|l| l.contains("no rule for effect"))
            .unwrap();
        assert!(
            !spells.contains("fireball") && spells.contains("spark"),
            "{spells}"
        );
    }
}
