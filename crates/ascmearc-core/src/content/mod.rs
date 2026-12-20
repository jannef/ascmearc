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
pub(crate) mod de;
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
#[cfg(test)]
mod level_reach_tests;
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
mod registry;
pub mod required;
mod resource;
mod restock;
mod rig;
mod rod;
mod room_cave;
mod room_effect;
#[cfg(test)]
mod room_homes_tests;
mod room_lore;
#[cfg(test)]
mod room_lore_tests;
#[cfg(test)]
mod room_temperature_tests;
mod room_treasury;
#[cfg(test)]
mod room_treasury_tests;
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
mod table;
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
mod traits;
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
    DEFAULT_SIGHT, Disarms, Hide, NORMAL_SPEED, NaturalAttack, OnEat, SkillGift, is_proper,
    possessive, the, the_start,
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
pub use item_class::{ItemClassDef, ItemClassId, MAX_ITEM_CLASSES};
pub use kit::{Keep, Kit, KitItem, KitLineSpec, RandomScrolls};
pub use lands::{
    Beast, Fen, FieldBlocks, FieldBounds, FieldLevels, FieldUses, LandDef, LandKind, Lands, Open,
    RiverBand, Rivers, Terraces, Woods,
};
pub use languages::{LanguageName, Shown};
pub use laws::{Law, LawRules};
pub use learning::{Band, Mishap, MishapEffect, ScribeRules, StudyRules, drawn_among};
pub use leaving::{Laid, Leaving};
pub(crate) use level::has_key_for;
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
    Dressing, Here, Offer, RoomEffectDef, RoomEffectId, RoomEffects, SpecialRoom, Swarm, Themes,
    Treasure,
};
pub use room_lore::RoomLoot;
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
pub use talent::{
    AnyWeaponSkill, Choice, FreeBlowTrigger, Need, Needs, ResourceCost, SongOn, SystemDef,
    SystemId, TalentActive, TalentBook, TalentDef, TalentEffect, TalentId, TreeDef, TreeId,
};
pub use temper::TemperRules;
pub use template::{TREE as TEMPLATE_TREE, TemplateDef, TemplateTable};
pub use terrain::{
    Breakable, Burn, BurnSpec, Catch, Form, Freeze, FreezeSpec, Noun, Seasons, ShadowShape,
    StairsDir, TerrainDef, TerrainId,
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
pub use traits::{TRAIT_TARGET, Trait, TraitDef, TraitId, TraitSet, Traits, spoken};
pub use trap::{Trap, TrapAvoid, TrapDef, TrapDisarm, TrapEffect, TrapHarm, TrapId, TrapNoise};
pub use tuning::{BodyRule, BodyRules, SkillBar, Tuning};
pub use unique::{
    Barefoot, CastPower, Firewalk, Keeps, Pilfer, Power, RoarPower, Shrive, UNIQUE, UniqueDef,
    Uniques, WeaponGrowth,
};
pub use unique_parley::Parley;
pub use unseen::Fading;
pub(crate) use unseen::fading;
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
    AirDef, Climate, LeavesDef, OverrideDef, SnowBand, SnowDef, WeatherDef, YearDef,
};
pub use webs::WebRules;
pub use world_data::{
    Fill, MARGIN, Placed, ROCK, SURFACE, SurfaceChunk, Watercourse, WorldDef, centred, parse_rock,
    rock_id,
};

pub use registry::Content;
use registry::Loaded;
pub use table::{Record, Ref, Table, TableId};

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

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LegendFile {
    legend: BTreeMap<String, LegendEntry>,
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
        let mut content =
            table::scope(|| Self::load_files(files)).map_err(|e| files.blame(e))?;
        content.take_mods(files);
        Ok(content)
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
