//! A shield's `bulk` (#2834, `docs/design/attack-speed.md` §8): every shield has one, 0 to 50,
//! and nothing else does.

#[test]
fn bulk_is_a_shields_alone_and_0_to_50() {
    let (shield, weapon) = ("bulk = 10\n", "attack_cost = 700\n");
    crate::test_support::refused(&[
        (
            "objects",
            shield,
            "",
            "object `tower_shield`: a shield (`kind`) needs its `bulk`",
        ),
        (
            "objects",
            weapon,
            "attack_cost = 700\nbulk = 1\n",
            "object `dagger`: `bulk` is for shields",
        ),
        (
            "objects",
            shield,
            "bulk = 51\n",
            "object `tower_shield`: `bulk = 51` must be 0 to 50",
        ),
    ]);
}
