//! Temporary (#3651): what the old readers said of every built-in creature type, in the words of
//! the traits that replace them, held to the baseline they wrote. Deleted with this PR.

use crate::content::Content;

fn table(content: &Content) -> String {
    let mut out = String::new();
    for def in content.creature_defs() {
        let mut words: Vec<&str> = def.traits.iter().map(|t| content.trait_name(t)).collect();
        words.sort_unstable();
        let (wall, fades) = (def.wall_defence, def.fades.is_some());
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
