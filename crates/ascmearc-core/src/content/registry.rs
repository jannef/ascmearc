//! The one list of what a content set holds, in load order: `rules` (a [`Rules`] file: its
//! field, its load, and after `=>` its accessor), `table` (a [`Table`]: its field and, after
//! `=>`, the accessors for all rows, one row, and an id by name; a `do` step fills it), and `do`
//! (a step of the load in plain code, between them). A [`Ref`](super::table::Ref) names only
//! what is listed above its reader.

use super::table::{Rules, Table};
use super::*;

/// What one required file of [`Content`] holds, set as the load reads it: every loaded `Content`
/// has it, so it reads as a `T`.
#[derive(Clone, Debug)]
pub(super) struct Loaded<T>(Option<T>);

impl<T> Default for Loaded<T> {
    fn default() -> Self {
        Self(None)
    }
}

impl<T> From<T> for Loaded<T> {
    fn from(value: T) -> Self {
        Self(Some(value))
    }
}

impl<T> std::ops::Deref for Loaded<T> {
    type Target = T;

    fn deref(&self) -> &T {
        (self.0.as_ref()).expect("read by an earlier step of the load")
    }
}

impl<T> std::ops::DerefMut for Loaded<T> {
    fn deref_mut(&mut self) -> &mut T {
        (self.0.as_mut()).expect("read by an earlier step of the load")
    }
}

macro_rules! content {
    (
        $(#[$meta:meta])*
        pub struct Content { $($extra:tt)* }
        fn load_files($files:ident) -> $content:ident { $($body:tt)* }
    ) => {
        content!(@list { $(#[$meta])* } { $($extra)* } $files $content {} {} {} $($body)*);
    };
    (@list $meta:tt $extra:tt $files:ident $content:ident
        { $($field:tt)* } { $($get:tt)* } { $($load:tt)* }
        rules $name:ident: $ty:ty $(=> $acc:ident)?; $($rest:tt)*
    ) => {
        content!(@list $meta $extra $files $content
            { $($field)* pub(super) $name: Loaded<$ty>, }
            { $($get)* $(pub fn $acc(&self) -> &$ty { &self.$name })? }
            { $($load)* $content.$name = <$ty as Rules>::load($files, &$content)?.into(); }
            $($rest)*);
    };
    (@list $meta:tt $extra:tt $files:ident $content:ident
        { $($field:tt)* } { $($get:tt)* } $load:tt
        table $name:ident: $ty:ty $(=> $all:ident, $one:ident, $id:ident)?; $($rest:tt)*
    ) => {
        content!(@list $meta $extra $files $content
            { $($field)* pub(super) $name: Table<$ty>, }
            { $($get)* $(
                pub fn $all(&self) -> &[$ty] { &self.$name }
                pub fn $one(&self, id: <$ty as Record>::Id) -> &$ty { self.$name.get(id) }
                pub fn $id(&self, name: &str) -> Option<<$ty as Record>::Id> { self.$name.id(name) }
            )? }
            $load $($rest)*);
    };
    (@list $meta:tt $extra:tt $files:ident $content:ident $field:tt $get:tt { $($load:tt)* }
        do { $($step:tt)* } $($rest:tt)*
    ) => {
        content!(@list $meta $extra $files $content $field $get { $($load)* $($step)* } $($rest)*);
    };
    (@list { $(#[$meta:meta])* } { $($extra:tt)* } $files:ident $content:ident
        { $($field:tt)* } { $($get:tt)* } { $($load:tt)* }
    ) => {
        $(#[$meta])*
        pub struct Content { $($extra)* $($field)* }

        impl Content {
            $($get)*

            /// Reads every file, in the list's order.
            pub(super) fn load_files($files: &ContentFiles) -> Result<Self, ContentError> {
                $($load)*
            }
        }
    };
}

content! {
    /// All loaded and cross-validated content.
    ///
    /// Every single file the loader reads is required: a missing one is refused by its name
    /// (`ContentFiles::get`). A table (`data/<name>/`) may hold no file.
    #[derive(Debug, Default)]
    pub struct Content {
        pub(super) terrain: Vec<TerrainDef>,
        pub(super) terrain_ids: BTreeMap<String, TerrainId>,
        /// The terrain ice looks like, by the thinnest ice that looks like it (mm), thinnest first.
        pub(super) ice: Vec<(u16, TerrainId)>,
        pub(super) creatures: Vec<CreatureDef>,
        pub(super) creature_ids: BTreeMap<String, CreatureId>,
        /// Animated objects (`data/animated.toml`, `data/animated/`):
        /// their creature types are generated into [`Content::creatures`].
        pub(super) animated: Animated,
        /// Mimics (`data/mimics.toml`): a family generated into
        /// [`Content::creatures`] after the animated types.
        pub(super) mimics: mimic::Mimics,
        /// Damage types (`data/damage_types.toml`), in file order.
        pub(super) damage_types: Vec<DamageTypeDef>,
        pub(super) materials: Vec<MaterialDef>,
        pub(super) material_ids: BTreeMap<String, MaterialId>,
        /// Part names (`data/parts.toml`), in file order.
        pub(super) parts: Vec<PartDef>,
        /// Item classes, in the order item lists group by.
        pub(super) item_classes: Vec<ItemClassDef>,
        pub(super) objects: Vec<ObjectDef>,
        pub(super) object_ids: BTreeMap<String, ObjectId>,
        /// Grimoires (`data/grimoires.toml`): generated into
        /// [`Content::objects`] after every object file, one for each spell scroll.
        pub(super) grimoires: grimoire::Grimoires,
        /// Gem sizes, cuts, and ornaments (`data/gems.toml`).
        pub(super) gems: Loaded<Gems>,
        /// The professions' recipes (`data/recipes/<skill>/`, `data/recipes.toml`); none without them.
        pub(super) recipes: Recipes,
        /// Unique items (`data/uniques/`, each campaign's too).
        pub(super) uniques: Uniques,
        /// Every object any quest may ask for, gathered once at load ([`Content::quest_objects`]).
        pub(super) quest_objects: BTreeMap<Option<String>, BTreeSet<ObjectId>>,
        /// Equipment slots, in display order.
        pub(super) slots: Vec<SlotDef>,
        /// Trap types, in file order.
        pub(super) traps: Vec<TrapDef>,
        pub(super) trap_ids: BTreeMap<String, TrapId>,
        /// The chance of stepping onto a known trap unharmed (`[avoid]` in `data/traps.toml`).
        pub(super) trap_avoid: TrapAvoid,
        /// Disarming a known trap (`[disarm]` in `data/traps.toml`).
        pub(super) trap_disarm: TrapDisarm,
        /// What a trap's damage may be cut by (`[harm]` in `data/traps.toml`).
        pub(super) trap_harm: TrapHarm,
        /// Material drops by creature tag (`data/drops/`, `content/drops.rs`); each creature type's
        /// resolved rows are on it ([`CreatureDef::drops`]).
        pub(super) drops: Vec<TagDrops>,
        /// The campaigns' encounter tables (`campaigns/<id>/data/encounters/`), by campaign and id.
        pub(super) encounter_tables: Vec<EncounterTable>,
        /// What a wall a miner digs through gives (`data/mining.toml`).
        pub(super) mining: Loaded<MiningRules>,
        pub(super) factions: Factions,
        pub(super) lights: Vec<LightPreset>,
        /// The light slots (`data/lights.toml` `slots`).
        pub(super) light_slots: usize,
        pub(super) light_ids: BTreeMap<String, LightId>,
        pub(super) visions: Vec<VisionProfile>,
        pub(super) vision_ids: BTreeMap<String, usize>,
        /// In `data/sizes.toml` order.
        pub(super) sizes: Vec<SizeDef>,
        /// In `data/creature_rarities.toml` order.
        pub(super) creature_rarities: Vec<CreatureRarity>,
        /// The campaigns, in [`ContentFiles::campaign_order`].
        pub(super) campaigns: Vec<CampaignDef>,
        /// The declared creature traits (`data/traits/`).
        pub(super) traits: Traits,
        pub(super) levels: BTreeMap<String, LevelTemplate>,
        /// The campaign of each hand-made level: `None` for one outside every campaign.
        pub(super) level_campaigns: BTreeMap<String, Option<String>>,
        /// Each campaign's world (its `data/world.toml`, `world_data.rs`), in campaign order.
        pub(super) worlds: Vec<WorldDef>,
        /// The burial chains (`burial.rs`), each its levels from the churchyard
        /// down, by the chain's id.
        pub(super) burial_chains: BTreeMap<String, Vec<String>>,
        pub(super) scenarios: BTreeMap<String, ScenarioDef>,
        pub(super) dungeons: BTreeMap<String, DungeonDef>,
        /// The default odds of a draw, `data/dungeons.toml`'s
        /// `[defaults]`; `None` without them (then no area may give a danger).
        pub(super) draw_odds: Option<danger::Odds>,
        /// The generators' configured parameters, `data/generators.toml`.
        pub(super) generators: Loaded<GeneratorDefaults>,
        /// Sorted by id.
        pub(super) vaults: Vec<Vault>,
        /// `data/sky.toml`: the sky's frame and the moons.
        pub(super) sky: SkyDef,
        /// The climate of each scenario of a campaign with weather overrides
        /// ([`Content::climate_for`]).
        pub(super) run_climates: BTreeMap<String, Climate>,
        /// Particle kinds, masks, placements, and limits (`data/particles/`): presentation only.
        pub(super) particles: Particles,
        /// The sounds, their limits, and the mix's numbers (`data/sounds/`): presentation only.
        pub(super) sounds: Sounds,
        /// The pieces, compiled and packed (`music/`): presentation only.
        pub(super) music: Pieces,
        pub(super) skills: SkillBook,
        /// The faiths (`data/faiths/`): none without the files.
        pub(super) faiths: Faiths,
        /// The altars' kinds and weights (`data/altars.toml`).
        pub(super) altars: Loaded<Altars>,
        pub(super) races: Races,
        /// Every creature type's racial table, by type, derived at load (`content/species.rs`,
        /// `data/rules/polymorph.toml`): `None` for a type with a race, which uses the race's.
        pub(super) species: Vec<Option<RaceDef>>,
        /// How those tables were derived (`[derive]`), for the wiki.
        pub(super) species_rules: Loaded<SpeciesRules>,
        /// The actions a beast's body cannot take (`[beast]` of `data/rules/polymorph.toml`,
        /// `content/form.rs`).
        pub(super) beast_blocks: Vec<action::ActionKind>,
        /// The actions no temporary form can take (`[temporary]`, `content/form.rs`).
        pub(super) temporary_blocks: Vec<action::ActionKind>,
        /// Names offered to new characters, by race (`data/names.toml`): flavour, not fingerprinted.
        pub(super) names: Names,
        pub(super) classes: Vec<ClassDef>,
        pub(super) horoscope: Loaded<Horoscope>,
        /// Background stories (`data/background.toml`, `data/background/`).
        pub(super) background: Loaded<Background>,
        /// Spell effects, in `data/effects.toml` order: presentation only.
        pub(super) effects: Vec<EffectDef>,
        /// The glowing statuses (`data/spell_glow.toml`): presentation only.
        pub(super) spell_glow: SpellGlow,
        /// The scene behind the main menu (`data/title.toml`): presentation only.
        pub(super) title: Loaded<TitleScene>,
        /// How often a window draws (`data/pace.toml`): presentation only.
        pub(super) pace: Loaded<FramePace>,
        /// The whole view's sway (`data/sway.toml`): presentation only.
        pub(super) view_sway: ViewSway,
        /// Shape light (`data/shape_light.toml`): presentation only.
        pub(super) shape_light: ShapeLight,
        /// What the air holds and how it glows in the light (`data/air_glow.toml`): presentation
        /// only.
        pub(super) air_glow: AirGlow,
        /// How fire on the ground is drawn (`data/fire_look.toml`): presentation only.
        pub(super) fire_look: Loaded<FireLook>,
        pub(super) hunger: Loaded<HungerDef>,
        /// The corpse object of each creature type, by creature id (`None`: it leaves none).
        pub(super) corpses: Vec<Option<ObjectId>>,
        /// What weapon skill and style ranks teach (`data/weapon_abilities/`, the combat
        /// progression design §4), in path order.
        pub(super) weapon_abilities: Vec<WeaponAbility>,
        /// The spells' cost table (`data/spells.toml`).
        pub(super) spell_rules: Loaded<SpellRules>,
        /// What a failed study may bring (`data/mishaps/`), in path order.
        pub(super) mishaps: Vec<Mishap>,
        /// The miscast table (`data/miscasts/`), ordered by its totals.
        pub(super) miscasts: Vec<Miscast>,
        /// What rods do (`data/rod_effects/`), in path order.
        pub(super) rod_effects: Vec<RodEffect>,
        /// Spells (`data/spells/`), in path order; none without the files.
        pub(super) spells: Vec<SpellData>,
        /// The statuses `kind = "hex"` spells lay, in status order (computed from `spells`).
        pub(super) hex_statuses: Vec<StatusId>,
        /// Talents (`data/talents/`, its trees and systems too); none without the
        /// files.
        pub(super) talents: TalentBook,
        /// The profane gifts (`data/profane/`), talents of the
        /// `profane` tree too; none without the files or the talents.
        pub(super) profane: ProfaneTable,
        /// The templates (`data/templates/`, #3022), talents of the `template`
        /// tree too; none without the files or the talents.
        pub(super) templates: TemplateTable,
        /// Special rooms' effects (`data/room_effects/`).
        pub(super) room_effects: RoomEffects,
        /// What a place's ability draws (`data/outcomes/`), by id.
        pub(super) outcomes: OutcomeTables,
        /// Prefixes, suffixes, and how loot rolls them (`data/affixes.toml`).
        pub(super) affixes: Affixes,
        /// Unidentified scrolls' labels (`data/scroll_labels.toml`).
        pub(super) scroll_labels: Loaded<ScrollLabelDef>,
        /// Unidentified wands' labels (`data/wand_labels.toml`, the scroll labels' format).
        pub(super) wand_labels: Loaded<ScrollLabelDef>,
        /// Unidentified rods' labels (`data/rod_labels.toml`, the scroll labels' format).
        pub(super) rod_labels: Loaded<ScrollLabelDef>,
        /// Unidentified potions' labels (`data/potion_labels.toml`, the scroll labels' format, a word
        /// and the type's colour).
        pub(super) potion_labels: Loaded<ScrollLabelDef>,
        /// In `data/status/` order: most important first.
        pub(super) statuses: Vec<StatusDef>,
        /// Alternative resources (`data/resources.toml`), in file order.
        pub(super) resources: Vec<ResourceDef>,
        pub(super) status_ids: BTreeMap<String, StatusId>,
        pub(super) healing: Healing,
        /// In `data/diseases.toml` order.
        pub(super) diseases: Vec<DiseaseDef>,
        pub(super) disease_ids: BTreeMap<String, DiseaseId>,
        /// The status diseases show as ("Diseased"), with any disease.
        pub(super) disease_status: Option<StatusId>,
        /// What creatures say (`data/dialogue.toml`), in file order.
        pub(super) dialogues: Vec<Dialogue>,
        /// The plural dictionary (`data/plurals.toml` and each campaign's).
        pub(super) plurals: Plurals,
        /// English, which dumps and tests render the log in (`lang/en/`, `english.rs`).
        pub(super) english: english::English,
        /// The languages under `lang/` with a `lang.toml`: their names and files, and the one
        /// shown beside English, loaded (`languages.rs`).
        pub(super) languages: languages::Languages,
        /// What people ask of the player (`data/quests.toml`), in file order.
        pub(super) quests: Vec<QuestDef>,
        /// The ways a run ends other than by death (each campaign's `data/endings/`), in table
        /// order.
        pub(super) endings: Vec<EndingDef>,
        /// Guilds and their ranks (`data/guilds/`, each campaign's too), in table order.
        pub(super) guilds: Vec<GuildDef>,
        /// Towns and the goodwill their quests earn (each campaign's `data/towns/`), in table order.
        pub(super) towns: Vec<TownDef>,
        /// Each campaign's errand, the quest log's first entry (its `data/endings/`), in table order.
        pub(super) errands: Vec<ErrandDef>,
        /// The ids the engine names in code, resolved at load (`content/required.rs`).
        pub(super) ids: RequiredIds,
        /// The mods laid over the files it was loaded from, in order (`content/mods.rs`, #1731).
        pub(super) mods: Vec<ModStamp>,
        /// Those of them that are not text mods: the ones saves and replays record (#1892).
        pub(super) content_mods: Vec<ModStamp>,
        /// A hash of the content files those mods supplied (not their text), for the fingerprint.
        pub(super) mod_digest: u64,
    }

    fn load_files(files) -> content {
        do {
            files.read.borrow_mut().clear();
            let mut content = Content {
                campaigns: campaign::parse(files)?,
                ..Content::default()
            };
            content.traits = Traits::load(files)?;
            content.load_plurals(files)?;
            content.load_english(files)?;
            content.load_languages(files)?;
        }
        rules calendar: Calendar => calendar;
        do {
            let path = "data/sky.toml";
            let text = files.get(path)?;
            content.sky = sky::parse(path, text)?;
            // The particle kinds: terrain, creatures, objects, effects, and weathers place them.
            content.particles = particles::load(files)?;
            content.sounds = sound::load(files)?;
            content.music = music::load(files, &content.sounds)?;
        }
        rules climate: Climate => climate;
        rules actions: ActionCosts => action_costs;
        rules weapon_skills: WeaponSkillTable => weapon_skills;
        do {
            content.load_lights(files)?;
            content.load_vision(files)?;
            let path = "data/sizes.toml";
            let text = files.get(path)?;
            content.sizes = size::parse(path, text)?;
            let path = "data/creature_rarities.toml";
            let text = files.get(path)?;
            content.creature_rarities = creature_rarity::parse(path, text)?;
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
            let text = files.get(path)?;
            content.damage_types = damage_type::parse(path, text)?;
            let path = "data/scroll_labels.toml";
            let text = files.get(path)?;
            content.scroll_labels = ScrollLabelDef::parse(path, text)?.into();
            let path = "data/wand_labels.toml";
            let text = files.get(path)?;
            content.wand_labels = ScrollLabelDef::parse(path, text)?.into();
            let path = "data/rod_labels.toml";
            let text = files.get(path)?;
            content.rod_labels = ScrollLabelDef::parse(path, text)?.into();
            let path = "data/potion_labels.toml";
            let text = files.get(path)?;
            content.potion_labels = ScrollLabelDef::parse(path, text)?.into();
        }
        rules stances: Stances => stances;
        do {
            stance::check_styles(&content.stances, &content.weapon_skills)?;
            // Faiths before the races, which name them.
            content.load_faiths(files)?;
            let path = "data/races.toml";
            let text = files.get(path)?;
            content.races = Races::parse(path, text, &content)?;
            let path = "data/names.toml";
            let text = files.get(path)?;
            content.names = Names::parse(path, text, &content)?;
            // The class table: optional, so fixtures may go without.
            if files.table("classes").next().is_some() {
                content.classes = ClassDef::parse(files.table("classes"), &content)?;
                for class in &content.classes {
                    class.check_races(&content.races().list)?;
                }
            }
            // The races' faiths, and the classes' narrowing of them.
            content.resolve_faiths()?;
        }
        rules alignment: AlignmentRules => alignment;
        rules experience: Experience => experience;
        do {
            // Statuses before talents, which may name them (a cooldown, a critical's status).
            content.load_statuses(files)?;
            // Resources before talents, whose actives may cost them.
            let path = "data/resources.toml";
            let text = files.get(path)?;
            content.resources = resource::parse(path, text, &content)?;
            // The kinds of creature before the affixes, whose banes are made one per kind.
        }
        rules foes: FoeRules;
        do {
            // The affix table: optional, so loot without it is always normal. After lights, skills,
            // damage types, and resources, which its affixes name.
            if files.table("affixes").next().is_some() {
                content.affixes = affix::parse(files.table("affixes"), &content)?;
            }
            // The loot sources, which name nothing: every item found or made reads its row.
        }
        rules loot_sources: LootSources => loot_sources;
        do {
            // The purse table, which names nothing: every source of coins and gems reads its row.
        }
        rules purses: Purses => purses;
        do {
            content.check_follows_end()?;
            // Spells after damage types and statuses, which they name.
            let path = "data/spells.toml";
            let rules = (path, files.get(path)?);
            let table = files.table("spells").filter(|(p, _)| *p != path);
            let (rules, spells) = spell_def::parse(rules, table, &content)?;
            (content.spell_rules, content.spells) = (rules.into(), spells);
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
            let text = files.get(path)?;
            let mut horoscope = Horoscope::parse(path, text)?;
            horoscope::resolve_flavour(&mut horoscope, |name| content.light_id(name))?;
            horoscope::resolve_seasons(&mut horoscope, &content.calendar)?;
            content.horoscope = horoscope.into();
            // The signs' gifts are talents, and talents may ask for a sign: checked both ways.
            horoscope::check_talents(&content.horoscope, &content.talents)?;
            let pieces = content.load_terrain(files)?;
            content.talents.check_terrain(&content)?;
            // Altars after the terrain, the lights, and the faiths, which they name.
            content.load_altars(files)?;
            content.load_diseases(files)?;
            let table: Vec<_> = files.table("room_effects").collect();
            if !table.is_empty() {
                content.room_effects = RoomEffects::parse_table(table, &content)?;
            }
            content.load_factions(files)?;
            content.room_effects.check_factions(&content.factions)?;
            // Objects before creatures: an animated type is generated from its body's object.
            content.load_objects(files)?;
            // The armour hindrance (`[somatic]` of the spells' cost table) after the item classes.
            let path = "data/spells.toml";
            content.spell_rules.somatic = somatic::parse(path, files.get(path)?, &content)?;
            content.check_armour_skills()?;
            // Stock after objects and skills: its rows name material groups and skills.
        }
        rules stock: Stock => stock;
        do {
            // The doors' pieces after the materials and the piece object.
            content.resolve_pieces(pieces)?;
            let ids = &content.material_ids;
            (content.factions)
                .resolve_gear(|name| ids.get(name).copied())
                .map_err(|m| ContentError::new("data/factions.toml", m))?;
            content.animated = Animated::parse(files, &content)?;
            // Chests before creatures: a mimic's band is its chest's, and its hold the band's; the
            // tuning too, a mimic's hide being the body rule's.
        }
        rules chests: ChestRules => chests;
        rules tuning: Tuning => tuning;
        do {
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
            let settings = (recipe::SETTINGS, files.get(recipe::SETTINGS)?);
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
        }
        rules shops: Shops => shops;
        do {
            let path = "data/effects.toml";
            let text = files.get(path)?;
            content.effects = effect::parse(path, text, &content.particles)?;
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
            let text = files.get(path)?;
            content.spell_glow = spell_glow::parse(path, text, &content)?;
            // The title scene names particle kinds.
            let path = "data/title.toml";
            let text = files.get(path)?;
            content.title = title::parse(path, text, &content)?.into();
            let path = "data/pace.toml";
            let text = files.get(path)?;
            content.pace = pace::parse(path, text)?.into();
            // The world's sway names statuses.
            let path = "data/sway.toml";
            let text = files.get(path)?;
            content.view_sway = sway::parse(path, text, &content)?;
            let path = "data/shape_light.toml";
            let text = files.get(path)?;
            content.shape_light = shape_light::parse(path, text)?;
            // The air names terrains.
            let path = "data/air_glow.toml";
            let text = files.get(path)?;
            content.air_glow = air_glow::parse(path, text, &content)?;
            let path = "data/fire_look.toml";
            let text = files.get(path)?;
            content.fire_look = fire_look::parse(path, text)?.into();
            scroll::check_spells(&content).map_err(|m| ContentError::new("data/objects", m))?;
            talent::check_heirlooms(&content).map_err(|m| ContentError::new("data/talents", m))?;
            talent::check_trades(&content).map_err(|m| ContentError::new("data/talents", m))?;
            talent::check_slots(&content).map_err(|m| ContentError::new("data/talents", m))?;
            // The species tables after the creatures and the talents their kin names.
            content.load_species(files.get("data/rules/polymorph.toml")?)?;
            spell_def::check_effects(&content).map_err(|m| ContentError::new("data/spells", m))?;
            breath::check_effects(&content)?;
            burst::check_effects(&content)?;
            let path = "data/traps.toml";
            let text = files.get(path)?;
            let (traps, ids, rules) = trap::parse(path, text, &content)?;
            (content.traps, content.trap_ids) = (traps, ids);
            (content.trap_avoid, content.trap_disarm, content.trap_harm) = rules;
            // Learning spells: mishaps name statuses and creatures.
        }
        rules study: StudyRules => study_rules;
        do {
            content.mishaps = learning::parse(files.table("mishaps"), &content)?;
            // Miscasts: the table names statuses, creatures, and damage
            // types.
        }
        rules miscast: MiscastRules => miscast_rules;
        do {
            content.miscasts = miscast::parse(files.table("miscasts"), &content)?;
            for m in &content.miscasts {
                let seen = crate::lang::Template::Line(crate::lang::Line::parse(&m.seen));
                content.english.add_data_line(m.seen_key(), seen);
            }
        }
        rules decipher: DecipherRules => decipher;
        rules encounters: EncounterRules => encounters;
        rules search: SearchRules => search;
        rules temper: TemperRules => temper;
        rules gear_condition: GearConditions => gear_condition;
        rules steal: StealRules => steal;
        rules surprise: SurpriseRules => surprise;
        rules fletch: FletchRules => fletch;
        rules salvage: SalvageRules => salvage;
        rules mend: MendRules => mend;
        rules rigs: RigRules => rigs;
        rules forage: ForageRules => forage;
        rules lands: Lands => lands;
        rules herbs: HerbRules => herbs;
        rules feint: FeintRules => feint;
        rules pipe: PipeRules => pipe;
        rules rage: RageRules => rage_rules;
        rules fire: FireRules => fire;
        rules blood: BloodRules => blood;
        rules scorch: CharRules => scorch;
        rules stipend: StipendRules => stipend;
        rules invest: InvestRules => invest;
        rules patron: PatronRules => patron;
        rules magic_worth: MagicWorth => magic_worth;
        rules restock: RestockRules => restock;
        rules intimidate: IntimidateRules => intimidate;
        rules mark: MarkingRules => mark;
        rules songs: Songs => songs;
        rules laws: LawRules => laws;
        rules craving: CravingRules => craving;
        rules oaths: OathRules => oaths;
        rules ruin: RuinRules => ruin;
        rules swim: SwimRules => swim;
        rules webs: WebRules => webs;
        rules ranged: RangedRules => ranged;
        rules prayer: PrayerRules => prayer;
        do {
            // After the faiths, the creatures (tags), and the statuses it names.
        }
        rules piety: PietyRules;
        rules allies: AllyRules => allies;
        rules stat_training: StatTraining => stat_training;
        do {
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
            // A scriptorium's loot names an item class (loaded with the objects).
            let mut rooms = std::mem::take(&mut content.room_effects);
            rooms.resolve_loot(|n| content.item_class_id(n))?;
            content.room_effects = rooms;

            let path = "data/legend.toml";
            let legend_file: LegendFile =
                toml::from_str(files.get(path)?).map_err(|e| ContentError::new(path, e.to_string()))?;
            let mut default_legend = BTreeMap::new();
            for (key, entry) in legend_file.legend {
                default_legend.insert(legend_char(path, &key)?, entry);
            }

            let path = "data/dungeons.toml";
            let text = files.get(path)?;
            content.draw_odds =
                danger::DefaultsFile::parse(text).map_err(|m| ContentError::new(path, m))?;
            let path = "data/generators.toml";
            let text = files.get(path)?;
            content.generators = GeneratorDefaults::parse(text)
                .map_err(|m| ContentError::new(path, m))?
                .into();
            // Before the levels, the vaults, and the branches: their seals are checked against the
            // marks.
        }
        rules seals: SealRules => seals;
        do {
            let mut seen: BTreeMap<String, &str> = BTreeMap::new();
            for (path, id, text) in files.in_dir("levels") {
                if let Some(first) = seen.insert(id.to_string(), path) {
                    return Err(duplicate_id("level", id, path, first));
                }
                let (level, vault) =
                    level::parse_level(path, "level", id, text, &content, &default_legend)?;
                if !vault.dungeons.is_empty() {
                    return Err(ContentError::new(
                        path,
                        "`dungeons`: only a vault names where it stamps",
                    ));
                }
                if !vault.lands.is_empty() {
                    return Err(ContentError::new(
                        path,
                        "`lands`: only a vault keeps to lands",
                    ));
                }
                if vault.turns.is_some() {
                    return Err(ContentError::new(path, "`turns`: only a vault turns"));
                }
                if (vault.steading, vault.ruin) != (None, None) {
                    return Err(ContentError::new(
                        path,
                        "`steading` and `ruin`: only a vault is part of a steading",
                    ));
                }
                if vault.danger.is_some() {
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
        }
        rules companions: CompanionRules => companions;
        do {
            // The familiar's names creatures, races, and a hex spell.
        }
        rules familiars: FamiliarRules => familiars;
        do {
            // The crystals name objects, creature tags, and affix categories.
        }
        rules crystals: Crystals => crystals;
        rules enchanting: EnchantingRules => enchanting;
        do {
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
                let (template, fields) =
                    level::parse_level(path, "vault", id, text, &content, &default_legend)?;
                if template.burial.is_some() {
                    return Err(ContentError::new(
                        path,
                        "`[burial]`: only a level is a burial ground",
                    ));
                }
                let mut vault =
                    Vault::new(template, &content).map_err(|m| ContentError::new(path, m))?;
                vault.campaign = campaign::of_path(path).map(str::to_string);
                vault.dungeons = fields.dungeons;
                vault.turns = fields.turns.unwrap_or(true);
                vault.lands = fields.lands;
                (vault.steading, vault.ruin) = (fields.steading, fields.ruin.unwrap_or(true));
                vault.danger = fields.danger.unwrap_or_default();
                content.vaults.push(vault);
            }
            content.load_dungeons(files)?;
            // After the branches: their `ores` are checked against the table.
            let path = "data/mining.toml";
            let text = files.get(path)?;
            content.mining = MiningRules::parse(path, text, &mut content)?.into();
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
    }
}
