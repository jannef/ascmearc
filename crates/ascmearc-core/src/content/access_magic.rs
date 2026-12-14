//! Content's accessors for magic: spells and their rules, learning and miscasts, crystals and
//! enchanting, rods, and spell effects.

use super::{
    AirGlow, Content, Crystals, DamageTypeId, DecipherRules, EffectDef, EnchantingRules, FireLook,
    FramePace, Highlights, Miscast, MiscastRules, Mishap, RodEffect, ShapeLight, SpellData,
    SpellGlow, SpellId, SpellRules, SpellType, StatusId, StudyRules, TitleScene, ViewSway,
};

impl Content {
    /// The spells' cost table (`data/spells.toml`): none without the file.
    pub fn spell_rules(&self) -> Option<&SpellRules> {
        self.spell_rules.as_ref()
    }

    /// What every spell of damage type `kind` does beyond its damage (`[types]` in
    /// `data/spells.toml`): none for a type without an entry.
    pub fn spell_type(&self, kind: Option<DamageTypeId>) -> Option<&SpellType> {
        self.spell_rules.as_ref()?.types.get(&kind?)
    }

    /// The study check and its time (`data/study.toml`): none without it,
    /// and then nothing can be studied.
    pub fn study_rules(&self) -> Option<&StudyRules> {
        self.study.as_ref()
    }

    /// The check of reading a scroll (`data/rules/decipher.toml`): none without
    /// it, and then every scroll simply reads.
    pub fn decipher(&self) -> Option<&DecipherRules> {
        self.decipher.as_ref()
    }

    /// The magic crystals' colours (`data/crystals.toml`): none without it, and then no crystal
    /// is caught or consumed.
    pub fn crystals(&self) -> Option<&Crystals> {
        self.crystals.as_ref()
    }

    /// Enchanting's numbers (`data/rules/enchanting.toml`): none without it, and then salvage makes
    /// no affix checks.
    pub fn enchanting(&self) -> Option<&EnchantingRules> {
        self.enchanting.as_ref()
    }

    /// What a failed study may bring (`data/mishaps/`), in path order.
    pub fn mishaps(&self) -> &[Mishap] {
        &self.mishaps
    }

    /// The Spellcraft check every cast makes (`data/miscast.toml`): none without it, and then no
    /// cast miscasts.
    pub fn miscast_rules(&self) -> Option<&MiscastRules> {
        self.miscast.as_ref()
    }

    /// The miscast table (`data/miscasts/`), ordered by its totals.
    pub fn miscasts(&self) -> &[Miscast] {
        &self.miscasts
    }

    /// What rods do (`data/rod_effects/`), in path order: a [`Rod`]'s `effect` is an index.
    pub fn rod_effects(&self) -> &[RodEffect] {
        &self.rod_effects
    }

    /// Rod effect `index` (a [`Rod`]'s `effect`).
    pub fn rod_effect(&self, index: usize) -> &RodEffect {
        &self.rod_effects[index]
    }

    /// The index of rod effect `id`, if there is one.
    pub fn rod_effect_index(&self, id: &str) -> Option<usize> {
        self.rod_effects.iter().position(|e| e.id == id)
    }

    /// The spells (`data/spells/`), in path order: a [`SpellId`] is an index.
    pub fn spells(&self) -> &[SpellData] {
        &self.spells
    }

    pub fn spell(&self, id: SpellId) -> &SpellData {
        &self.spells[usize::from(id.0)]
    }

    /// The statuses a hex lays: those of every `kind = "hex"` spell,
    /// in status order. An actor with one of them is "under a hex" (the witch's Cackle reads it,
    /// `world/classes/witch.rs`).
    pub fn hex_statuses(&self) -> &[StatusId] {
        &self.hex_statuses
    }

    /// Every spell, lowest difficulty first, each difficulty in path order (the abilities menu's
    /// order).
    pub fn spells_by_difficulty(&self) -> Vec<SpellId> {
        let mut ids: Vec<SpellId> = (0..self.spells.len())
            .filter_map(|i| u16::try_from(i).ok().map(SpellId))
            .collect();
        ids.sort_by_key(|&id| (self.spell(id).difficulty, id));
        ids
    }

    pub fn spell_id(&self, name: &str) -> Option<SpellId> {
        let i = self.spells.iter().position(|s| s.id == name)?;
        Some(SpellId(u16::try_from(i).ok()?))
    }

    /// The spell effects of `data/effects.toml`, in file order (none without the file).
    /// Presentation only: no rule reads them.
    pub fn effects(&self) -> &[EffectDef] {
        &self.effects
    }

    /// The glowing statuses of `data/spell_glow.toml` (none without the file): the renderer makes
    /// their bearers' glyphs glow. Presentation only.
    pub fn spell_glow(&self) -> &SpellGlow {
        &self.spell_glow
    }

    /// The scene behind the main menu (`data/title.toml`; none without the file). Presentation
    /// only.
    pub fn title(&self) -> Option<&TitleScene> {
        self.title.as_ref()
    }

    /// How often a window draws, by the graphics quality (`data/pace.toml`; none without the
    /// file). Presentation only.
    pub fn pace(&self) -> Option<&FramePace> {
        self.pace.as_ref()
    }

    /// How the whole map view sways while the player reels or is under water (`data/sway.toml`;
    /// nothing sways without the file). Presentation only.
    pub fn view_sway(&self) -> &ViewSway {
        &self.view_sway
    }

    /// How much each scene's lit glyphs are lit by their shape (`data/shape_light.toml`; not
    /// at all without the file). Presentation only.
    pub fn shape_light(&self) -> &ShapeLight {
        &self.shape_light
    }

    /// How shine becomes painted highlights (`data/highlights.toml`; none without the file).
    /// Presentation only.
    pub fn highlights(&self) -> &Highlights {
        &self.highlights
    }

    /// What the air holds and how it glows in the light (`data/air_glow.toml`; nothing without
    /// the file). Presentation only.
    pub fn air_glow(&self) -> &AirGlow {
        &self.air_glow
    }

    /// How fire on the ground is drawn finer than a cell (`data/fire_look.toml`; whole cells
    /// at the turn's end without the file). Presentation only.
    pub fn fire_look(&self) -> Option<&FireLook> {
        self.fire_look.as_ref()
    }

    /// The spell effect with id `id`.
    pub fn effect(&self, id: &str) -> Option<&EffectDef> {
        self.effects.iter().find(|e| e.id == id)
    }
}
