//! Pieces of a material, and breaking an item into the parts it is made of.
//!
//! A **piece** is the one generic object [`ID`] (`data/objects/piece.toml`), made of whatever
//! material its main part carries, as the loose gem is made of its gem. It is the material stock
//! salvage gives and recipes take: 500 g of steel, named by its
//! group's form word in `data/stock.toml` ("a steel ingot", "3 hardwood billets", "a bolt of
//! wool"; [`names`]), "a piece of glass" for a group without one. Its material colours it, weighs
//! it (its `weight` % of the object's steel), and prices it (its `value` %), all through the
//! existing variant machinery ([`crate::variant`], [`crate::content::ObjectDef::value_with`]);
//! pieces of one material stack. A piece of steel, the object's own material, carries no part of
//! its own. How many pieces some grams of a material make is [`count_for`].
//!
//! [`break_up`] is what an item falls to when it breaks (an animated thing's broken component,
//! `world/creatures/animated.rs`; later sundering and fire): for each of its resolved parts, in part order,
//! a gem gives its loose gem, a material with a group pieces of it by weight, and a material
//! without one (paper, wax, flesh) nothing. Its magic is lost. No draws.

use crate::content::{Content, MaterialId, ObjectDef, Part};
use crate::item_parts::ItemPart;
use crate::lang::{Arg, Modifier, Msg, Phrase, Word};
use crate::msg;
use crate::object::Stack;

/// The piece object's id.
pub const ID: &str = "piece";

/// What a piece of `material` is called, singular and plural, without an article or a count: by
/// its form word in `stock.toml`, its own or its group's ("steel ingot"/"steel ingots", "fur
/// pelt", "lump of amber"/"lumps of amber"), else the object's own ("piece of glass"/"pieces of
/// glass").
pub fn names(content: &Content, def: &ObjectDef, material: MaterialId) -> (String, String) {
    let one = name_phrase(content, def, material);
    (
        content.english_of(&one, "bare"),
        content.english_of(&one.count(2), "bare"),
    )
}

/// [`names`] as a phrase: the form word with the material before it or after it ("of"), else
/// the object with the material after it.
pub fn name_phrase(content: &Content, def: &ObjectDef, material: MaterialId) -> Phrase {
    let m = &content.material(material).id;
    let of_material = Word::id(format!("material:{m}"));
    match content.stock().form_of(content, material) {
        Some((_, _, of)) => {
            let form = Phrase::id(format!("stock:{m}"));
            form.with(match of {
                false => Modifier::Material(of_material),
                true => Modifier::Of(of_material),
            })
        }
        None => Phrase::id(format!("object:{}", def.id)).with(Modifier::Of(of_material)),
    }
}

/// `count` pieces of any one of `materials`, all of one group, as a recipe that takes any of them
/// says it, said `counted`. The whole group is its form word alone, for the stack spent
/// may be of any of it ("an ingot"/"3 ingots"; "a block of stone", by the group
/// (`material_group:<group>`), where the material comes after the word; "a hide or pelt" where
/// its materials' words differ); some of it names them ("an iron or brass ingot", "a block of
/// flint or obsidian", "a leather hide or fur pelt"); one is [`name_phrase`]. Several kinds are
/// said with "or" (`crafting.stock_any_*`, `crafting.stock_some_*`). `None` for none.
pub fn any_arg(
    content: &Content,
    def: &ObjectDef,
    materials: &[MaterialId],
    count: u32,
) -> Option<Arg> {
    let (&first, rest) = materials.split_first()?;
    if rest.is_empty() {
        return Some(name_phrase(content, def, first).count(count).into());
    }
    let group = content.material(first).group.as_deref();
    let whole = (content.materials().iter().enumerate())
        .filter(|(_, m)| m.group.as_deref() == group)
        .all(|(i, _)| materials.iter().any(|m| usize::from(m.0) == i));
    let forms: Option<Vec<(&str, &str, bool)>> = (materials.iter())
        .map(|&m| content.stock().form_of(content, m))
        .collect();
    let stock = |m: MaterialId| Phrase::id(format!("stock:{}", content.material(m).id));
    let kinds: Vec<Phrase> = match (forms, group) {
        // The whole group: its form words, without a material.
        (Some(forms), Some(group)) if whole => {
            let mut seen = Vec::new();
            let mut kinds = Vec::new();
            for (&m, form) in materials.iter().zip(forms) {
                if seen.contains(&form) {
                    continue;
                }
                seen.push(form);
                kinds.push(match form.2 {
                    true => {
                        stock(m).with(Modifier::Of(Word::id(format!("material_group:{group}"))))
                    }
                    false => stock(m),
                });
            }
            kinds
        }
        // Some of it, all under one word: the materials named before or after it.
        (Some(forms), _) if forms.iter().all(|f| *f == forms[0]) => {
            let (_, _, of) = forms[0];
            return Some(some_under_one(content, materials, stock(first), of, count));
        }
        // Else each material by its own name.
        _ => (materials.iter())
            .map(|&m| name_phrase(content, def, m))
            .collect(),
    };
    Some(any_of(kinds, count))
}

/// `kinds`, `count` of any one of them, said with "or": one kind counted, else
/// `crafting.stock_any_one` ("a hide or pelt"), `stock_any_many` ("3 hides or pelts").
fn any_of(kinds: Vec<Phrase>, count: u32) -> Arg {
    let mut kinds = kinds.into_iter();
    let Some(first) = kinds.next() else {
        return Arg::empty();
    };
    let rest: Vec<Phrase> = kinds.collect();
    if rest.is_empty() {
        return first.count(count).into();
    }
    let msg = match count {
        1 => Msg::new(msg::crafting::STOCK_ANY_ONE)
            .role("first", first)
            .role("rest", or_joined(rest.into_iter().map(Arg::from).collect())),
        n => {
            let all = std::iter::once(first).chain(rest);
            Msg::new(msg::crafting::STOCK_ANY_MANY)
                .role("n", i64::from(n))
                .role("kinds", or_joined(all.map(|k| k.count(n).into()).collect()))
        }
    };
    msg.into()
}

/// `count` pieces of any one of `materials` under one form word, `form` (`stock:<material>`),
/// the materials named before it ("an iron or brass ingot") or, with `of`, after it ("a block of
/// flint or obsidian"): `crafting.stock_some_*`.
fn some_under_one(
    content: &Content,
    materials: &[MaterialId],
    form: Phrase,
    of: bool,
    count: u32,
) -> Arg {
    let mut named: Vec<Phrase> = Vec::new();
    for &m in materials {
        let phrase = Phrase::id(format!("material:{}", content.material(m).id));
        if !named.contains(&phrase) {
            named.push(phrase);
        }
    }
    let all = || or_joined(named.iter().cloned().map(Arg::from).collect());
    let msg = match (of, count) {
        (false, 1) => Msg::new(msg::crafting::STOCK_SOME_ONE)
            .role("first", named[0].clone())
            .role(
                "rest",
                or_joined(named[1..].iter().cloned().map(Arg::from).collect()),
            ),
        (false, n) => Msg::new(msg::crafting::STOCK_SOME_MANY)
            .role("n", i64::from(n))
            .role("materials", all()),
        (true, 1) => Msg::new(msg::crafting::STOCK_SOME_OF_ONE).role("materials", all()),
        (true, n) => Msg::new(msg::crafting::STOCK_SOME_OF_MANY)
            .role("n", i64::from(n))
            .role("materials", all()),
    };
    msg.role("form", form.count(count)).into()
}

/// `items` said with "or", a nested `describe.or_joined` for each but the last.
fn or_joined(items: Vec<Arg>) -> Arg {
    let mut items = items.into_iter().rev();
    let last = items.next().unwrap_or_else(Arg::empty);
    items.fold(last, |rest, first| {
        Msg::new(msg::describe::OR_JOINED)
            .role("first", first)
            .role("rest", rest)
            .into()
    })
}

/// How many pieces of `material` `grams` of it make: `max(1, round(grams / one piece's
/// grams))`, the rule salvage and recipes share, one piece's grams being 500 × its `weight` % ×
/// its group's `unit` ([`unit()`]); `None` for a material no piece is made of.
pub fn count_for(content: &Content, grams: u64, material: MaterialId) -> Option<u32> {
    count_of_share(content, grams, 100, material)
}

/// [`count_for`] of `percent` % of `grams`, rounded once.
fn count_of_share(
    content: &Content,
    grams: u64,
    percent: u64,
    material: MaterialId,
) -> Option<u32> {
    let one = one_piece(content, material)?;
    let n = (grams * percent + one * 50) / (one * 100);
    Some(u32::try_from(n.max(1)).unwrap_or(u32::MAX))
}

/// How many pieces' worth one of `stack` is: its material's group's `unit` in `stock.toml` for
/// a piece (a leather hide is eight, [`crate::content::Stock::unit_of`]), 1 for anything else.
/// [`Stack::weight`] and [`Stack::value`] multiply by it.
pub fn unit(content: &Content, def: &ObjectDef, stack: &Stack) -> u32 {
    if def.id != ID {
        return 1;
    }
    let material = stack
        .parts(content)
        .first()
        .map_or(def.material(), |p| p.material);
    content.stock().unit_of(content, material)
}

/// `count` pieces of `material`; `None` without the piece object or for a material it cannot be
/// made of (one without a group).
pub fn make(content: &Content, material: MaterialId, count: u32) -> Option<Stack> {
    let piece = content.object_id(ID)?;
    let def = content.object(piece);
    if !def.made_of(0).contains(&material) && def.material() != material {
        return None;
    }
    let stack = Stack::new(piece, count);
    Some(if def.material() == material {
        stack
    } else {
        stack.with_parts(vec![ItemPart::material(content, None, material)])
    })
}

/// What a part `made` of an item of `def` (in place of its base part `base`) weighs, in grams:
/// its share of the item's weight, scaled by its material over the base part's as
/// [`crate::variant::weight`] scales it (jewellery and scrap are not).
fn grams(def: &ObjectDef, base: &Part, made: &Part, content: &Content) -> u64 {
    let share = u64::from(def.weight) * u64::from(base.share);
    if def.is_jewellery() || crate::scrap::is(def) || base.material == made.material {
        return share / 100;
    }
    let weight = |m: MaterialId| u64::from(content.material(m).weight).max(1);
    share * weight(made.material) / weight(base.material) / 100
}

/// What `stack` breaks into (the module docs): a loose gem for each gem part (its size and cut,
/// a base item's gem the plain cut), one stack of pieces for each grouped material among its
/// parts, `max(1, round(grams × percent / 100 / one piece's grams))` of them (its parts of that
/// material summed, the whole stack's), nothing for the rest. In part order; no magic.
pub fn break_up(stack: &Stack, content: &Content, percent: u8) -> Vec<Stack> {
    (falls(stack, content).into_iter())
        .filter_map(|fall| match fall {
            Fall::Gem(gem) => Some(gem),
            Fall::Pieces(material, grams) => {
                let n = count_of_share(content, grams, u64::from(percent), material)?;
                make(content, material, n)
            }
        })
        .collect()
}

/// What salvage gives for `stack` (`world/crafting/salvage.rs`): as [`break_up`], but a
/// material gives no more pieces than its grams hold whole, `min(round(grams × percent / 100 /
/// one piece's grams), floor(grams / one piece's grams))`, and where that is none, its grams as
/// scrap, a gram each ([`crate::scrap`]). So what is saved never outweighs what is taken apart.
pub fn salvage(stack: &Stack, content: &Content, percent: u8) -> Vec<Stack> {
    (falls(stack, content).into_iter())
        .filter_map(|fall| match fall {
            Fall::Gem(gem) => Some(gem),
            Fall::Pieces(material, grams) => {
                let one = one_piece(content, material)?;
                let share = (grams * u64::from(percent) + one * 50) / (one * 100);
                match share.min(grams / one) {
                    0 => crate::scrap::make(content, material, grams),
                    n => make(content, material, u32::try_from(n).unwrap_or(u32::MAX)),
                }
            }
        })
        .collect()
}

/// How many of `stack`'s items salvage takes at once, with the material that decides it.
/// One of anything not stackable (what makes no piece comes out as scrap, [`salvage`]). Of a
/// stackable thing, the fewest whose [`salvage`] at `percent` makes a piece of stock, by the
/// material needing the fewest (a gem's own: one item always gives its gem): for a material of
/// `g` grams an item and pieces of `p` grams, `max(ceil(p / g), ceil(50 × p / (g × percent)))`,
/// so a copper coin's 8 g against a copper ingot's 570 g is 72 coins, and 500 steel scraps make
/// a steel ingot. A magic stack goes whole, as it holds one magic. `None` when nothing comes of
/// any number of them (no gem, no grouped material with weight). Whatever `stack.count` is: the
/// caller compares.
pub fn salvage_batch(stack: &Stack, content: &Content, percent: u8) -> Option<(u32, MaterialId)> {
    if stack.magic().is_some() {
        return Some((stack.count, stack.parts(content).first()?.material));
    }
    let one = stack.single();
    if !content.object(stack.object).stackable {
        let first = salvage(&one, content, percent).into_iter().next()?;
        return Some((1, first.parts(content).first()?.material));
    }
    let percent = u64::from(percent.max(1));
    (falls(&one, content).into_iter())
        .filter_map(|fall| match fall {
            Fall::Gem(gem) => Some((1, gem.parts(content).first()?.material)),
            Fall::Pieces(material, grams) if grams > 0 => {
                let p = one_piece(content, material)?;
                let n = p.div_ceil(grams).max((50 * p).div_ceil(grams * percent));
                Some((u32::try_from(n).unwrap_or(u32::MAX), material))
            }
            Fall::Pieces(..) => None,
        })
        .min_by_key(|&(n, _)| n)
}

/// One piece of `material`'s grams (at least 1); `None` for a material no piece is made of.
fn one_piece(content: &Content, material: MaterialId) -> Option<u64> {
    Some(make(content, material, 1)?.weight(content).max(1))
}

/// What `stack`'s parts fall as, before they are counted into pieces (the module docs): its
/// loose gems, and each grouped material with the grams of it in the whole stack. In part order.
fn falls(stack: &Stack, content: &Content) -> Vec<Fall> {
    let def = content.object(stack.object);
    let parts = stack.parts(content);
    let count = u64::from(stack.count);
    let mut falls: Vec<Fall> = Vec::new();
    for (i, made) in parts.iter().enumerate() {
        let material = content.material(made.material);
        if material.gem.is_some() {
            let gems = content.gems();
            let cutting = made.gem.unwrap_or(gems.plain());
            let part = ItemPart::gem(content, None, made.material, cutting);
            let gem = Stack::new(gems.object, stack.count).with_parts(vec![part]);
            match falls.iter_mut().find_map(|f| match f {
                Fall::Gem(g) if g.same_goods(&gem) => Some(g),
                _ => None,
            }) {
                Some(same) => same.count += gem.count,
                None => falls.push(Fall::Gem(gem)),
            }
            continue;
        }
        // A part the item has besides its base item's weighs nothing (only gems are added).
        let (Some(_), Some(base)) = (&material.group, def.parts.get(i)) else {
            continue;
        };
        let grams = grams(def, base, made, content) * count;
        match falls.iter_mut().find_map(|f| match f {
            Fall::Pieces(m, sum) if *m == made.material => Some(sum),
            _ => None,
        }) {
            Some(sum) => *sum += grams,
            None => falls.push(Fall::Pieces(made.material, grams)),
        }
    }
    falls
}

/// What one part of a broken item falls as.
enum Fall {
    /// A loose gem.
    Gem(Stack),
    /// Pieces of a material, by the grams of it.
    Pieces(MaterialId, u64),
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::Cutting;
    use crate::object::add_to_inventory;
    use crate::test_support::{builtin as content, scene};

    fn material(content: &Content, id: &str) -> MaterialId {
        content.material_id(id).unwrap_or_else(|| panic!("{id}"))
    }

    fn pieces(content: &Content, of: &str, count: u32) -> Stack {
        make(content, material(content, of), count).expect("a piece")
    }

    /// The content with materials of its own: pale, dark, and thick of the group `soft`, a skin
    /// to four pieces' worth (thick's own word is fell); grit and slate of `hard`, in blocks
    /// "of"; loose of a group without a row. Each weighs half of steel and is worth three
    /// times it. A tool is 4 kg, six parts in ten steel and the rest pale.
    fn stocked() -> std::sync::Arc<Content> {
        let made = [
            ("pale", "soft"),
            ("dark", "soft"),
            ("thick", "soft"),
            ("grit", "hard"),
            ("slate", "hard"),
            ("flake", "hard"),
            ("loose", "rowless"),
        ];
        let materials: String = (made.iter())
            .map(|(id, group)| {
                format!(
                    "[[material]]\nid = \"{id}\"\nname = \"{id}\"\ngroup = \"{group}\"\n\
                     weight = 50\nvalue = 300\n"
                )
            })
            .collect();
        const STOCK: &str = "\n[[group]]\ngroup = \"soft\"\nname = \"skin\"\nplural = \"skins\"\nunit = 4\n\
             [[group]]\ngroup = \"hard\"\nname = \"block\"\nplural = \"blocks\"\nof = true\n\
             [[material]]\nmaterial = \"thick\"\nname = \"fell\"\nplural = \"fells\"\n";
        const TOOL: &str = "[[object]]\nid = \"tool\"\nname = \"tool\"\nglyph = \"(\"\n\
             fg = \"#ffffff\"\nclass = \"materials\"\nweight = 4000\nvalue = 1\nmaterials = [\n\
             { part = \"blade\", of = \"steel\" }, { part = \"grip\", of = \"pale\", share = 40 }]\n";
        (scene("").file("data/materials/zz_stock.toml", &materials))
            .file("data/objects/zz_tool.toml", TOOL)
            .rewrite("stock", |text| text.to_string() + STOCK)
            .content()
    }

    /// What `stack` falls to, described: "2 pieces of tin", "a ruby".
    fn broken(content: &Content, stack: &Stack) -> Vec<String> {
        (break_up(stack, content, 50).iter())
            .map(|s| s.describe(content))
            .collect()
    }

    fn object(content: &Content, id: &str) -> Stack {
        Stack::one(content.object_id(id).unwrap_or_else(|| panic!("{id}")))
    }

    /// A recipe that takes any of a group says its form word alone; some of it, or one, names
    /// them.
    #[test]
    fn any_of_a_whole_group_is_its_form_word_and_some_of_it_names_them() {
        let content = stocked();
        let piece = content.object(content.object_id(ID).expect("piece"));
        for (ids, one, three) in [
            (
                &["pale", "dark", "thick"][..],
                "a skin or fell",
                "3 skins or fells",
            ),
            (
                &["pale", "dark"],
                "a pale or dark skin",
                "3 pale or dark skins",
            ),
            (
                &["pale", "thick"],
                "a pale skin or thick fell",
                "3 pale skins or thick fells",
            ),
            (
                &["grit", "slate"],
                "a block of grit or slate",
                "3 blocks of grit or slate",
            ),
            (
                &["grit", "slate", "flake"],
                "a block of hard",
                "3 blocks of hard",
            ),
            (&["thick"], "a thick fell", "3 thick fells"),
        ] {
            let of: Vec<MaterialId> = ids.iter().map(|id| material(&content, id)).collect();
            for (n, said) in [(1, one), (3, three)] {
                let what = any_arg(&content, piece, &of, n).expect("named");
                let msg = Msg::new(msg::crafting::WORK_COUNTED).role("what", what);
                assert_eq!(crate::messages::english_msg(&content, &msg), said);
            }
        }
        assert_eq!(any_arg(&content, piece, &[], 1), None);
    }

    /// By its material's form word, its weight and value a share of steel's 500 g and 1 coin,
    /// times its group's unit. Steel is the object's own material: no part of its own.
    #[test]
    fn a_piece_is_named_weighed_and_priced_by_its_material() {
        let content = stocked();
        for (id, one, three, weight, value) in [
            ("pale", "a pale skin", "3 pale skins", 1000, 12),
            ("thick", "a thick fell", "3 thick fells", 1000, 12),
            ("grit", "a block of grit", "3 blocks of grit", 250, 3),
            ("loose", "a piece of loose", "3 pieces of loose", 250, 3),
            ("steel", "a steel ingot", "3 steel ingots", 500, 1),
        ] {
            let piece = pieces(&content, id, 1);
            assert!(piece.is_valid_for(&content), "{id}");
            assert_eq!(piece.own_parts().is_none(), id == "steel", "{id}");
            assert_eq!(piece.describe(&content), one);
            assert_eq!(pieces(&content, id, 3).describe(&content), three);
            assert_eq!(
                (piece.weight(&content), piece.value(&content)),
                (weight, value),
                "{id}"
            );
            assert_eq!(pieces(&content, id, 3).weight(&content), 3 * weight, "{id}");
        }
        let gold = content.material(material(&content, "gold")).color;
        assert_eq!(Some(pieces(&content, "gold", 1).fg(&content)), gold);
        // Paper has no group: nothing is a piece of it. Anything not a piece is 1.
        assert!(make(&content, material(&content, "paper"), 1).is_none());
        let jerkin = object(&content, "leather_jerkin");
        assert_eq!(unit(&content, content.object(jerkin.object), &jerkin), 1);
    }

    #[test]
    fn pieces_of_one_material_stack() {
        let content = content();
        let mut pack = Vec::new();
        add_to_inventory(&mut pack, pieces(&content, "tin", 2), &content);
        add_to_inventory(&mut pack, pieces(&content, "steel", 1), &content);
        add_to_inventory(&mut pack, pieces(&content, "tin", 3), &content);
        add_to_inventory(&mut pack, pieces(&content, "steel", 1), &content);
        let counts: Vec<u32> = pack.iter().map(|s| s.count).collect();
        assert_eq!(counts, [5, 2], "tin together, steel together");
        assert!(pack[0].same_goods(&pieces(&content, "tin", 1)));
        assert!(!pack[0].same_goods(&pack[1]));
    }

    /// The nearest whole count of pieces, a skin of pale 1000 g; however little, one; nothing of
    /// a material no piece is made of.
    #[test]
    fn stock_is_counted_by_weight() {
        let content = stocked();
        for (grams, count) in [(1, 1), (1499, 1), (1500, 2), (2500, 3)] {
            let of = material(&content, "pale");
            assert_eq!(count_for(&content, grams, of), Some(count), "{grams} g");
        }
        assert_eq!(count_for(&content, 999, material(&content, "paper")), None);
    }

    #[test]
    fn a_tin_dagger_with_a_ruby_pommel_breaks_into_tin_and_its_ruby() {
        let content = content();
        let gems = content.gems();
        let cutting = Cutting {
            size: gems.size_id("large").expect("large"),
            cut: gems.cut_id("fine").expect("fine"),
        };
        let pommel = content.part_id("pommel").expect("pommel");
        let ruby = material(&content, "ruby");
        let dagger = object(&content, "dagger").with_parts(vec![
            ItemPart::material(&content, None, material(&content, "tin")),
            ItemPart::gem(&content, Some(pommel), ruby, cutting),
        ]);
        // 450 g of steel is 418 g of tin; half of it in ingots of 465 g: one at least.
        assert_eq!(
            broken(&content, &dagger),
            ["a tin ingot", "a large fine ruby"]
        );
        let fell = break_up(&dagger, &content, 50);
        assert_eq!(
            fell[1].gem(&content),
            Some((ruby, cutting)),
            "size and cut kept"
        );
        assert!(fell.iter().all(|s| s.is_valid_for(&content)));
    }

    /// The share asked of each part's grams in pieces, the whole stack's summed; a little gives
    /// one piece.
    #[test]
    fn an_item_breaks_into_its_materials_by_weight() {
        let content = stocked();
        for (count, percent, steel, pale) in [(1, 50, 2, 1), (3, 50, 7, 2), (1, 0, 1, 1)] {
            let mut tools = object(&content, "tool");
            tools.count = count;
            let fell = break_up(&tools, &content, percent);
            let fallen = [
                pieces(&content, "steel", steel),
                pieces(&content, "pale", pale),
            ];
            assert_eq!(fell, fallen, "{count} at {percent} %");
        }
    }

    #[test]
    fn paper_gives_nothing() {
        let content = content();
        // A book is paper with a leather trim: the leather only.
        assert_eq!(
            broken(&content, &object(&content, "book")),
            ["a leather hide"]
        );
        // A scroll is paper: nothing at all.
        assert!(broken(&content, &object(&content, "scroll_of_blessing")).is_empty());
    }
}
