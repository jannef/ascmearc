
use crate::content::*;
use crate::test_support::CONTENT;
use std::collections::{BTreeMap, BTreeSet};
#[test]
fn zz_probe() {
    let c = &CONTENT;
    for (branch, level, floors) in [("hellegeat@7", 60u8, 5u32), ("meynbew", 30, 4)] {
        for d in 1..=floors {
            let id = format!("{branch}:{d}");
            let (rule, depth, s) = c.spawning(&id).unwrap();
            let odds = c.draw_odds_at(&id).unwrap();
            let danger = rule.at(depth, level);
            let own = c.draw_candidates(&s.population, &BTreeSet::new(), &odds);
            let gen_ = c.draw_candidates(&s.generic, &BTreeSet::new(), &odds);
            let mut n: BTreeMap<String, u32> = BTreeMap::new();
            let mut rng = crate::rng::Rng::stream(1, "zz");
            for _ in 0..100_000 {
                if let Some(k) = danger::draw(&mut rng, &own, &gen_, danger, &odds) {
                    let k = c.creature(k);
                    *n.entry(format!("{} {}", k.id, k.level)).or_default() += 1;
                }
            }
            let mut v: Vec<_> = n.into_iter().collect();
            v.sort_by_key(|x| std::cmp::Reverse(x.1));
            let v: Vec<String> = v.iter().filter(|x| x.1 >= 100).map(|(k, n)| format!("{k}: {:.1}%", *n as f32 / 1000.)).collect();
            println!("PROBE {id} L{level} danger {danger} | {}", v.join(", "));
            let (mut worth, mut items, mut rare, mut il) = (0u64, 0u64, 0u64, 0);
            for seed in 0..60 {
                let visit = crate::mapgen::Visit { player_level: level, ..Default::default() };
                let t = crate::mapgen::generate_for(c, ("ascmearc", seed), &id, None, &visit).unwrap();
                il = t.item_level;
                for st in t.objects.values().flatten() {
                    items += 1;
                    worth += st.value(c);
                    rare += u64::from(!matches!(st.true_rarity(), Rarity::Normal));
                }
            }
            println!("PROBE {id} item level {il}, floor items {:.1}, magic or better {:.1}, worth {} a floor", items as f32/60., rare as f32/60., worth/60);
        }
    }
}
