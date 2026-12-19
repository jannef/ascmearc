//! Temporary (#3651): what the old readers say of every built-in creature type, in the words of
//! the traits that replace them, held to a baseline the migration to traits must not move.
//! Deleted with the old readers.

use crate::content::{Content, CreatureId, Invisible};

fn table(content: &Content) -> String {
    let mut out = String::new();
    for (i, def) in content.creature_defs().iter().enumerate() {
        let id = CreatureId(i as u16);
        let tagged = |t: &str| content.has_tag(id, t);
        let at_home = content.webs().is_some_and(|w| w.at_home.iter().any(|t| tagged(t)));
        let ghost = def.incorporeal.is_some();
        let mut words: Vec<&str> = def.tags.iter().map(String::as_str).collect();
        for (word, holds) in [
            ("airborne", def.flies),
            ("aquatic", def.swims),
            ("rooted", def.rooted),
            ("shadowy", def.shadowy),
            ("lurker", def.lurks),
            ("scent-hunter", def.hunts),
            ("opens-doors", def.opens_doors),
            ("incorporeal", ghost),
            ("weightless", def.flies || ghost),
            ("web-proof", def.flies || ghost || at_home),
            ("no-vitals", !content.has_vitals(id)),
            ("mindless", !content.has_mind(id)),
            ("eyeless", !content.has_eyes(id)),
            ("invisible", def.invisible == Some(Invisible::Innate)),
            ("tameable", def.tameable),
            ("no-corpse", !def.corpse),
            ("everlasting", def.everlasting),
            ("unholy", content.unholy(id)),
            (
                "lifeless",
                def.animated.is_some() || ["undead", "construct", "elemental"].iter().any(|t| tagged(t)),
            ),
        ] {
            if holds {
                words.push(word);
            }
        }
        words.sort_unstable();
        words.dedup();
        let wall = def.incorporeal.map_or(0, |i| i.wall_defence);
        let fades = matches!(def.invisible, Some(Invisible::Fades(_)));
        out += &format!("{}: {} wall={wall} fades={fades}\n", def.id, words.join(" "));
    }
    out
}

#[test]
fn the_readers_agree_with_the_baseline() {
    let table = table(&crate::test_support::builtin());
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/src/content/agreement.txt");
    if std::env::var_os("AGREEMENT_WRITE").is_some() {
        std::fs::write(path, &table).expect("written");
    }
    assert!(table == include_str!("agreement.txt"), "the readers moved: diff {path}");
}
