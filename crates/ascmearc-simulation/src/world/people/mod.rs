//! People: talk, quests, shops, guilds (docs/dev/creatures.md, items.md, character.md).

pub(in crate::world) mod barter;
mod errand;
pub(in crate::world) mod escort;
pub(in crate::world) mod escort_waits;
pub(in crate::world) mod goods;
mod goodwill;
pub(in crate::world) mod guild;
pub(in crate::world) mod keeper;
mod lure;
mod provoke;
pub(in crate::world) mod quarrel;
pub(in crate::world) mod quest;
mod quest_done;
mod quest_roll;
mod restock;
pub(in crate::world) mod rumour;
pub(in crate::world) mod season;
mod service;
pub(in crate::world) mod shop;
pub(in crate::world) mod shoplift;
pub(in crate::world) mod talk;
pub(in crate::world) mod town_outrage;
pub(in crate::world) mod wares;
cfg_if! {
    if #[cfg(test)] {
        mod barter_tests;
        mod errand_tests;
        mod escort_tests;
        mod goods_tests;
        mod goodwill_tests;
        mod guild_tests;
        mod guild_wanted_tests;
        mod identify_service_tests;
        mod keeper_tests;
        mod magic_price_tests;
        mod outlaw_tests;
        mod provoke_tests;
        mod quarrel_tests;
        mod quest_protected_tests;
        mod quest_roll_tests;
        mod quest_tests;
        mod restock_tests;
        mod rumour_tests;
        mod season_tests;
        mod service_haggle_tests;
        mod service_tests;
        mod shop_tests;
        mod shoplift_tests;
        pub(in crate::world) mod slain;
        mod talk_tests;
        mod train_service_tests;
        mod wares_tests;
    }
}
