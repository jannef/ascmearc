//! Game content: definitions, levels, scenarios, dungeon branches, and vaults loaded from TOML.
//!
//! Content is read from a [`ContentFiles`] set: the built-in set compiled into the binary (so every
//! build, including the web build, is self-contained) or a directory on disk for development.

mod access_character;
mod access_creatures;
mod access_items;
mod access_magic;
mod access_rules;
mod access_status;
mod access_world;
mod action;
mod affix;
mod affix_value;
mod air_glow;
mod alignment;
mod ally;
mod altar;
#[cfg(test)]
mod altar_tests;
mod anim;
pub mod animated;
#[cfg(test)]
mod animated_tests;
mod aura;
#[cfg(test)]
mod agreement_tests;
#[cfg(test)]
mod aura_roster_tests;
mod background;
mod blood;
mod breath;
mod burial;
#[cfg(test)]
mod burial_tests;
mod burst;
mod calendar;
mod campaign;
mod chest;
mod class;
mod companion;
mod craving;
mod creature;
mod creature_rarity;
mod creature_spells;
mod crystal;
mod damage_type;
pub mod danger;
pub mod data_line;
pub mod data_word;
mod death_scene;
mod decipher;
mod dialogue;
mod dialogue_line;
mod difficulty_curve;
mod disease;
pub mod dread;
#[cfg(test)]
mod dread_roster_tests;
mod drops;
#[cfg(test)]
mod drow_roster_tests;
#[cfg(test)]
mod duergar_roster_tests;
mod dummy;
mod dungeon;
mod effect;
mod encounter;
#[cfg(test)]
mod encounter_tests;
mod ending;
#[cfg(test)]
mod ending_tests;
mod english;
mod errand;
mod experience;
mod faction;
mod faith;
#[cfg(test)]
mod faith_tests;
mod familiar;
mod feint;
#[cfg(test)]
mod fey_roster_tests;
mod files;
mod fingerprint;
mod fire;
mod fire_look;
mod fletch;
mod flow;
mod foes;
mod folk;
mod forage;
#[cfg(test)]
mod forge_tests;
mod form;
#[cfg(test)]
mod form_tests;
#[cfg(test)]
mod gate_roster_tests;
mod gaze;
mod gear;
mod gear_condition;
#[cfg(test)]
mod gear_roll_tests;
mod gem;
mod generator;
pub mod grimoire;
mod guild;
#[cfg(test)]
mod hellegeat_tests;
mod herbs;
mod horoscope;
mod hunger;
mod intimidate;
mod invest;
mod item_class;
#[cfg(test)]
mod item_level_tests;
mod kit;
mod lands;
mod languages;
mod laws;
mod layer_boss;
mod learning;
pub mod leaving;
mod level;
mod lexicon;
mod light;
mod load_creatures;
mod load_items;
mod load_status;
mod load_world;
#[cfg(test)]
mod loader_check_tests;
mod loot_source;
mod magic_word;
mod magic_worth;
mod mark;
mod material;
mod mend;
pub mod mimic;
#[cfg(test)]
mod mimic_roster_tests;
mod mind_and_eyes;
mod mining;
mod miscast;
mod mods;
mod monster_pool;
pub mod music;
mod names;
mod oath;
mod object;
mod offer;
pub mod offering;
#[cfg(test)]
mod orc_roster_tests;
mod outcome;
mod overworld;
mod pace;
pub(crate) mod part;
mod particles;
mod patron;
mod piety;
mod pipe;
pub mod place_word;
mod plural;
#[cfg(test)]
mod population_tests;
mod potion;
mod prayer;
mod profane;
mod purse;
#[cfg(test)]
mod purse_tests;
mod quarrel;
#[cfg(test)]
mod quarrel_tests;
mod quest;
mod quest_roll;
mod race;
mod race_beasts;
mod rage;
mod ranged;
mod recipe;
#[cfg(test)]
mod recipe_tests;
#[cfg(test)]
mod register_tests;
pub mod required;
mod resource;
mod restock;
mod rig;
mod rod;
#[cfg(test)]
mod room_burden_tests;
mod room_cave;
#[cfg(test)]
mod room_collapse_tests;
mod room_effect;
mod room_haunt;
#[cfg(test)]
mod room_haunt_tests;
#[cfg(test)]
mod room_homes_tests;
mod room_lore;
#[cfg(test)]
mod room_lore_tests;
#[cfg(test)]
mod room_mirrors_tests;
mod room_shrine;
#[cfg(test)]
mod room_shrine_tests;
#[cfg(test)]
mod room_temperature_tests;
mod room_treasury;
#[cfg(test)]
mod room_treasury_tests;
#[cfg(test)]
mod room_warp_tests;
mod ruin;
mod salvage;
mod scenario;
mod scorch;
mod scroll;
mod scroll_label;
mod seal;
mod seal_reach;
mod seal_run;
#[cfg(test)]
mod seal_run_tests;
#[cfg(test)]
mod seal_tests;
mod search;
#[cfg(test)]
mod seasons_tests;
mod shape_light;
#[cfg(test)]
mod shield_bulk_tests;
mod shop;
mod size;
mod skill;
mod sky;
mod slot;
mod smite;
mod somatic;
mod song;
pub mod sound;
mod species;
#[cfg(test)]
mod species_tests;
mod spell;
mod spell_component;
mod spell_def;
mod spell_glow;
mod spell_ladder;
mod spell_mod;
mod spell_rank;
mod spell_type;
mod spin;
mod split;
mod stance;
pub mod starter;
mod stat_training;
mod status;
mod steal;
mod stipend;
mod stock;
mod summon;
#[cfg(test)]
mod summoner_roster_tests;
mod surprise;
mod sway;
mod swim;
mod tag;
mod talent;
mod temper;
mod template;
mod terrain;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod text_mod_tests;
mod theft;
mod throw;
mod title;
#[cfg(test)]
mod torch_placement_tests;
pub(crate) mod tower;
#[cfg(test)]
mod tower_tests;
mod town;
mod trap;
mod tuning;
mod unique;
mod unique_parley;
#[cfg(test)]
mod unique_values_tests;
mod unseen;
mod validate;
mod vault;
mod vault_turn;
mod vision;
mod walk;
pub use walk::is_content_file;
mod wand;
mod weapon_ability;
mod weapon_skill;
#[cfg(test)]
mod weapon_skill_speed_tests;
#[cfg(test)]
mod weapon_tier_tests;
mod weather;
mod webs;
mod world_data;
#[cfg(test)]
mod world_data_tests;

pub use action::{
    ActionCosts, ActionKind, BASE_TURN, COSTS, NORMAL_COST, Shields, WeaponTier, WeaponTiers, price,
};
pub use affix::{
    AffixDef, AffixKind, Affixes, Effect, Group, ItemKind, MAX_HINDRANCE, MAX_ITEM_LEVEL,
    MAX_SPEED, Rarity, Tier,
};
pub use air_glow::{AirGlow, TerrainAir};
pub use alignment::{AlignmentRules, BandDef, ByAlignment, Shifts};
pub use ally::AllyRules;
pub use altar::{
    Altar, AltarKind, AltarKindId, AltarWeights, Altars, Relation, pick_altar, table_total,
};
pub use anim::GlyphAnim;
pub use animated::{Animated, AnimatedDef, Body, ID_PREFIX, Line, Numbers, Ramp, SlotLine};
pub use aura::{Aura, CRY_TURN, Cry, TOUCH_SOURCE, touch_key};
pub use background::{
    AgeRange, Background, Chapter, ChapterWhen, DeedsWhen, Effect as StoryEffect,
    Line as StoryLine, Marks, Points, SET_SLOTS, Tier as StoryTier, Tiers, When, story_template,
};
pub use blood::BloodRules;
pub use breath::Breath;
pub use burial::{Burial, BurialStairs, DEPARTED_EPITAPH_ROLES, EPITAPH_ROLES, Holds};
pub use burst::{BurstWhen, CreatureBurst};
pub use calendar::Calendar;
pub use campaign::{CAMPAIGNS, CampaignDef, CampaignKind, LostAndFound};
pub use chest::{ChestBand, ChestLoot, ChestRules};
#[cfg(test)]
pub(crate) use class::strip_tables as strip_class_tables;
pub use class::{ClassActive, ClassDef};
pub use companion::{
    CHAPTER as COMPANION_CHAPTER, CompanionRules, Growth as CompanionGrowth, TameRules,
};
pub use craving::{
    CravingRules, Surrender as CravingSurrender, TREE as CRAVING_TREE,
    Threshold as CravingThreshold, UNSCALED as CRAVING_UNSCALED,
};
pub use creature::{
    BodyKind, Budge, Combat, CorpseGifts, Corrodes, CorrodesWhat, CreatureDef, CreatureId,
    DEFAULT_SIGHT, Disarms, Hide, Incorporeal, NORMAL_SPEED, NaturalAttack, OnEat, SkillGift,
    is_proper, possessive, the, the_start,
};
pub use creature_rarity::{COMMON, CreatureRarity};
pub use creature_spells::{DEFAULT_AREA_COOLDOWN, harms_an_area};
pub use crystal::{CrystalColour, Crystals, EnchantingRules, RareMaterials};
pub use damage_type::{CharColors, DamageTypeDef, DamageTypeId, MAX_DAMAGE_TYPES};
pub use danger::{Count, DangerRule, PlayerScale, Spawning};
pub use death_scene::DeathScene;
pub use decipher::DecipherRules;
pub use dialogue::{
    AfterLines, Dialogue, DialogueId, EconomyLines, Mutter, PartnerWords, PatronWords,
    ServantWords, Service, ServiceKind, ServiceTraining, Speaker, Topic,
};
pub use dialogue_line::{DIALOGUE_FORMS, DialogueLine};
pub use difficulty_curve::DifficultyCurve;
pub use disease::{DiseaseDef, DiseaseId, SOURCES, Wading};
pub use drops::{Drop, DropFrom, DropGoods, TagDrops};
pub use dummy::DummyTraining;
pub use dungeon::{
    ChestOdds, DungeonDef, Endless, LayerBoss, LevelPlan, Portal, RoomOdds, ShopOdds,
    parse_branch_level, parse_instance, sibling,
};
pub use effect::{
    Afterglow, Afterimage, Darken, EffectDef, EffectLight, EffectShape, FILL_GLYPH, MAX_DARKEN,
    Ripple, Shake,
};
pub use encounter::{
    Checks, Draw as EncounterDraw, EncounterEntry, EncounterRules, EncounterTable, EntryStance,
    Evade, Meetings, PhaseRates, PlayerPlaces, Positions, When as EncounterWhen,
};
pub use ending::{EndingDef, EndingOutcome};
pub use errand::{ERRAND_CHAPTER, ERRAND_TEXTS, ErrandDef};
pub use experience::{
    Discovery, Experience, FACTORS, Factor, Guideline, Kills, Levels, MAX_LEVEL, MAX_XP, Pace,
    Score, pace,
};
pub use faction::{FactionDef, FactionId, Factions, PLAYER_FACTION, Stance};
pub use faith::{FaithDef, FaithId, FaithWords, Faiths, Gift, Listens};
pub use familiar::{FamiliarPowers, FamiliarRules, FamiliarTemplates};
pub use feint::FeintRules;
pub use files::ContentFiles;
pub use fire::FireRules;
pub use fire_look::FireLook;
pub use fletch::{FletchMakes, FletchRules};
pub use flow::{FLOW_SPEEDS, Flow};
pub use foes::FoeRules;
pub use folk::{FarmPart, Folk};
pub use forage::{ForageGround, ForageRules};
pub use form::SAPIENT;
pub use gaze::Gaze;
pub use gear::{Gear, GearLine, RACIAL_CHANCE};
pub use gear_condition::{GearConditions, ItemLevelRow, Odds, PER_MILLE, TribeOdds};
pub use gem::{
    Cut, CutId, Cutting, GemDef, GemSize, GemSizeId, Gems, Ornament, ROUGH_SATURATION, dull,
};
pub use generator::{
    Bore, CASTLE_INSET, CastleParams, CastleRole, CastleSpec, CavesParams, Curve, Furniture,
    Generator, GeneratorDefaults, GeneratorKind, Growth, HiddenCaves, Loops, MinesParams,
    MinesSpec, MinsterParams, MinsterSpec, Outline, ParamRamp, PassageParams, RampCurve,
    RoomsParams, TowerParams, TunnelsParams,
};
pub use guild::{GuildDef, RankBy, RankDef};
pub use herbs::{Herb, HerbRules};
pub use horoscope::{
    FULL_MOON_WITHIN, Flavour, Horoscope, Lucky, Season, Sign, SignActive, SignPart,
};
pub use hunger::{
    Activities, Activity, Corpses, Faint, Food, HungerDef, IDLE, MAX_NUTRITION, Overeating, Rotten,
    Starve, States,
};
pub use intimidate::IntimidateRules;
pub use invest::InvestRules;
#[cfg(test)]
pub(crate) use item_class::BUILTIN as BUILTIN_ITEM_CLASSES;
pub use item_class::{ItemClassDef, ItemClassId, MAX_ITEM_CLASSES};
pub use kit::{Keep, Kit, KitItem, KitLineSpec, RandomScrolls};
pub use lands::{
    Beast, Fen, FieldBlocks, FieldBounds, FieldLevels, FieldUses, LandDef, LandKind, Lands, Open,
    Terraces, Woods,
};
pub use languages::{LanguageName, Shown};
pub use laws::{Law, LawRules};
pub use learning::{Band, Mishap, MishapEffect, ScribeRules, StudyRules, drawn_among};
pub use leaving::{Laid, Leaving};
pub(crate) use level::validate_route;
pub use level::{
    CreatureSpawn, HiddenLocation, LevelKind, LevelTemplate, Place, Region, StairsLink, parse_route,
};
pub use light::{Dips, Drift, HueDrift, LightId, LightPreset, Stability};
pub use loot_source::{Explode, LootSources};
pub use magic_worth::{AffixWorth, MagicWorth, RarityWorth};
pub use mark::MarkingRules;
pub use material::{
    ANY, Fit, Fits, Found, ItemHarm, MaterialDef, MaterialId, ODD, POOR, Resists, VERY_RARE,
};
pub use mend::MendRules;
pub use mind_and_eyes::MindEyesRules;
pub use mining::{Mined, MiningBand, MiningFind, MiningRules, Vein, Veins};
pub use miscast::{BackfireDice, Miscast, MiscastRules, WHO as MISCAST_WHO};
pub use mods::{ModStamp, describe as describe_mods, is_text_path, merges_by_id};
#[cfg(test)]
pub(crate) use mods::{pride_month, test_mod};
pub use monster_pool::{MonsterPool, VaultMonsters};
pub use music::{MusicLimits, MusicPiece, Pieces};
pub use names::Names;
pub use oath::{OathBand, OathRules, TREE as OATH_TREE};
pub use object::{MAX_VALUE, ObjectDef, ObjectId, counted, weapon_noun, weapon_noun_phrase};
pub use offer::TradeOffer;
pub use offering::{Offence, OffenceRow, Offences, OfferingRow, Offerings};
pub use outcome::{
    Amount, Explosion, Harmful, Near, OutcomeDef, OutcomeEffect, OutcomeKind, OutcomeSummon,
    OutcomeTable, OutcomeTables, OutcomeTier,
};
pub use overworld::{Landscape, LocalArea, local_area_id, parse_local_area};
pub use pace::FramePace;
pub use part::{MAX_OBJECT_PARTS, MAX_PARTS, Part, PartDef, PartId, PartRole};
pub use particles::{
    ALPHA_POINTS, AlphaPoint, COLORS as PARTICLE_COLORS, CONTENT_MASKS, ContentMask,
    GLYPHS as PARTICLE_GLYPHS, GlyphPick, GraphicsQuality, Lean, MaskSet, ParticleKind,
    ParticleKindId, ParticleLayer, ParticleLimits, ParticleTrigger, Particles, Placement,
    PlacementWhen, QualityLimits, Span, Sun, THEN_COUNT,
};
pub use patron::PatronRules;
pub use piety::{
    DeedTable, FaithPiety, FaithTable, KillTable, PietyBand, PietyRules, PietyWords,
    SacrificeRules, WorshipRules,
};
pub use pipe::PipeRules;
pub use plural::Plurals;
pub use potion::{Draught, Drink, Flask, Splash};
pub use prayer::{
    DIVINE_WRATH, Face, FaceWords, Faced, Favour, Prayer, PrayerPlace, PrayerRules, PrayerUse,
    Price, RiteRules, Standing, UseDef, WrathTiers,
};
pub use profane::{GiftDef, GiftKind, GiftTier, ProfaneRolls, ProfaneTable};
pub use purse::{PurseRow, Purses, RowCoins, RowPurse};
pub use quarrel::{PartingDef, Quarrel, QuarrelHoard, SideDef, Taker};
pub use quest::{
    Binding, Boon, GOLD, Goal, KillTarget, OnAccept, QuestDef, QuestId, QuestKind, QuestTexts,
    Reveal, RevealWhen, Reward, SkillReward, Waits,
};
pub(crate) use quest_roll::roll_known;
pub use quest_roll::{Candidate, Pick, Roll, Rolled, Variant, one_of};
pub use race::{Bulk, LightBlind, Lineage, Looks, RaceBody, RaceDef, Races};
pub use race_beasts::RaceBeasts;
pub use rage::RageRules;
pub use ranged::{RangeBand, RangedRules};
pub use recipe::{
    EnchantKind, InputKind, MOST_CRYSTALS, PartSource, ProfessionText, RecipeCount, RecipeDef,
    RecipeId, RecipeInput, RecipePart, RecipeResult, RecipeSettings, RecipeUse, Recipes,
};
pub use required::RequiredIds;
pub use resource::{Build, MAX_RESOURCE, MaxFrom, OverTime, ResourceDef, ResourceId};
pub use restock::{InvestScale, RestockRules};
pub use rig::{RigDef, RigId, RigRules, RigTakes};
pub use rod::{Rod, RodDoes, RodEffect, RodShape};
pub use room_cave::{Cave, Dwellers};
pub use room_effect::{
    Collapse, Dressing, Here, Hoard, Mirrors, Offer, RoomEffectDef, RoomEffectId, RoomEffects,
    SpecialRoom, Swarm, Themes, Treasure,
};
pub use room_haunt::Haunt;
pub use room_lore::RoomLoot;
pub use room_shrine::{Regard, Shrine};
pub(crate) use room_treasury::breach_fault;
pub use room_treasury::{Sealed, SecretDoors, Treasury};
pub use ruin::{RuinOf, RuinRow, RuinRules};
pub use salvage::SalvageRules;
pub use scenario::ScenarioDef;
pub use scorch::CharRules;
pub use scroll::{Cleansing, Reading, SpellScroll};
pub use scroll_label::ScrollLabelDef;
pub use seal::{SealGate, SealMark, SealRules, SealScope, SealStone, Seals};
pub use search::{PassiveSearch, SEARCH_TURNS, SearchRules, Secret, secret_look};
pub use shape_light::ShapeLight;
pub use shop::{Keeper, MAX_FAVOUR, MAX_SHOPS, MOST_FAVOUR, ShopDef, ShopId, ShopPlan, Shops};
pub use size::{MEDIUM, SizeDef};
pub use skill::{OptionalSkill, SkillBook, SkillDef};
pub use sky::{
    IndoorLight, MOON_DISTANCE, MOON_INCLINATION, MoonDef, PHASE_ONE, STANDARD_SIZE, SkyDef,
};
pub use slot::{MAX_SLOTS, SlotDef, SlotId};
pub use smite::SmiteRules;
pub use somatic::Somatic;
pub use song::{SongCost, SongDef, SongId, Songs};
pub use sound::{SoundLimits, SoundMap, SoundMix, Sounds, UiAct};
pub use species::{Species, SpeciesRules};
pub use spell::{Bolt, Burst, BurstIce};
pub use spell_component::{Component, SpellMaterial};
pub use spell_def::{
    ARC_REACH, CorpseUse, Grows, MAX_CONE, MAX_REACH, MAX_SPELL_DIFFICULTY, OnlyTerrain, Ratio,
    Resolution, School, Shape, SpellBlink, SpellCharm, SpellData, SpellEffect, SpellId, SpellLook,
    SpellPurpose, SpellRise, SpellRite, SpellRules, SpellSummon, SpellWeather, SpellZone, ZoneKind,
};
pub use spell_glow::{GlowingStatus, SpellGlow, school_index};
pub use spell_ladder::{Ladder as SpellLadder, MAX_SCORE, RungValue, Unit as LadderUnit};
pub use spell_mod::{SpellMod, SpellModSpec, SpellMods, merge_rider};
pub use spell_rank::{RankSpec, Ranks};
pub use spell_type::{SpellType, TypeBite, TypeRider};
pub use spin::Spins;
pub use split::{CORPSE_SHARE, DiesInto, HALF_SHARE, Splits};
pub use stance::{CombatStance, StanceDef, Stances, percent_of};
pub use stat_training::{
    DeedRule, HAUL_GRAMS, ODDS_SCALE, StatDeed, StatRule, StatTraining, StatUse,
};
pub use status::{
    Affliction, CombatBonus, Drain, Healing, MAX_SEVERITY, OnHit, Penalty, Stacking, StatusDef,
    StatusId, Wound,
};
pub use steal::StealRules;
pub use stipend::StipendRules;
pub use stock::{Profession, Stock, StockGroup, StockMaterial};
pub use summon::Summon;
pub use surprise::{HeardRules, NoticeRules, SurpriseRules};
pub use sway::{Reel, SwayMotion, ViewSway, Waver};
pub use swim::SwimRules;
pub use tag::{TAG_TARGET, spoken};
pub use talent::{
    AnyWeaponSkill, Choice, FreeBlowTrigger, Need, Needs, ResourceCost, SongOn, SystemDef,
    SystemId, TalentActive, TalentBook, TalentDef, TalentEffect, TalentId, TreeDef, TreeId,
};
pub use temper::TemperRules;
pub use template::{TREE as TEMPLATE_TREE, TemplateDef, TemplateTable};
pub use terrain::{
    Breakable, Burn, BurnSpec, Catch, Freeze, FreezeSpec, Noun, Seasons, ShadowShape, StairsDir,
    TerrainDef, TerrainId,
};
pub use theft::{Blinks, SMALL as SMALL_LOOT, Steals, Takes};
pub use throw::Throw;
pub use title::{
    Brush as TitleBrush, Canvas as TitleCanvas, CloudLayer, Flash as TitleFlash,
    Frost as TitleFrost, Lava as TitleLava, Pace as TitlePace, Ridge as TitleRidge, TitleLight,
    TitleScene,
};
pub use tower::Tower;
pub use town::{InvestShare, TownDef, TownRestock, TownServant};
pub use trap::{Trap, TrapAvoid, TrapDef, TrapDisarm, TrapEffect, TrapHarm, TrapId, TrapNoise};
pub use tuning::{BodyRule, BodyRules, SkillBar, Tuning};
pub use unique::{
    Barefoot, CastPower, Firewalk, Keeps, Pilfer, Power, RoarPower, Shrive, UNIQUE, UniqueDef,
    Uniques, WeaponGrowth,
};
pub use unique_parley::Parley;
pub(crate) use unseen::fading;
pub use unseen::{Fading, Invisible};
pub use vault::{DangerRange, SteadingPart, Vault};
pub use vault_turn::Turn;
pub use vision::VisionProfile;
pub use wand::Wand;
pub use weapon_ability::{
    Active, ActiveAim, Categories, ExtraDice, FreeBlowKind, On, STAMINA, Trigger, WeaponAbility,
    WeaponAbilityId, WeaponDoes,
};
pub use weapon_skill::{
    Benefit, Grip, MOST_PERCENT, MarkRules, Role, STEP, STEPS, Section, SpellAttacks, Style,
    TwoShields, TwoWeapons, WeaponSkillDef, WeaponSkillId, WeaponSkillTable,
};
pub use weather::{
    AirDef, Climate, LeavesDef, MILD, MILD_SWING, OverrideDef, SnowBand, SnowDef, WeatherDef,
    YearDef,
};
pub use webs::WebRules;
pub use world_data::{
    Fill, MARGIN, Placed, ROCK, SURFACE, SurfaceChunk, WorldDef, centred, parse_rock, rock_id,
};

use crate::skills::SkillId;
use level::{LegendEntry, legend_char};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

/// Content files that failed to load, with the offending file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContentError {
    pub file: String,
    pub message: String,
}

impl ContentError {
    fn new(file: &str, message: impl Into<String>) -> Self {
        Self {
            file: file.to_string(),
            message: message.into(),
        }
    }
}

impl fmt::Display for ContentError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.file, self.message)
    }
}

impl std::error::Error for ContentError {}

/// The entries of content table `name` (`data/<name>.toml`, then `data/<name>/**/*.toml` in path
/// order; `ContentFiles::table`), each with the file it came from, so an error names it. A file
/// that does not parse is an error naming it; `entries` takes a parsed file apart.
fn load_table<'a, F: serde::de::DeserializeOwned, T>(
    files: &'a ContentFiles,
    name: &str,
    entries: impl Fn(F) -> Vec<T>,
) -> Result<Vec<(&'a str, T)>, ContentError> {
    let mut all = Vec::new();
    for (path, text) in files.table(name) {
        let parsed: F = toml::from_str(text).map_err(|e| ContentError::new(path, e.to_string()))?;
        all.extend(entries(parsed).into_iter().map(|e| (path, e)));
    }
    Ok(all)
}

/// The error for an id defined twice in a table: in `path`, and before that in `first` (another
/// file of the table, or the same one).
fn duplicate_id(kind: &str, id: &str, path: &str, first: &str) -> ContentError {
    let also = if first == path {
        String::new()
    } else {
        format!(" (also in {first})")
    };
    ContentError::new(path, format!("duplicate {kind} id `{id}`{also}"))
}

/// A small rules file (#1519): one optional file, `PATH`, read whole into one value with what is
/// loaded before it at hand. Its type implements this beside its own `parse`, and
/// [`Content::load`] reads it with one line, [`Content::load_optional`] or
/// [`Content::load_or_default`].
trait RulesFile: Sized {
    /// Where it is in the content set: `data/rules/steal.toml`.
    const PATH: &'static str;

    /// Parses the file's `text`; `path` names it in an error.
    fn parse(path: &str, text: &str, content: &Content) -> Result<Self, ContentError>;
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LegendFile {
    legend: BTreeMap<String, LegendEntry>,
}

/// All loaded and cross-validated content.
///
/// `data/lights.toml`, `data/vision.toml`, `data/factions/`, `data/dungeons.toml`,
/// `data/calendar.toml`, `data/sky.toml`, `data/materials/`, `data/parts.toml`, `data/objects/`,
/// `data/gems.toml`, `data/weather.toml`, `data/actions.toml`, `data/slots.toml`, `data/sizes.toml`,
/// `data/creature_rarities.toml`,
/// `data/races.toml`, `data/names.toml`, `data/classes/`, `data/skills/`,
/// `data/horoscope.toml`,
/// `data/effects.toml`, `data/room_effects/`, `data/weapon_skills.toml`, `data/stances.toml`,
/// `data/status/`, `data/resources.toml`, `data/diseases.toml`, `data/dialogue.toml`,
/// `data/plurals.toml`, `data/quests.toml`,
/// `data/traps.toml`, and `data/shops.toml` are optional (without effects, spell effects are not
/// drawn; without traps or shops there are none). Without vision
/// profiles, a single `normal` profile that needs no light is used, so content without lighting
/// stays fully visible; without sizes, everything is medium; without creature rarities, every
/// type is common; without factions, everyone is neutral; without a calendar, months are numbered;
/// without a sky file there are no moons; without part names every object is of one unnamed part
/// (`materials = ["steel"]`); without `data/gems.toml` there are no gems to find or set; without
/// an objects file there are no objects, and
/// without `data/item_classes.toml` there may be none (each names its class); without a
/// weather file the sky is always clear; without an actions file every action costs 1000;
/// without a slots file nothing can be worn or wielded; without races or classes there is no
/// character to choose, and scenarios give the player's eyes and stats themselves; without
/// names a character told none is nameless (`character::NAMELESS`); without
/// skills nobody is trained in anything; without a horoscope, characters are born under no sign;
/// without room effects there are no special rooms; without weapon skills nobody has any, and
/// weapons name no category; without statuses nothing ails anyone, and resting heals twice as
/// fast; without diseases nobody falls ill; without dialogue, nobody talks; without plurals, every plural is the word and an "s";
/// without quests,
/// nobody asks anything of the player; without `data/hunger.toml` nobody hungers, nothing is
/// eaten, food does not rot, and creatures leave no corpses.
#[derive(Debug, Default)]
pub struct Content {
    terrain: Vec<TerrainDef>,
    terrain_ids: BTreeMap<String, TerrainId>,
    /// The terrain ice looks like, by the thinnest ice that looks like it (mm), thinnest first.
    ice: Vec<(u16, TerrainId)>,
    creatures: Vec<CreatureDef>,
    creature_ids: BTreeMap<String, CreatureId>,
    /// Animated objects (`data/animated.toml`, `data/animated/`):
    /// their creature types are generated into [`Content::creatures`].
    animated: Animated,
    /// Mimics (`data/mimics.toml`): a family generated into
    /// [`Content::creatures`] after the animated types.
    mimics: mimic::Mimics,
    /// Damage types (`data/damage_types.toml`), in file order; none without the file.
    damage_types: Vec<DamageTypeDef>,
    materials: Vec<MaterialDef>,
    material_ids: BTreeMap<String, MaterialId>,
    /// Part names (`data/parts.toml`), in file order.
    parts: Vec<PartDef>,
    /// Item classes, in the order item lists group by.
    item_classes: Vec<ItemClassDef>,
    objects: Vec<ObjectDef>,
    object_ids: BTreeMap<String, ObjectId>,
    /// Grimoires (`data/grimoires.toml`): generated into
    /// [`Content::objects`] after every object file, one for each spell scroll.
    grimoires: grimoire::Grimoires,
    /// Gem sizes, cuts, and ornaments (`data/gems.toml`); none without the file.
    gems: Option<Gems>,
    /// Material stock's words and professions (`data/stock.toml`); empty without the file.
    stock: Stock,
    /// The professions' recipes (`data/recipes/<skill>/`, `data/recipes.toml`); none without them.
    recipes: Recipes,
    /// Unique items (`data/uniques/`, each campaign's too).
    uniques: Uniques,
    /// Every object any quest may ask for, gathered once at load ([`Content::quest_objects`]).
    quest_objects: BTreeMap<Option<String>, BTreeSet<ObjectId>>,
    /// Equipment slots, in display order.
    slots: Vec<SlotDef>,
    /// Trap types, in file order.
    /// The chest bands (`data/chests.toml`; none without it).
    chests: ChestRules,
    traps: Vec<TrapDef>,
    trap_ids: BTreeMap<String, TrapId>,
    /// The chance of stepping onto a known trap unharmed (`[avoid]` in `data/traps.toml`).
    trap_avoid: TrapAvoid,
    /// Disarming a known trap (`[disarm]` in `data/traps.toml`).
    trap_disarm: TrapDisarm,
    /// What a trap's damage may be cut by (`[harm]` in `data/traps.toml`).
    trap_harm: TrapHarm,
    /// The tags that take a mind or eyes away (`data/rules/mind_and_eyes.toml`).
    mind_and_eyes: MindEyesRules,
    /// The numbers of searching for hidden features (`data/rules/search.toml`).
    search: SearchRules,
    /// The numbers of working an item at an anvil (`data/rules/temper.toml`).
    temper: TemperRules,
    /// The condition creature gear spawns in (`data/gear_condition.toml`); without the file, as
    /// made.
    gear_condition: GearConditions,
    /// The loot sources (`data/loot_sources.toml`); without the file, every source plain.
    loot_sources: LootSources,
    /// The purse table (`data/purses.toml`); without the file, every purse the caller's data or
    /// none.
    purses: Purses,
    /// Material drops by creature tag (`data/drops/`, `content/drops.rs`); each creature type's
    /// resolved rows are on it ([`CreatureDef::drops`]).
    drops: Vec<TagDrops>,
    /// The numbers of encounters (`data/encounters.toml`).
    encounters: EncounterRules,
    /// What becomes of a creature that catches the player stealing (`data/rules/steal.toml`); none
    /// without the file.
    steal: Option<StealRules>,
    /// The numbers of being caught unawares (`data/surprise.toml`); none without the file, when
    /// nothing is a sneak attack.
    surprise: Option<SurpriseRules>,
    /// What holy wrath falls hardest on, and the pool a sin empties (`data/rules/smite.toml`); none
    /// without the file, when nothing is unholy.
    smite: Option<SmiteRules>,
    /// The campaigns' encounter tables (`campaigns/<id>/data/encounters/`), by campaign and id.
    encounter_tables: Vec<EncounterTable>,
    /// How arrows and bolts are made (`data/fletch.toml`); without it
    /// nobody fletches.
    fletch: Option<FletchRules>,
    /// The numbers of salvaging an item for its materials (`data/rules/salvage.toml`); without it
    /// nobody salvages.
    salvage: Option<SalvageRules>,
    /// The numbers of mending in the field and of the field forge (`data/rules/mend.toml`); none
    /// without the file, when nobody does either.
    mend: Option<MendRules>,
    /// The traps one trained in Disable device rigs (`data/rigs.toml`); none
    /// without the file, when nobody rigs.
    rigs: Option<RigRules>,
    /// The seals' marks and terrains (`data/seals.toml`); none without the file, when no level
    /// has a seal.
    seals: Option<SealRules>,
    /// What foraging in the wild gives (`data/forage.toml`); none without
    /// the file.
    forage: Option<ForageRules>,
    /// The lands of the local areas (`data/lands.toml`), else [`Lands::default`].
    lands: Lands,
    /// What the glowing fungus gives a gatherer (`data/herbs.toml`: Herbalism);
    /// none without the file, when nobody gathers.
    herbs: Option<HerbRules>,
    /// What a wall a miner digs through gives (`data/mining.toml`); none
    /// without the file, when nothing is mined.
    mining: Option<MiningRules>,
    /// The numbers of feinting (`data/rules/feint.toml`: Bluff); none without the
    /// file, when nobody feints.
    feint: Option<FeintRules>,
    /// Smoking a pipe (`data/rules/pipe.toml`: the halfling's); none without the file, when
    /// nobody smokes.
    pipe: Option<PipeRules>,
    /// Involuntary rage (`data/rules/rage.toml`): the big hit and the Willpower check against
    /// it; none without the file, when no hit provokes a rage.
    rage: Option<RageRules>,
    /// Fire on the ground (`data/rules/fire.toml`): its harm and the damage type that lights it;
    /// none without the file, when nothing catches fire.
    fire: Option<FireRules>,
    /// How much blood a big hit and a kill spill (`data/rules/blood.toml`); none without the
    /// file, when nothing bleeds.
    blood: Option<BloodRules>,
    /// How much char fire leaves where it burns (`data/rules/char.toml`); none without the
    /// file, when nothing chars.
    scorch: Option<CharRules>,
    /// What an aristocrat's stipend grows by with each level (`data/rules/stipend.toml`: Stipend);
    /// none without the file, when it never grows.
    stipend: Option<StipendRules>,
    /// What investing pays and costs (`data/rules/invest.toml`); none without
    /// the file, when no one invests.
    invest: Option<InvestRules>,
    /// What a craftsperson's patron pays for a commission (`data/rules/patron.toml`: Patron); none
    /// without the file, when no one commissions work.
    patron: Option<PatronRules>,
    /// What magic adds to an item's worth (`data/rules/magic_worth.toml`); none
    /// without the file, when magic adds nothing.
    magic_worth: Option<MagicWorth>,
    /// How shops restock as the player gains levels (`data/rules/restock.toml`); none without
    /// the file, when no shop restocks.
    restock: Option<RestockRules>,
    /// The numbers of intimidating (`data/rules/intimidate.toml`: Intimidate);
    /// none without the file, when nobody intimidates.
    intimidate: Option<IntimidateRules>,
    /// The numbers of marking (`data/rules/mark.toml`: Survival's Mark); none without the
    /// file, when nobody marks.
    mark: Option<MarkingRules>,
    /// The songs, Music's uses (`data/rules/songs.toml`); none without the file.
    songs: Songs,
    /// The two laws, what breaks them and what is said the first time (`data/rules/laws.toml`);
    /// none without the file, when nothing is counted.
    laws: Option<LawRules>,
    /// The ratfolk craving (`data/rules/craving.toml`): the race that craves and its rows; none
    /// without the file, when no race craves.
    craving: Option<CravingRules>,
    /// The dwarves' oath table (`data/rules/oaths.toml`): the talent whose choices make a kill an
    /// oath kill and the bands; none without the file, when nothing is counted.
    oaths: Option<OathRules>,
    /// The kinds of creature (`data/rules/foes.toml`): the tags a talent taken for a kind may be
    /// taken for, and the banes; none without the file, when there is no kind and no bane.
    foes: Option<FoeRules>,
    /// What area spells do to the items lying in them (`data/ruin.toml`); empty without the file,
    /// when nothing is ruined.
    ruin: RuinRules,
    /// The numbers of swimming in deep water (`data/rules/swim.toml`: Swim); none
    /// without the file, when nobody swims.
    swim: Option<SwimRules>,
    /// The webs' catch and burning (`data/rules/webs.toml`); none without the file, when no
    /// web catches or burns.
    webs: Option<WebRules>,
    /// The penalties of shots by distance (`data/ranged.toml`); none
    /// without the file.
    ranged: RangedRules,
    /// Piety (`data/piety.toml`): the bands, the waning, the base deeds by side, each faith's
    /// table merged; none without the file, when no god has an opinion.
    piety: Option<PietyRules>,
    /// The priest's prayer (`data/prayer.toml`): the strain, the
    /// faces, the uses in their order; none without the file, when every prayer is refused.
    prayer: Option<PrayerRules>,
    /// The constants of the ally core (`data/allies.toml`); none without the
    /// file, when no ally can be made.
    allies: Option<AllyRules>,
    /// The animal companion's data (`data/companions.toml`); none without
    /// the file, when no companion can be made.
    companions: Option<CompanionRules>,
    /// The familiar's data (`data/familiars.toml`); none without the
    /// file, when no familiar can be made.
    familiars: Option<FamiliarRules>,
    /// The rules of stat training (`data/stats.toml`).
    stat_training: StatTraining,
    /// The tuning numbers of rules without a file of their own (`data/rules/tuning.toml`, #1541).
    tuning: Tuning,
    factions: Factions,
    lights: Vec<LightPreset>,
    /// The light slots (`data/lights.toml` `slots`).
    light_slots: usize,
    light_ids: BTreeMap<String, LightId>,
    visions: Vec<VisionProfile>,
    vision_ids: BTreeMap<String, usize>,
    /// In `data/sizes.toml` order.
    sizes: Vec<SizeDef>,
    /// In `data/creature_rarities.toml` order.
    creature_rarities: Vec<CreatureRarity>,
    /// The campaigns, in [`ContentFiles::campaign_order`].
    campaigns: Vec<CampaignDef>,
    levels: BTreeMap<String, LevelTemplate>,
    /// The campaign of each hand-made level: `None` for one outside every campaign.
    level_campaigns: BTreeMap<String, Option<String>>,
    /// Each campaign's world (its `data/world.toml`, `world_data.rs`), in campaign order.
    worlds: Vec<WorldDef>,
    /// The burial chains (`burial.rs`), each its levels from the churchyard
    /// down, by the chain's id.
    burial_chains: BTreeMap<String, Vec<String>>,
    scenarios: BTreeMap<String, ScenarioDef>,
    dungeons: BTreeMap<String, DungeonDef>,
    /// The default odds of a draw, `data/dungeons.toml`'s
    /// `[defaults]`; `None` without them (then no area may give a danger).
    draw_odds: Option<danger::Odds>,
    /// The generators' configured parameters, `data/generators.toml`; `None` without it (then
    /// no dungeon branch loads).
    generators: Option<GeneratorDefaults>,
    /// Sorted by id.
    vaults: Vec<Vault>,
    calendar: Calendar,
    /// `data/sky.toml`: the sky's frame and the moons.
    sky: SkyDef,
    climate: Climate,
    /// The climate of each scenario of a campaign with weather overrides
    /// ([`Content::climate_for`]).
    run_climates: BTreeMap<String, Climate>,
    /// Particle kinds, masks, placements, and limits (`data/particles/`): presentation only.
    particles: Particles,
    /// The sounds, their limits, and the mix's numbers (`data/sounds/`): presentation only.
    sounds: Sounds,
    /// The pieces, compiled and packed (`music/`): presentation only.
    music: Pieces,
    actions: ActionCosts,
    skills: SkillBook,
    /// The faiths (`data/faiths/`): none without the files.
    faiths: Faiths,
    /// The altars' kinds and weights (`data/altars.toml`; the defaults without it).
    altars: Altars,
    races: Races,
    /// Every creature type's racial table, by type, derived at load (`content/species.rs`,
    /// `data/rules/polymorph.toml`): `None` for a type with a race, which uses the race's.
    species: Vec<Option<RaceDef>>,
    /// How those tables were derived (`[derive]`), for the wiki; `None` without the file.
    species_rules: Option<SpeciesRules>,
    /// The actions a beast's body cannot take (`[beast]` of `data/rules/polymorph.toml`,
    /// `content/form.rs`): none without the file.
    beast_blocks: Vec<action::ActionKind>,
    /// The actions no temporary form can take (`[temporary]`, `content/form.rs`): none without
    /// the file.
    temporary_blocks: Vec<action::ActionKind>,
    /// Names offered to new characters, by race (`data/names.toml`): flavour, not fingerprinted.
    names: Names,
    classes: Vec<ClassDef>,
    /// The alignment rules (`data/alignment.toml`): none without it.
    alignment: Option<AlignmentRules>,
    experience: Experience,
    horoscope: Option<Horoscope>,
    /// Background stories (`data/background.toml`, `data/background/`): none without the file.
    background: Option<Background>,
    /// Spell effects, in `data/effects.toml` order: presentation only.
    effects: Vec<EffectDef>,
    /// The glowing statuses (`data/spell_glow.toml`): presentation only.
    spell_glow: SpellGlow,
    /// The scene behind the main menu (`data/title.toml`): presentation only.
    title: Option<TitleScene>,
    /// How often a window draws (`data/pace.toml`): presentation only.
    pace: Option<FramePace>,
    /// The whole view's sway (`data/sway.toml`): presentation only.
    view_sway: ViewSway,
    /// Shape light (`data/shape_light.toml`): presentation only.
    shape_light: ShapeLight,
    /// What the air holds and how it glows in the light (`data/air_glow.toml`): presentation
    /// only.
    air_glow: AirGlow,
    /// How fire on the ground is drawn (`data/fire_look.toml`): presentation only.
    fire_look: Option<FireLook>,
    hunger: Option<HungerDef>,
    /// The corpse object of each creature type, by creature id (`None`: it leaves none).
    corpses: Vec<Option<ObjectId>>,
    weapon_skills: WeaponSkillTable,
    /// What weapon skill and style ranks teach (`data/weapon_abilities/`, the combat
    /// progression design §4), in path order.
    weapon_abilities: Vec<WeaponAbility>,
    /// The spells' cost table (`data/spells.toml`); none without the file.
    spell_rules: Option<SpellRules>,
    /// The study check and its time (`data/study.toml`); none without it.
    study: Option<StudyRules>,
    /// The check of reading a scroll (`data/rules/decipher.toml`); none without
    /// it.
    decipher: Option<DecipherRules>,
    /// The magic crystals' colours (`data/crystals.toml`, docs/dev/enchanting.md); none without
    /// it.
    crystals: Option<Crystals>,
    /// Enchanting's numbers (`data/rules/enchanting.toml`); none without it.
    enchanting: Option<EnchantingRules>,
    /// What a failed study may bring (`data/mishaps/`), in path order.
    mishaps: Vec<Mishap>,
    /// The Spellcraft check every cast makes (`data/miscast.toml`);
    /// none without it, and then no cast miscasts.
    miscast: Option<MiscastRules>,
    /// The miscast table (`data/miscasts/`), ordered by its totals.
    miscasts: Vec<Miscast>,
    /// What rods do (`data/rod_effects/`), in path order.
    rod_effects: Vec<RodEffect>,
    /// Spells (`data/spells/`), in path order; none without the files.
    spells: Vec<SpellData>,
    /// The statuses `kind = "hex"` spells lay, in status order (computed from `spells`).
    hex_statuses: Vec<StatusId>,
    /// Talents (`data/talents/`, its trees and systems too); none without the
    /// files.
    talents: TalentBook,
    /// The profane gifts (`data/profane/`, docs/design/profane-gifts.md), talents of the
    /// `profane` tree too; none without the files or the talents.
    profane: ProfaneTable,
    /// The templates (`data/templates/`, docs/design/polymorph.md §3), talents of the `template`
    /// tree too; none without the files or the talents.
    templates: TemplateTable,
    /// Special rooms' effects (`data/room_effects/`).
    room_effects: RoomEffects,
    /// What a place's ability draws (`data/outcomes/`), by id.
    outcomes: OutcomeTables,
    /// Prefixes, suffixes, and how loot rolls them (`data/affixes.toml`).
    affixes: Affixes,
    stances: Stances,
    /// Unidentified scrolls' labels (`data/scroll_labels.toml`): none, every scroll known on
    /// sight, without it.
    scroll_labels: Option<ScrollLabelDef>,
    /// Unidentified wands' labels (`data/wand_labels.toml`, the scroll labels' format): none,
    /// every wand known on sight.
    wand_labels: Option<ScrollLabelDef>,
    /// Unidentified rods' labels (`data/rod_labels.toml`, the scroll labels' format): none,
    /// every rod known on sight.
    rod_labels: Option<ScrollLabelDef>,
    /// Unidentified potions' labels (`data/potion_labels.toml`, the scroll labels' format, a
    /// word and the type's colour): none, every potion known on sight.
    potion_labels: Option<ScrollLabelDef>,
    /// In `data/status/` order: most important first.
    statuses: Vec<StatusDef>,
    /// Alternative resources (`data/resources.toml`), in file order; none
    /// without the file.
    resources: Vec<ResourceDef>,
    status_ids: BTreeMap<String, StatusId>,
    healing: Healing,
    /// In `data/diseases.toml` order.
    diseases: Vec<DiseaseDef>,
    disease_ids: BTreeMap<String, DiseaseId>,
    /// The status diseases show as ("Diseased"), with any disease.
    disease_status: Option<StatusId>,
    /// What creatures say (`data/dialogue.toml`), in file order.
    dialogues: Vec<Dialogue>,
    /// The plural dictionary (`data/plurals.toml` and each campaign's).
    plurals: Plurals,
    /// English, which dumps and tests render the log in (`lang/en/`, `english.rs`).
    english: english::English,
    /// The languages under `lang/` with a `lang.toml`: their names and files, and the one
    /// shown beside English, loaded (`languages.rs`).
    languages: languages::Languages,
    /// What people ask of the player (`data/quests.toml`), in file order.
    quests: Vec<QuestDef>,
    /// The ways a run ends other than by death (each campaign's `data/endings/`), in table
    /// order.
    endings: Vec<EndingDef>,
    /// Guilds and their ranks (`data/guilds/`, each campaign's too), in table order.
    guilds: Vec<GuildDef>,
    /// Towns and the goodwill their quests earn (each campaign's `data/towns/`), in table order.
    towns: Vec<TownDef>,
    /// Each campaign's errand, the quest log's first entry (its `data/endings/`), in table order.
    errands: Vec<ErrandDef>,
    /// Shops (`data/shops.toml`); none without the file.
    shops: Option<Shops>,
    /// The ids the engine names in code, resolved at load (`content/required.rs`).
    ids: RequiredIds,
    /// The mods laid over the files it was loaded from, in order (`content/mods.rs`, #1731).
    mods: Vec<ModStamp>,
    /// Those of them that are not text mods: the ones saves and replays record (#1892).
    content_mods: Vec<ModStamp>,
    /// A hash of the content files those mods supplied (not their text), for the fingerprint.
    mod_digest: u64,
}

impl Content {
    /// Loads the content under `assets/` (tests; the binaries load `ascmearc-assets`' copy).
    #[cfg(test)]
    pub(crate) fn builtin() -> Result<Self, ContentError> {
        Self::load(&ContentFiles::builtin())
    }

    /// Loads `files`, checked whole: an error in a file a mod supplied names the mod
    /// (`ContentFiles::overlay`).
    pub fn load(files: &ContentFiles) -> Result<Self, ContentError> {
        let mut content = Self::load_files(files).map_err(|e| files.blame(e))?;
        content.take_mods(files);
        Ok(content)
    }

    fn load_files(files: &ContentFiles) -> Result<Self, ContentError> {
        files.read.borrow_mut().clear();
        // Without their files, everything is medium and every type common.
        let mut content = Content {
            sizes: vec![SizeDef::medium()],
            creature_rarities: vec![CreatureRarity::common()],
            ..Content::default()
        };
        content.campaigns = campaign::parse(files)?;
        content.load_plurals(files)?;
        content.load_english(files)?;
        content.load_languages(files)?;
        content.calendar = content.load_or_default(files)?;
        let path = "data/sky.toml";
        if let Some(text) = files.get_optional(path) {
            content.sky = sky::parse(path, text)?;
        }
        // The particle kinds: terrain, creatures, objects, effects, and weathers place them.
        content.particles = particles::load(files)?;
        content.sounds = sound::load(files)?;
        content.music = music::load(files, &content.sounds)?;
        content.climate = content.load_or_default(files)?;
        content.actions = content.load_or_default(files)?;
        content.weapon_skills = content.load_or_default(files)?;
        content.load_lights(files)?;
        content.load_vision(files)?;
        let path = "data/sizes.toml";
        if let Some(text) = files.get_optional(path) {
            content.sizes = size::parse(path, text)?;
        }
        let path = "data/creature_rarities.toml";
        if let Some(text) = files.get_optional(path) {
            content.creature_rarities = creature_rarity::parse(path, text)?;
        }
        content.skills = SkillBook::parse_table(files.table("skills"))?;
        // `advance:` and a class's `known_for` name a weapon skill by its id beside the skills
        // (#2840): no id may be both.
        if let Some(def) =
            (content.weapon_skills.skills().iter()).find(|w| content.skills.id(&w.id).is_some())
        {
            return Err(ContentError::new(
                "data/weapon_skills.toml",
                format!("weapon skill `{}` has a skill's id (data/skills/)", def.id),
            ));
        }
        let path = "data/damage_types.toml";
        if let Some(text) = files.get_optional(path) {
            content.damage_types = damage_type::parse(path, text)?;
        }
        let path = "data/scroll_labels.toml";
        if let Some(text) = files.get_optional(path) {
            content.scroll_labels = Some(ScrollLabelDef::parse(path, text)?);
        }
        let path = "data/wand_labels.toml";
        if let Some(text) = files.get_optional(path) {
            content.wand_labels = Some(ScrollLabelDef::parse(path, text)?);
        }
        let path = "data/rod_labels.toml";
        if let Some(text) = files.get_optional(path) {
            content.rod_labels = Some(ScrollLabelDef::parse(path, text)?);
        }
        let path = "data/potion_labels.toml";
        if let Some(text) = files.get_optional(path) {
            content.potion_labels = Some(ScrollLabelDef::parse(path, text)?);
        }
        content.stances = content.load_or_default(files)?;
        stance::check_styles(&content.stances, &content.weapon_skills)?;
        // Faiths before the races, which name them.
        content.load_faiths(files)?;
        let path = "data/races.toml";
        if let Some(text) = files.get_optional(path) {
            let has_vision = |id: &str| content.vision(id).is_some();
            let size_index = |id: &str| content.size_index(id);
            let skill_id = |id: &str| content.skill_id(id);
            let weapons = &content.weapon_skills;
            let resist = |m: &BTreeMap<String, i32>| content.resolve_per_kind("resist", m, false);
            content.races = Races::parse(
                path, text, has_vision, size_index, skill_id, weapons, resist,
            )?;
        }
        let path = "data/names.toml";
        if let Some(text) = files.get_optional(path) {
            content.names = Names::parse(path, text, |id| content.race(id).is_some())?;
        }
        // The class table: optional, so fixtures may go without.
        if files.table("classes").next().is_some() {
            let skill_id = |id: &str| content.skill_id(id);
            let table = files.table("classes");
            content.classes = ClassDef::parse(table, skill_id, &content.weapon_skills)?;
            for class in &content.classes {
                class.check_races(&content.races().list)?;
            }
        }
        // The races' faiths, and the classes' narrowing of them.
        content.resolve_faiths()?;
        content.alignment = content.load_optional(files)?;
        content.experience = content.load_or_default(files)?;
        // Statuses before talents, which may name them (a cooldown, a critical's status).
        content.load_statuses(files)?;
        // Resources before talents, whose actives may cost them.
        let path = "data/resources.toml";
        if let Some(text) = files.get_optional(path) {
            let status = |name: &str| {
                let id = content.status_id(name)?;
                Some((id, content.status(id).eases.is_some()))
            };
            content.resources = resource::parse(path, text, status)?;
        }
        // The kinds of creature before the affixes, whose banes are made one per kind.
        content.foes = content.load_optional(files)?;
        // The affix table: optional, so loot without it is always normal. After lights, skills,
        // damage types, and resources, which its affixes name.
        if files.table("affixes").next().is_some() {
            let skill: &dyn Fn(&str) -> Option<SkillId> = &|id| content.skill_id(id);
            let damage: &dyn Fn(&str) -> Option<DamageTypeId> = &|id| content.damage_type_id(id);
            let resource: &dyn Fn(&str) -> Option<ResourceId> = &|id| content.resource_id(id);
            let lookups = affix::Lookups {
                light: &|id| content.light_id(id),
                skill: (!content.skills().is_empty()).then_some(skill),
                damage_type: (!content.damage_types().is_empty()).then_some(damage),
                resource: (!content.resources().is_empty()).then_some(resource),
                foes: content.foe_kinds(),
            };
            content.affixes = affix::parse(files.table("affixes"), &lookups)?;
        }
        // The loot sources, which name nothing: every item found or made reads its row.
        content.loot_sources = content.load_or_default(files)?;
        // The purse table, which names nothing: every source of coins and gems reads its row.
        content.purses = content.load_or_default(files)?;
        content.check_follows_end()?;
        // Spells after damage types and statuses, which they name.
        let path = "data/spells.toml";
        let rules = files.get_optional(path).map(|text| (path, text));
        let table = files.table("spells").filter(|(p, _)| *p != path);
        (content.spell_rules, content.spells) = spell_def::parse(rules, table, &content)?;
        // `advance:` names a spell by its id beside the skills and weapon skills (#3359): no id
        // may be two of them.
        if let Some(def) = (content.spells.iter()).find(|s| {
            content.skills.id(&s.id).is_some() || content.weapon_skills.id(&s.id).is_some()
        }) {
            return Err(ContentError::new(
                "data/spells/",
                format!(
                    "spell `{}` has a skill's id (data/skills/, data/weapon_skills.toml)",
                    def.id
                ),
            ));
        }
        content.hex_statuses = (content.spells.iter())
            .filter(|s| s.kind == SpellPurpose::Hex)
            .filter_map(|s| s.effect.status.map(|(status, _)| status))
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        // Rod effects name statuses; rods (objects) name them.
        content.rod_effects = rod::parse(files.table("rod_effects"), &content)?;
        // The talent table: optional, so no level asks for a pick without it.
        if files.table("talents").next().is_some() {
            content.talents = talent::parse(files.table("talents"), &content)?;
        }
        let mut book = std::mem::take(&mut content.talents);
        content.profane = profane::parse(files.table("profane"), &mut book, &content)?;
        content.templates = template::parse(files.table("templates"), &mut book, &content)?;
        content.talents = book;
        content.talents.check_free_picks()?;
        content.check_class_tables()?;
        content.check_gifts()?;
        // Weapon abilities (the combat progression design §4) name weapon skills, statuses,
        // damage types, and the talent table's systems.
        content.weapon_abilities =
            weapon_ability::parse(files.table("weapon_abilities"), &content)?;
        // The races' granted talents (Versatile) are talents of the racial tree.
        race::check_talents(&content.races, &content.talents)?;
        // A lineage's template is a template.
        race::check_lineages(&content.races, &content.talents, &content.templates)?;
        let path = "data/horoscope.toml";
        if let Some(text) = files.get_optional(path) {
            let mut horoscope = Horoscope::parse(path, text)?;
            horoscope::resolve_flavour(&mut horoscope, |name| content.light_id(name))?;
            horoscope::resolve_seasons(&mut horoscope, &content.calendar)?;
            content.horoscope = Some(horoscope);
        }
        // The signs' gifts are talents, and talents may ask for a sign: checked both ways.
        horoscope::check_talents(content.horoscope.as_ref(), &content.talents)?;
        let pieces = content.load_terrain(files)?;
        content.talents.check_terrain(&content)?;
        // Altars after the terrain, the lights, and the faiths, which they name.
        content.load_altars(files)?;
        content.load_diseases(files)?;
        let table: Vec<_> = files.table("room_effects").collect();
        if !table.is_empty() {
            let terrain = |name: &str| {
                let id = content.terrain_id(name)?;
                Some((id, content.terrain(id)))
            };
            let status = |name: &str| {
                let id = content.status_id(name)?;
                Some((id, content.status(id)))
            };
            content.room_effects = RoomEffects::parse_table(table, terrain, status)?;
        }
        content.load_factions(files)?;
        content.room_effects.check_factions(&content.factions)?;
        // Objects before creatures: an animated type is generated from its body's object.
        content.load_objects(files)?;
        // The armour hindrance (`[somatic]` of the spells' cost table) after the item classes.
        if let Some(text) = files.get_optional("data/spells.toml") {
            let somatic = somatic::parse("data/spells.toml", text, &content)?;
            if let Some(rules) = content.spell_rules.as_mut() {
                rules.somatic = somatic;
            }
        }
        content.check_armour_skills()?;
        // Stock after objects and skills: its rows name material groups and skills.
        content.stock = content.load_or_default(files)?;
        // The doors' pieces after the materials and the piece object.
        content.resolve_pieces(pieces)?;
        let ids = &content.material_ids;
        (content.factions)
            .resolve_gear(|name| ids.get(name).copied())
            .map_err(|m| ContentError::new("data/factions.toml", m))?;
        content.animated = Animated::parse(files, &content)?;
        // Chests before creatures: a mimic's band is its chest's, and its hold the band's; the
        // tuning too, a mimic's hide being the body rule's.
        content.chests = content.load_or_default(files)?;
        content.tuning = content.load_or_default(files)?;
        // A map step's time is its land's walk slowed by the tuning's map percent.
        content.time_map_steps();
        content.mimics = mimic::Mimics::parse(files, &content)?;
        content.load_creatures(files)?;
        spell_type::lay_immunities(&mut content);
        // A status's form names a creature type.
        content.resolve_forms()?;
        // A den's own population (an armoury's) names creatures.
        let mut room_effects = std::mem::take(&mut content.room_effects);
        let creature =
            |name: &str| (content.creature_id(name)).map(|c| (c, content.creature(c).unique));
        room_effects.resolve_populations(creature)?;
        content.room_effects = room_effects;
        // The music's performers name creatures and terrain (music/cues.toml, #2457).
        let mut music = std::mem::take(&mut content.music);
        music.resolve(|id| content.creature_id(id), |id| content.terrain_id(id));
        content.music = music;
        content.load_gems(files)?;
        // Recipes after stock, terrain, and gems: a stock part's materials must be the
        // profession's, and an ornament needs the result's ornament part.
        let settings = (files.get_optional(recipe::SETTINGS)).map(|text| (recipe::SETTINGS, text));
        content.recipes = recipe::parse(settings, files.table("recipes"), &content)?;
        // Unique items before everything that may place one (gear, shops, levels, kits, quests).
        content.uniques = unique::parse(files.table("uniques"), &content)?;
        content.load_gear()?;
        content.load_throws()?;
        content.load_summons()?;
        content.load_splits()?;
        content.load_drops(files)?;
        // Summon spells' pools, once every creature type is known.
        spell_def::resolve_summons(&mut content)?;
        spell_def::check_only_tags(&content).map_err(|m| ContentError::new("data/spells", m))?;
        content.shops = content.load_optional(files)?;
        let path = "data/effects.toml";
        if let Some(text) = files.get_optional(path) {
            content.effects = effect::parse(path, text, &content.particles)?;
        }
        // A terrain's flames are a burst effect's.
        for t in content.terrain_defs() {
            if let Some(id) = &t.flames
                && !(content.effects.iter()).any(|e| &e.id == id && e.shape == EffectShape::Burst)
            {
                return Err(ContentError::new(
                    "data/terrain/",
                    format!("terrain `{}`: `flames` names no burst effect `{id}`", t.id),
                ));
            }
        }
        // The spell glow names statuses and the spells that lay them.
        let path = "data/spell_glow.toml";
        if let Some(text) = files.get_optional(path) {
            content.spell_glow = spell_glow::parse(path, text, &content)?;
        }
        // The title scene names particle kinds.
        let path = "data/title.toml";
        if let Some(text) = files.get_optional(path) {
            content.title = Some(title::parse(path, text, &content)?);
        }
        let path = "data/pace.toml";
        if let Some(text) = files.get_optional(path) {
            content.pace = Some(pace::parse(path, text)?);
        }
        // The world's sway names statuses.
        let path = "data/sway.toml";
        if let Some(text) = files.get_optional(path) {
            content.view_sway = sway::parse(path, text, &content)?;
        }
        let path = "data/shape_light.toml";
        if let Some(text) = files.get_optional(path) {
            content.shape_light = shape_light::parse(path, text)?;
        }
        // The air names terrains.
        let path = "data/air_glow.toml";
        if let Some(text) = files.get_optional(path) {
            content.air_glow = air_glow::parse(path, text, &content)?;
        }
        let path = "data/fire_look.toml";
        if let Some(text) = files.get_optional(path) {
            content.fire_look = Some(fire_look::parse(path, text)?);
        }
        scroll::check_spells(&content).map_err(|m| ContentError::new("data/objects", m))?;
        talent::check_heirlooms(&content).map_err(|m| ContentError::new("data/talents", m))?;
        talent::check_trades(&content).map_err(|m| ContentError::new("data/talents", m))?;
        talent::check_slots(&content).map_err(|m| ContentError::new("data/talents", m))?;
        talent::check_kin(&content).map_err(|m| ContentError::new("data/talents", m))?;
        // The species tables after the creatures and the talents their kin names.
        content.load_species(files.get_optional("data/rules/polymorph.toml"))?;
        foes::check_carried(&content)?;
        spell_def::check_effects(&content).map_err(|m| ContentError::new("data/spells", m))?;
        breath::check_effects(&content)?;
        burst::check_effects(&content)?;
        let path = "data/traps.toml";
        if let Some(text) = files.get_optional(path) {
            let (traps, ids, rules) = trap::parse(path, text, &content)?;
            (content.traps, content.trap_ids) = (traps, ids);
            (content.trap_avoid, content.trap_disarm, content.trap_harm) = rules;
        }
        // Learning spells: mishaps name statuses and creatures.
        content.study = content.load_optional(files)?;
        content.mishaps = learning::parse(files.table("mishaps"), &content)?;
        // Miscasts: the table names statuses, creatures, and damage
        // types.
        content.miscast = content.load_optional(files)?;
        content.miscasts = miscast::parse(files.table("miscasts"), &content)?;
        for m in &content.miscasts {
            let seen = crate::lang::Template::Line(crate::lang::Line::parse(&m.seen));
            content.english.add_data_line(m.seen_key(), seen);
        }
        content.decipher = content.load_optional(files)?;
        content.encounters = content.load_or_default(files)?;
        content.mind_and_eyes = content.load_or_default(files)?;
        content.search = content.load_or_default(files)?;
        content.temper = content.load_or_default(files)?;
        content.gear_condition = content.load_or_default(files)?;
        content.steal = content.load_optional(files)?;
        content.surprise = content.load_optional(files)?;
        content.smite = content.load_optional(files)?;
        content.fletch = content.load_optional(files)?;
        content.salvage = content.load_optional(files)?;
        content.mend = content.load_optional(files)?;
        content.rigs = content.load_optional(files)?;
        content.forage = content.load_optional(files)?;
        content.lands = content.load_or_default(files)?;
        content.herbs = content.load_optional(files)?;
        content.feint = content.load_optional(files)?;
        content.pipe = content.load_optional(files)?;
        content.rage = content.load_optional(files)?;
        content.fire = content.load_optional(files)?;
        content.blood = content.load_optional(files)?;
        content.scorch = content.load_optional(files)?;
        content.stipend = content.load_optional(files)?;
        content.invest = content.load_optional(files)?;
        content.patron = content.load_optional(files)?;
        content.magic_worth = content.load_optional(files)?;
        content.restock = content.load_optional(files)?;
        content.intimidate = content.load_optional(files)?;
        content.mark = content.load_optional(files)?;
        content.songs = content.load_or_default(files)?;
        content.laws = content.load_optional(files)?;
        content.craving = content.load_optional(files)?;
        content.oaths = content.load_optional(files)?;
        content.ruin = content.load_or_default(files)?;
        content.swim = content.load_optional(files)?;
        content.webs = content.load_optional(files)?;
        content.ranged = content.load_or_default(files)?;
        content.prayer = content.load_optional(files)?;
        // After the faiths, the creatures (tags), and the statuses it names.
        content.piety = content.load_optional(files)?;
        content.allies = content.load_optional(files)?;
        content.stat_training = content.load_or_default(files)?;
        let (dialogues, lines) = dialogue::parse(files.table("dialogue"), &content)?;
        content.dialogues = dialogues;
        // English says every line of dialogue by its key.
        for (key, template) in lines {
            content.english.add_data_line(key, template);
        }
        content.load_hunger(files)?;
        profane::check_signatures(&content)?;
        // Outcome tables last of the rules' data: they name terrain,
        // statuses, objects, damage types, and spell effects; then the rooms that offer them.
        content.outcomes = OutcomeTables::parse(files.table("outcomes"), &content)?;
        potion::check_gambles(&content)?;
        prayer::check_wrath(&content)?;
        let lights = content.light_ids.clone();
        let outcomes = content.outcomes.clone();
        (content.room_effects).resolve_places(&outcomes, |name| lights.get(name).copied())?;
        // A scriptorium's loot and training name item classes (loaded with the objects) and skills.
        let mut rooms = std::mem::take(&mut content.room_effects);
        let skills = !content.skills().is_empty();
        rooms.resolve_lore(
            |n| content.item_class_id(n),
            (|n| content.skill_id(n), skills),
        )?;
        content.room_effects = rooms;

        let path = "data/legend.toml";
        let legend_file: LegendFile =
            toml::from_str(files.get(path)?).map_err(|e| ContentError::new(path, e.to_string()))?;
        let mut default_legend = BTreeMap::new();
        for (key, entry) in legend_file.legend {
            default_legend.insert(legend_char(path, &key)?, entry);
        }

        let path = "data/dungeons.toml";
        if let Some(text) = files.get_optional(path) {
            content.draw_odds =
                danger::DefaultsFile::parse(text).map_err(|m| ContentError::new(path, m))?;
        }
        let path = "data/generators.toml";
        if let Some(text) = files.get_optional(path) {
            content.generators =
                Some(GeneratorDefaults::parse(text).map_err(|m| ContentError::new(path, m))?);
        }
        // Before the levels, the vaults, and the branches: their seals are checked against the
        // marks.
        content.seals = content.load_optional(files)?;
        let mut seen: BTreeMap<String, &str> = BTreeMap::new();
        for (path, id, text) in files.in_dir("levels") {
            if let Some(first) = seen.insert(id.to_string(), path) {
                return Err(duplicate_id("level", id, path, first));
            }
            let level = level::parse_level(path, "level", id, text, &content, &default_legend)?;
            if !vault::parse_dungeons(path, text)?.is_empty() {
                return Err(ContentError::new(
                    path,
                    "`dungeons`: only a vault names where it stamps",
                ));
            }
            if !vault::parse_lands(path, text)?.is_empty() {
                return Err(ContentError::new(
                    path,
                    "`lands`: only a vault keeps to lands",
                ));
            }
            if vault::parse_turns(path, text)?.is_some() {
                return Err(ContentError::new(path, "`turns`: only a vault turns"));
            }
            if vault::parse_steading(path, text)? != (None, None) {
                return Err(ContentError::new(
                    path,
                    "`steading` and `ruin`: only a vault is part of a steading",
                ));
            }
            if vault::parse_danger(path, text)?.is_some() {
                return Err(ContentError::new(
                    path,
                    "`danger = { from, to }`: only a vault keeps to a range of dangers",
                ));
            }
            if let Some((at, _)) = level.loot.first() {
                return Err(ContentError::new(
                    path,
                    format!("`loot` at {at}: loot is rolled only in vaults"),
                ));
            }
            if let Some(group) = level.monsters.first() {
                return Err(ContentError::new(
                    path,
                    format!(
                        "`monsters` at {}: a monster pool is drawn only in vaults",
                        group.cells[0]
                    ),
                ));
            }
            let campaign = campaign::of_path(path).map(str::to_string);
            content.level_campaigns.insert(id.to_string(), campaign);
            content.levels.insert(id.to_string(), level);
        }
        if let Err((id, why)) = overworld::link_steadings(&mut content.levels, &content.terrain) {
            return Err(ContentError::new(&content.level_file(&id), why));
        }
        let paths: BTreeMap<String, String> = (content.levels.keys())
            .map(|id| (id.clone(), content.level_file(id)))
            .collect();
        content.burial_chains = burial::link_chains(&mut content.levels, |id| paths[id].clone())?;
        content.load_kits()?;
        content.load_background(files)?;
        // The companion's data names creatures, races, and the story's chapter.
        content.companions = content.load_optional(files)?;
        // The familiar's names creatures, races, and a hex spell.
        content.familiars = content.load_optional(files)?;
        // The crystals name objects, creature tags, and affix categories.
        content.crystals = content.load_optional(files)?;
        content.enchanting = content.load_optional(files)?;
        // Enchanting's recipes read its rules (their stat, steps, and warp): required with one.
        let enchants =
            (content.recipes.list.iter()).any(|r| matches!(r.uses, Some(RecipeUse::Enchant(_))));
        if enchants && content.enchanting.is_none() {
            return Err(ContentError::new(
                "data/rules/enchanting.toml",
                "the enchanting recipes need this file",
            ));
        }
        let mut seen: BTreeMap<String, &str> = BTreeMap::new();
        for (path, id, text) in files.in_dir("scenarios") {
            if let Some(first) = seen.insert(id.to_string(), path) {
                return Err(duplicate_id("scenario", id, path, first));
            }
            let mut scenario = ScenarioDef::parse(path, id, text)?;
            let err = |m: String| ContentError::new(path, format!("carry: {m}"));
            scenario.carry = object::parse_stacks(&scenario.carry_spec, &content).map_err(err)?;
            let err = |m: String| ContentError::new(path, format!("wield: {m}"));
            scenario.wield = object::parse_stacks(&scenario.wield_spec, &content).map_err(err)?;
            for name in &scenario.spells_spec {
                let spell = (content.spell_id(name)).ok_or_else(|| {
                    ContentError::new(path, format!("spells: unknown spell `{name}`"))
                })?;
                scenario.spells.push(spell);
            }
            scenario.campaign = campaign::of_path(path).map(str::to_string);
            content.scenarios.insert(id.to_string(), scenario);
        }
        let mut seen: BTreeMap<String, &str> = BTreeMap::new();
        for (path, id, text) in files.in_dir("vaults") {
            if path == "vaults/README.toml" {
                continue; // the authors' rules, comments only
            }
            if let Some(first) = seen.insert(id.to_string(), path) {
                return Err(duplicate_id("vault", id, path, first));
            }
            // Its range first: the level parser would refuse a bad one without saying why.
            let danger = vault::parse_danger(path, text)?.unwrap_or_default();
            let template = level::parse_level(path, "vault", id, text, &content, &default_legend)?;
            if template.burial.is_some() {
                return Err(ContentError::new(
                    path,
                    "`[burial]`: only a level is a burial ground",
                ));
            }
            let mut vault =
                Vault::new(template, &content).map_err(|m| ContentError::new(path, m))?;
            vault.campaign = campaign::of_path(path).map(str::to_string);
            vault.dungeons = vault::parse_dungeons(path, text)?;
            vault.turns = vault::parse_turns(path, text)?.unwrap_or(true);
            vault.lands = vault::parse_lands(path, text)?;
            let (steading, ruin) = vault::parse_steading(path, text)?;
            (vault.steading, vault.ruin) = (steading, ruin.unwrap_or(true));
            vault.danger = danger;
            content.vaults.push(vault);
        }
        content.load_dungeons(files)?;
        // After the branches: their `ores` are checked against the table.
        let path = "data/mining.toml";
        if let Some(text) = files.get_optional(path) {
            content.mining = Some(MiningRules::parse(path, text, &mut content)?);
        }
        content.fill_generic();
        for v in &content.vaults {
            (v.check_dungeons(&content)).map_err(|m| ContentError::new(&v.file(), m))?;
        }
        // The marks of the run: each with a stone every run keeps, in order (`seal_run.rs`).
        seal_run::check(&content)?;
        // A scenario outside every campaign (a test fixture) plays in its start level's.
        let loose: Vec<(String, Option<String>)> = (content.scenarios.values())
            .filter(|s| s.campaign.is_none())
            .map(|s| {
                let campaign = content.level_campaign(&s.start_level);
                (s.id.clone(), campaign.map(str::to_string))
            })
            .collect();
        for (id, campaign) in loose {
            if let Some(s) = content.scenarios.get_mut(&id) {
                s.campaign = campaign;
            }
        }
        content.quests = quest::parse(files.table("quests"), &content)?;
        content.guilds = guild::parse(files.table("guilds"), &content)?;
        content.towns = town::parse(files.table("towns"), &content)?;
        (content.endings, content.errands) = ending::parse(files.table("endings"), &content)?;
        // The epilogue's chapters name endings, unique creatures, and faiths.
        content.load_epilogue(files)?;

        content.encounter_tables = encounter::parse(files.table("encounters"), &content)?;
        // The particle masks name terrains, the placements creature tags.
        let mut particles = std::mem::take(&mut content.particles);
        particles.check_world(&content)?;
        content.particles = particles;
        // The event map names terrain, creature tags, effects, traps, statuses, and messages.
        let mut sounds = std::mem::take(&mut content.sounds);
        sounds.check_world(&content)?;
        content.sounds = sounds;
        content.ids = required::resolve(&content)?;
        data_line::add_all(&mut content)?;
        content.validate()?;
        content.check_topic_routes()?;
        content.check_campaigns()?;
        content.load_run_climates()?;
        // After the levels' own checks: it places checked levels.
        content.load_worlds(files)?;
        // Last: it reads the quests, the dungeons' populations, and the uniques.
        content.quest_objects = content.gather_quest_objects();
        files.check_all_read()?;
        Ok(content)
    }

    /// Rules file `T`, `None` without its file.
    fn load_optional<T: RulesFile>(&self, files: &ContentFiles) -> Result<Option<T>, ContentError> {
        (files.get_optional(T::PATH))
            .map(|text| T::parse(T::PATH, text, self))
            .transpose()
    }

    /// Rules file `T`, its default without its file.
    fn load_or_default<T: RulesFile + Default>(
        &self,
        files: &ContentFiles,
    ) -> Result<T, ContentError> {
        Ok(self.load_optional(files)?.unwrap_or_default())
    }

    /// The plural dictionary: `data/plurals.toml`, then each campaign's `data/plurals.toml`, in
    /// one (a word given two plurals is an error).
    fn load_plurals(&mut self, files: &ContentFiles) -> Result<(), ContentError> {
        let campaigns = files.campaign_order();
        let paths = std::iter::once("data/plurals.toml".to_string()).chain(
            (campaigns.iter()).map(|c| format!("{}/{c}/data/plurals.toml", campaign::CAMPAIGNS)),
        );
        for path in paths {
            if let Some(text) = files.get_optional(&path) {
                self.plurals
                    .add(text)
                    .map_err(|m| ContentError::new(&path, m.to_string()))?;
            }
        }
        Ok(())
    }
}
