//! What the craft talents do, in the wiki's words (`ascmearc_simulation::talent::CraftEffect`): one
//! arm a variant, beside the area's enum and sum in `ascmearc-simulation/src/talent/craft.rs`.

use crate::wiki::util::signed;
use ascmearc_simulation::content::Content;
use ascmearc_simulation::talent::CraftEffect;

/// What `effect` does, as the talents' tables say it.
pub(super) fn text(content: &Content, effect: &CraftEffect) -> String {
    match effect.clone() {
        CraftEffect::Fletcher {
            check,
            count_times,
            time_percent,
        } => format!(
            "[fletching](skill-uses.md#fletching) takes {time_percent} % of its time, +{check} on its \
             check, {count_times} times the arrows or bolts after the check, and they are plain \
             at any Woodcraft"
        ),
        CraftEffect::Trade { skill, dice, .. } => {
            let skill = content.skill(skill.id());
            format!(
                "at creation, [{}](skills.md#skill-{}) trained at {dice}, \
                 and the [tools of the trade](talents-origins.md#crafts-a-craftspersons-trades); an \
                 [affinity](skills.md#affinity) of {} with it",
                skill.name,
                skill.id.replace('_', "-"),
                signed(content.skill_rolls().trade)
            )
        }
        CraftEffect::WasteNot { salvage, failed } => format!(
            "[salvage](salvage.md) gives back {salvage}% of each material's weight \
             (everyone else: {}%), and a [failed recipe](crafting.md#how-well-it-comes-out) gives back \
             {failed}% of its stock and inputs (everyone else: {}%; a failed brew is still spent \
             on its murky draught)",
            content.salvage().percent,
            content.recipes().settings().yield_percent
        ),
        CraftEffect::TemperSafe => "a failed [Temper](altars-forges-springs.md#forges) or \
             [Whittle](skill-uses.md#whittling) damages nothing: the item stays as it was, though \
             the attempt still counts toward the next one's difficulty"
            .to_string(),
        CraftEffect::MakersMark { worth_percent } => format!(
            "the arms, armour, and jewellery you [make](crafting.md#the-recipes) bear your \
             mark, whatever their grade: each is worth {worth_percent}% more (and \
             [your patron](patron.md) pays for that worth), and it holds one \
             [enchantment](magic-items.md#capacity) more"
        ),
        CraftEffect::CraftTimePercent { value } => format!(
            "every craft takes {value}% of its time: [recipes](crafting.md#the-recipes) \
             (after [Fletcher](class-ranger.md#talent-fletcher)'s share), \
             [Temper](altars-forges-springs.md#forges), [Whittle](skill-uses.md#whittling), \
             [cutting and setting gems](gem-cutting.md), [salvage](salvage.md), \
             [mending in the field](crafting.md#mending-in-the-field), the [field \
             forge](altars-forges-springs.md#the-makeshift-anvil), and [rigging a \
             trap](traps.md#rigging-traps)"
        ),
        CraftEffect::GradeEase { value } => format!(
            "{} to the margin of a made check as its [grade](crafting.md#how-well-it-comes-out) \
             or a [gem's cut](gem-cutting.md) is read: every grade and every cut comes {value} \
             sooner; whether the work is made is unchanged",
            signed(value)
        ),
    }
}
