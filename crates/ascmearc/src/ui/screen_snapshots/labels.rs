//! The labels unknown types show in a case, pinned (#3177): the run's own draw
//! (`ascmearc_core::scroll_label`) takes every labelled type from one stream in object id order,
//! so a scroll, wand, rod, or potion added anywhere renamed the unknown items of cases that never
//! show it. Here each type draws its label from a stream of its own, named by its object id, from
//! its kind's syllables or words; a label another type of its kind took first (in object id
//! order) is drawn again. A new type so renames nothing of another kind, and of its own kind
//! only a type whose label it took (then the one whose label that one took, and so on).

use super::*;
use ascmearc_core::content::{ObjectId, ScrollLabelDef};
use ascmearc_core::rng::Rng;
use std::collections::{BTreeMap, BTreeSet};

/// Gives every type `world` labels now (every unknown labelled type) its pinned label.
pub(super) fn pin(world: &mut World, content: &Content) {
    let lore = world.lore();
    let mut types: Vec<ObjectId> = (0..content.object_defs().len())
        .map(|o| ObjectId(o as u16))
        .filter(|&o| lore.label(o).is_some())
        .collect();
    types.sort_by(|a, b| content.object(*a).id.cmp(&content.object(*b).id));
    let mut used = BTreeSet::new();
    let mut labels = BTreeMap::new();
    for object in types {
        let (kind, def) = kind(content, object);
        let id = &content.object(object).id;
        let mut rng = Rng::stream(0, &format!("snapshot label {id}"));
        let label = (0..)
            .map(|attempt| draw(&mut rng, def, attempt))
            .find(|label| !used.contains(&(kind, label.clone())))
            .expect("a label");
        used.insert((kind, label.clone()));
        labels.insert(object, label);
    }
    world.pin_labels(labels);
}

/// The kind of label `object` shows and how its labels are made, as the run's names choose it
/// (`Lore::label_kind`).
fn kind(content: &Content, object: ObjectId) -> (&'static str, &ScrollLabelDef) {
    let def = content.object(object);
    let (kind, labels) = if def.wand.is_some() {
        ("wand", content.wand_labels())
    } else if def.rod.is_some() {
        ("rod", content.rod_labels())
    } else if def.drink.is_some() {
        ("potion", content.potion_labels())
    } else {
        ("scroll", content.scroll_labels())
    };
    (kind, labels.expect("a labelled type's labels"))
}

/// One label drawn as `def` makes them; after 100 draws a number tells it apart, as in the run.
fn draw(rng: &mut Rng, def: &ScrollLabelDef, attempt: u32) -> String {
    let [least, most] = def.syllables;
    let n = rng.range(i32::from(least), i32::from(most));
    let label: String = (0..n)
        .filter_map(|_| rng.pick(&def.parts).cloned())
        .collect();
    if attempt >= 100 {
        format!("{label}{attempt}")
    } else {
        label
    }
}

/// A readable type, named to come first in object id order: the type a PR adds.
const NEW_SCROLL: &str = r##"
[[object]]
id = "aaa_new_scroll"
name = "new scroll"
plural = "new scrolls"
glyph = "?"
fg = "#a8d070"
class = "scrolls"
materials = ["paper"]
weight = 50
value = 100
stackable = true
level = 3
frequency = 0

[object.read]
kind = "spell"
spell = "acid_arrow"
"##;

/// A scroll type added to the content renames none of the unknown potions a case shows (the
/// lines that name them: what else the case shows may still move with the content).
#[test]
fn a_new_scroll_renames_no_unknown_potion() {
    let case = &items::cases::ALL
        .iter()
        .find(|c| c.name == "consume-list")
        .expect("the case");
    let mut files = ascmearc_assets::files();
    files.insert("data/objects/aaa_new_scroll.toml", NEW_SCROLL);
    let added = Arc::new(Content::load(&files).expect("the new scroll loads"));
    let potions = |content: Arc<Content>| -> Vec<String> {
        let shown = render(case, &mut start(case, content));
        (shown.lines().filter(|l| l.contains("potion")))
            .map(String::from)
            .collect()
    };
    let before = potions(CONTENT.clone());
    assert_eq!(before.len(), 3, "the case shows three potions");
    assert_eq!(before, potions(added));
}
