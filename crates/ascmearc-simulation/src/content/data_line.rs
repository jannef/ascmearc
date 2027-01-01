//! The narrator's lines of data (`docs/dev/localization.md` "Lines of data"): each is said by its
//! key, never its text, and English is the data itself, added here by key once the content is
//! loaded ([`add_all`]). A key is the entity's kind, its id, and the field's path in its file
//! (`status:bleeding.start`, `creature:troll.on_eat.message`,
//! `level:ceaptun.arrival`); a rules file's line is the file's stem and the line's path in it
//! (`hunger:corpses.skills.spellcraft.learn`, `familiars:arrives.cat`, `laws:eat.first`), a row
//! of its arrays named by the id that tells it apart (`craving:threshold.<talent>.message`). Each
//! function here gives one key, so the loader and the `say` site agree. None of these lines names
//! a role but a name kept in a save ([`saved_names`]: a shop's sign names its `keeper`, a burial
//! ground's epitaph its dead): a fragment (a charm's `message`, a creature's `depart`, a
//! familiar's arrival) is said inside a template of `messages/allies.toml`, which names the one
//! it is about.

use super::{Content, ContentError, StatusDef, TalentDef, TalentEffect, TalentId};
use super::{OutcomeDef, QuestId, RoomEffectDef};
use crate::alignment::Band;
use crate::lang::{Arg, Line, Msg, Template};
use crate::talent::SlotEffect;
use crate::talent::{MovementEffect, WarmthBand};

/// The line of data at `key`, said alone and naming no one.
pub fn said(key: String) -> Msg {
    crate::lang::data_line(Arg::said(key))
}

/// A status's `start` line, or its first stage where `stages` gives it (the data gives one or
/// the other).
pub fn status_start(def: &StatusDef) -> String {
    match def.stages.is_empty() {
        true => format!("status:{}.start", def.id),
        false => format!("status:{}.stages.0", def.id),
    }
}

/// A status's `end` line.
pub fn status_end(def: &StatusDef) -> String {
    format!("status:{}.end", def.id)
}

/// A status's line for degree `degree` (1 and up), its `stages[degree - 1]`.
pub fn status_stage(def: &StatusDef, degree: usize) -> String {
    format!("status:{}.stages.{}", def.id, degree.saturating_sub(1))
}

/// A status's Heal line: its `treat.made`, else its `treat.failed`.
pub fn status_treat(def: &StatusDef, made: bool) -> String {
    let field = if made { "made" } else { "failed" };
    format!("status:{}.treat.{field}", def.id)
}

/// A disease's `recovered` line.
pub fn disease_recovered(id: &str) -> String {
    format!("disease:{id}.recovered")
}

/// What eating creature `id`'s fresh corpse says (`on_eat.message`).
pub fn on_eat(id: &str) -> String {
    format!("creature:{id}.on_eat.message")
}

/// Creature `id`'s departure as an ally whose time ran out ("fades away"), its `depart`.
pub fn depart(id: &str) -> String {
    format!("creature:{id}.depart")
}

/// What a unique item `id` tells its wearer as its power works (`power.message`): a Ward's as it
/// wards off a status, a Negate's as a hit comes to nothing.
pub fn ward(id: &str) -> String {
    format!("unique:{id}.power.message")
}

/// A flask `id`'s words as it shatters (`throw.words`).
pub fn flask_words(id: &str) -> String {
    format!("object:{id}.throw.words")
}

/// A charm spell `id`'s words as it takes hold (`effect.charm.message`), or as it ends (`ends`).
pub fn charm(id: &str, ends: bool) -> String {
    let field = if ends { "ends" } else { "message" };
    format!("spell:{id}.effect.charm.{field}")
}

/// How a familiar of creature `id` arrives (`familiars.toml`'s `[arrives]`).
pub fn familiar_arrives(id: &str) -> String {
    format!("familiars:arrives.{id}")
}

/// What a corpse teaching skill `skill` says (`hunger.toml`'s `[corpses.skills]`): `learn` the
/// first time, else `rise`.
pub fn skill_gift(skill: &str, learn: bool) -> String {
    let field = if learn { "learn" } else { "rise" };
    format!("hunger:corpses.skills.{skill}.{field}")
}

/// Alignment band `band`'s `rise` (`rise` true) or `fall` line (`alignment.toml`'s `[[band]]`).
pub fn alignment_band(band: Band, rise: bool) -> String {
    let field = if rise { "rise" } else { "fall" };
    format!("alignment:band.{}.{field}", band.id())
}

/// The craving's line at `path` (`first`, `again.message`, `surrender.first`; `craving.toml`).
pub fn craving(path: &str) -> String {
    format!("craving:{path}")
}

/// The message of the craving's `[[threshold]]` row that gives `talent`.
pub fn craving_threshold(content: &Content, talent: TalentId) -> String {
    let talent = &content.talents().get(talent).id;
    format!("craving:threshold.{talent}.message")
}

/// Law `law`'s (`eat`, `summon`) `first` line (`laws.toml`).
pub fn law_first(law: &str) -> String {
    format!("laws:{law}.first")
}

/// The message of the oath's `[[band]]` that gives `talent` (`oaths.toml`).
pub fn oath_band(content: &Content, talent: TalentId) -> String {
    let talent = &content.talents().get(talent).id;
    format!("oaths:band.{talent}.message")
}

/// Profane gift `gift`'s `field` (`line`, `undone`, `instead`).
pub fn profane(gift: &str, field: &str) -> String {
    format!("profane:{gift}.{field}")
}

/// Template `template`'s `field` (`line`, `undone`).
pub fn template(template: &str, field: &str) -> String {
    format!("template:{template}.{field}")
}

/// The `slower` (`slower` true) or `faster` line of band `band` (from 0) of talent `talent`'s
/// `temperature_speed` effect (cold blood).
pub fn warmth(talent: &str, band: usize, slower: bool) -> String {
    let field = if slower { "slower" } else { "faster" };
    format!("talent:{talent}.effects.temperature_speed.bands.{band}.{field}")
}

/// The bands of every `temperature_speed` of talent `def`, its `while` effects' too.
pub fn warmth_bands(def: &TalentDef) -> impl Iterator<Item = &[WarmthBand]> {
    def.all_effects().filter_map(|effect| match effect {
        TalentEffect::Movement(MovementEffect::TemperatureSpeed { bands }) => {
            Some(bands.as_slice())
        }
        _ => None,
    })
}

// Crafting.

/// Profession `skill`'s `fumbled` (`fumbled` true) or `failed` line (`recipes.toml`'s
/// `[[profession]]`).
pub fn profession(skill: &str, fumbled: bool) -> String {
    let field = if fumbled { "fumbled" } else { "failed" };
    format!("recipes:profession.{skill}.{field}")
}

/// Profession `skill`'s `description` (`recipes.toml`'s `[[profession]]`): its abilities-menu
/// row's line ("Your recipes as a brewer of potions.").
pub fn profession_description(skill: &str) -> String {
    format!("recipes:profession.{skill}.description")
}

/// Profession `skill`'s `verb` (`recipes.toml`'s `[[profession]]`): the craft dialog's verb
/// ("Brew").
pub fn profession_verb(skill: &str) -> String {
    format!("recipes:profession.{skill}.verb")
}

/// Rig `id`'s `snaps` (`snaps` true) or `made` line (`rigs.toml`'s `[[rig]]`).
pub fn rig(id: &str, snaps: bool) -> String {
    let field = if snaps { "snaps" } else { "made" };
    format!("rigs:rig.{id}.{field}")
}

/// A hand-made level `id`'s `arrival` line.
fn level_arrival(id: &str) -> String {
    format!("level:{id}.arrival")
}

/// A branch `id`'s `arrival` line, said on its first level.
fn dungeon_arrival(id: &str) -> String {
    format!("dungeon:{id}.arrival")
}

/// The key of the arrival line level `id` says ([`Content::arrival`]), if it has one.
pub fn arrival(content: &Content, id: &str) -> Option<String> {
    arrival_of(content, id).map(|(key, _)| key)
}

/// The arrival line of level `id` with its key: a hand-made level's own, else its branch's on the
/// branch's first level. An entrance drawn by hand may have one of its own; the branch's is then
/// that of the floor under it.
pub(super) fn arrival_of<'a>(content: &'a Content, id: &str) -> Option<(String, &'a str)> {
    let greets = |id: &str| content.drawn(id).filter(|map| map.arrival.is_some());
    if let Some(level) = content.levels.named(id).or_else(|| greets(id)) {
        return Some((level_arrival(&level.id), level.arrival.as_deref()?));
    }
    let (def, depth) = content.branch_level(id)?;
    let from = def.first() + u32::from(greets(&def.first_id()).is_some());
    let line = def.arrival.as_deref().filter(|_| depth == from)?;
    Some((dungeon_arrival(&def.id), line))
}

// The magic's lines: a spell's look, a miscast's and a mishap's message, a ruin
// row's words, and a reprieve's; a risen corpse's berserk line.

/// Spell `id`'s `[spell.cast]` `message` (its `look.message`), said as it is cast.
pub fn spell_cast(id: &str) -> String {
    format!("spell:{id}.cast.message")
}

/// Spell `id`'s `rise` `berserk_message`, said in place of its cast message when the corpse
/// rises berserk.
pub fn rise_berserk(id: &str) -> String {
    format!("spell:{id}.effect.rise.berserk_message")
}

/// Miscast `id`'s `message`, said to the player who miscast.
pub fn miscast_message(id: &str) -> String {
    format!("miscast:{id}.message")
}

/// Mishap `id`'s `message`, said as it happens.
pub fn mishap_message(id: &str) -> String {
    format!("mishap:{id}.message")
}

/// What `ruin.toml`'s row `row` says of the items it ruined: its `says[0]` of one (`many`
/// false), its `says[1]` of several. A row is named by its damage type and what it matches
/// (`ruin:fire.class.scrolls.says.0`, `ruin:cold.group.glass.says.1`).
pub fn ruin_says(content: &Content, row: &super::RuinRow, many: bool) -> String {
    let kind = &content.damage_type(row.kind).id;
    let of = match &row.of {
        super::RuinOf::Class(c) => format!("class.{}", content.item_class(*c).id),
        super::RuinOf::Material(m) => format!("material.{}", content.material(*m).id),
        super::RuinOf::Group(g) => format!("group.{g}"),
    };
    format!("ruin:{kind}.{of}.says.{}", u8::from(many))
}

/// The `message` of talent `talent`'s `reprieve` effect (Miracle, Hag's bargain).
pub fn reprieve(talent: &str) -> String {
    format!("talent:{talent}.effects.reprieve.message")
}

/// The reprieves of talent `def`, its `while` effects' too: each its `once` and its `message`.
pub fn reprieves(def: &TalentDef) -> impl Iterator<Item = (&str, &str)> {
    use crate::talent::VigourEffect;
    def.all_effects().filter_map(|effect| match effect {
        TalentEffect::Vigour(VigourEffect::Reprieve { once, message, .. }) => {
            Some((once.as_str(), message.as_str()))
        }
        _ => None,
    })
}

/// The magic's lines above, for [`add_all`].
fn magic_lines(content: &Content, add: &mut impl FnMut(String, &str)) {
    for spell in content.spells() {
        if let Some(message) = &spell.look.message {
            add(spell_cast(&spell.id), message);
        }
        if let Some(rise) = &spell.effect.rise {
            add(rise_berserk(&spell.id), &rise.berserk_message);
        }
    }
    for entry in content.miscasts() {
        add(miscast_message(&entry.id), &entry.message);
    }
    for mishap in content.mishaps() {
        add(mishap_message(&mishap.id), &mishap.message);
    }
    for row in &content.ruin().rows {
        add(ruin_says(content, row, false), &row.one);
        add(ruin_says(content, row, true), &row.many);
    }
    for (_, def) in content.talents().iter() {
        for (_, message) in reprieves(def) {
            add(reprieve(&def.id), message);
        }
    }
}

// --- An item's description's words from the data -------------------------------------

/// Slot `id`'s `mark`, what the inventory says of a thing in it ("being worn").
pub fn slot_mark(id: &str) -> String {
    format!("slot:{id}.mark")
}

/// Object `id`'s powers in words (its `phrase`), a line of its description.
pub fn object_phrase(id: &str) -> String {
    format!("object:{id}.phrase")
}

/// Unique `id`'s power in words (its `phrase`), a line of its description.
pub fn unique_phrase(id: &str) -> String {
    format!("unique:{id}.phrase")
}

/// Unique `id`'s `lore`, a line of its description.
pub fn unique_lore(id: &str) -> String {
    format!("unique:{id}.lore")
}

/// Spell `id`'s `description`, what a grimoire or a wand says it does.
pub fn spell_description(id: &str) -> String {
    format!("spell:{id}.description")
}

/// Rod effect `id`'s `name` (`Holds Digging`).
pub fn rod_effect_name(id: &str) -> String {
    format!("rod_effect:{id}.name")
}

/// Rod effect `id`'s `description`.
pub fn rod_effect_description(id: &str) -> String {
    format!("rod_effect:{id}.description")
}

/// The words an item's description takes from the data: a slot's mark, a unique's power and
/// lore, a spell's and a rod effect's description, and a rod effect's name.
fn describe_lines(content: &Content, add: &mut impl FnMut(String, &str)) {
    for slot in content.slots() {
        add(slot_mark(&slot.id), &slot.mark);
    }
    for def in content.objects.iter() {
        if let Some(phrase) = &def.phrase {
            add(object_phrase(&def.id), phrase);
        }
    }
    for def in content.uniques() {
        if let Some(phrase) = &def.phrase {
            add(unique_phrase(&def.id), phrase);
        }
        if let Some(lore) = &def.lore {
            add(unique_lore(&def.id), lore);
        }
    }
    for spell in content.spells() {
        add(spell_description(&spell.id), &spell.description);
    }
    for effect in content.rod_effects() {
        add(rod_effect_name(&effect.id), &effect.name);
        add(rod_effect_description(&effect.id), &effect.description);
    }
}

// --- What screens and the look line show of the data -----------------------------------

/// The data's words the screens and the look line show as written: a race's, a class's, a
/// faith's, a talent's, a skill's, a song's, a weapon ability's, a scenario's, and a birth sign animal's and element's `description`, a
/// lucky day's, a terrain's, an altar kind's, a named altar's faith's (`altar_description`), and a
/// chest band's `description` (the look line and a feature underfoot), an animated body's `moves`, a status's `death` (the death
/// and graveyard screens: "Bled to death"), and a resource's `short` (the status bar).
fn shown_lines(content: &Content, add: &mut impl FnMut(String, &str)) {
    for def in content.resources() {
        add(resource_short(&def.id), &def.short);
    }
    for def in content.races().offered() {
        add(description("race", &def.id), &def.description);
    }
    for def in content.classes() {
        add(description("class", &def.id), &def.description);
    }
    for (_, def) in content.faiths().list() {
        add(description("faith", &def.id), &def.description);
        if let Some(text) = &def.altar_description {
            add(faith_altar(&def.id), text);
        }
    }
    for kind in super::AltarKindId::ALL {
        if let Some(text) = &content.altars().kind(kind).description {
            add(description("altar", kind.id()), text);
        }
    }
    for (_, def) in content.talents().iter() {
        add(description("talent", &def.id), &def.description);
    }
    for def in content.skills() {
        add(description("skill", &def.id), &def.description);
    }
    for (_, def) in content.songs().iter() {
        add(description("song", &def.id), &def.description);
    }
    for def in content.weapon_abilities() {
        add(description("weapon_ability", &def.id), &def.description);
    }
    for def in content.terrain_defs() {
        if let Some(text) = &def.description {
            add(description("terrain", &def.id), text);
        }
    }
    for band in &content.chests().bands {
        add(description("chest", &band.id), &band.description);
    }
    for body in &content.animated().bodies {
        if let Some(moves) = &body.spec.moves {
            add(animated_moves(&body.spec.id), moves);
        }
    }
    for def in content.status_defs() {
        if let Some(death) = &def.death {
            add(status_death(&def.id), death);
        }
    }
    for def in content.scenarios.iter() {
        add(description("scenario", &def.id), &def.description);
    }
    let horoscope = content.horoscope();
    for part in &horoscope.animals {
        add(description("sign_animal", &part.id), &part.description);
    }
    for part in &horoscope.elements {
        add(description("sign_element", &part.id), &part.description);
    }
    for day in &horoscope.lucky {
        add(lucky_description(day), &day.description);
    }
}

/// A lucky day's legend, its `description`: `lucky:<element>.<animal>.<day>.description`.
pub fn lucky_description(day: &super::Lucky) -> String {
    format!(
        "lucky:{}.{}.{}.description",
        day.element, day.animal, day.day
    )
}

/// A `description` the screens show: `<kind>:<id>.description` (`race`, `class`, `faith`, `talent`,
/// `skill`, `song`, `weapon_ability`, `terrain`, `altar`, `chest`, `scenario`, `sign_animal`,
/// `sign_element`: the kinds of their lexicon ids).
pub fn description(kind: &str, id: &str) -> String {
    format!("{kind}:{id}.description")
}

/// How an animated body moves, its `moves`: `animated:<body>.moves` ("rocking").
pub fn animated_moves(body: &str) -> String {
    format!("animated:{body}.moves")
}

/// How a status kills, its `death`: `status:<id>.death` ("Bled to death").
pub fn status_death(id: &str) -> String {
    format!("status:{id}.death")
}

// --- The classes' lines -----------------------------------------------------------

/// The `news` of talent `def`'s `weapon_values` and `take_up_skills` effects (said when a class
/// table gives it), each key with its text: `talent:<id>.effects.<kind>.news`.
pub fn handed_news(def: &TalentDef) -> impl Iterator<Item = (String, &str)> {
    use crate::talent::GrowthEffect::{TakeUpSkills, WeaponValues};
    (def.effects.iter()).filter_map(|effect| {
        let (kind, news) = match effect {
            TalentEffect::Growth(WeaponValues { news, .. }) => ("weapon_values", news),
            TalentEffect::Growth(TakeUpSkills { news, .. }) => ("take_up_skills", news),
            _ => return None,
        };
        let text = news.as_deref()?;
        Some((format!("talent:{}.effects.{kind}.news", def.id), text))
    })
}

/// Resource `id`'s `lacking` words (`resources.toml`'s `[[resource]]`), said in
/// `classes.lacking`.
pub fn lacking(id: &str) -> String {
    format!("resources:resource.{id}.lacking")
}

/// The prayer's words for `face` (`prayer.toml`'s `[words]`), `field` one of `pray`, `nothing`,
/// `unheard`, `stranger`, `weary`, `heresy`, `taken`, `near`, `forsake`, and `tired`:
/// `prayer:words.<face>.<field>`.
pub fn prayer_words(face: super::Face, field: &str) -> String {
    format!("prayer:words.{}.{field}", face.id())
}

/// Use `id`'s words for `face` (`prayer.toml`'s `[[use]]`): `prayer:use.<id>.<face>`.
pub fn prayer_use(id: super::PrayerUse, face: super::Face) -> String {
    format!("prayer:use.{}.{}", id.id(), face.id())
}

/// The description of the band of favour of `standing` (`prayer.toml`'s `[[favour]]`): what the
/// abilities menu says Pray does there, `prayer:favour.<standing>.description`.
pub fn prayer_favour(standing: super::Standing) -> String {
    format!("prayer:favour.{}.description", standing.id())
}

/// Faith `id`'s own word `field` for its prayers (`[faith.words]`): `faith:<id>.words.<field>`.
pub fn faith_words(id: &str, field: &str) -> String {
    format!("faith:{id}.words.{field}")
}

/// What look mode says of an altar named for faith `id`, its `altar_description`:
/// `faith:<id>.altar_description`.
pub fn faith_altar(id: &str) -> String {
    format!("faith:{id}.altar_description")
}

/// Faith `id`'s own word for piety standing `standing` (`[faith.piety.words]`):
/// `faith:<id>.piety.<standing>`.
pub fn faith_piety(id: &str, standing: super::Standing) -> String {
    format!("faith:{id}.piety.{}", standing.id())
}

/// Piety band `standing`'s line `field` (`words`, `rise`, `fall`; `piety.toml`'s `[[band]]`).
pub fn piety_band(standing: super::Standing, field: &str) -> String {
    format!("piety:band.{}.{field}", standing.id())
}

/// Faith `id`'s own line for use `use_` answered (`[faith.use]`): `faith:<id>.use.<use>`.
pub fn faith_use(id: &str, use_: super::PrayerUse) -> String {
    format!("faith:{id}.use.{}", use_.id())
}

/// The classes' lines: the talents' handed-out news, the resources' `lacking`, the prayer's
/// words, and the faiths' own.
fn class_lines(content: &Content, add: &mut impl FnMut(String, &str)) {
    for (_, def) in content.talents().iter() {
        for (key, text) in handed_news(def) {
            add(key, text);
        }
    }
    for def in content.resources() {
        if let Some(words) = &def.lacking {
            add(lacking(&def.id), words);
        }
    }
    let rules = content.prayer();
    for face in super::Face::ALL {
        let words = rules.words(face);
        add(prayer_words(face, "pray"), &words.pray);
        add(prayer_words(face, "nothing"), &words.nothing);
        add(prayer_words(face, "unheard"), &words.unheard);
        add(prayer_words(face, "stranger"), &words.stranger);
        add(prayer_words(face, "weary"), &words.weary);
        add(prayer_words(face, "heresy"), &words.heresy);
        add(prayer_words(face, "taken"), &words.taken);
        add(prayer_words(face, "near"), &words.near);
        add(prayer_words(face, "forsake"), &words.forsake);
        add(prayer_words(face, "tired"), &words.tired);
        add(prayer_words(face, "worship"), &words.worship);
        add(prayer_words(face, "worship_full"), &words.worship_full);
        add(prayer_words(face, "worship_today"), &words.worship_today);
        add(prayer_words(face, "worship_here"), &words.worship_here);
        add(prayer_words(face, "sacrifice"), &words.sacrifice);
        add(
            prayer_words(face, "sacrifice_great"),
            &words.sacrifice_great,
        );
        add(prayer_words(face, "spurned"), &words.spurned);
        add(prayer_words(face, "offended"), &words.offended);
        add(prayer_words(face, "offerings_here"), &words.offerings_here);
    }
    for def in &rules.uses {
        for face in super::Face::ALL {
            add(prayer_use(def.id, face), def.words.of(face));
        }
    }
    for band in &rules.favour {
        add(prayer_favour(band.standing), &band.description);
    }
    for (_, def) in content.faiths().list() {
        for (field, text) in def.words.each() {
            add(faith_words(&def.id, field), text);
        }
        for (&use_, text) in &def.uses {
            add(faith_use(&def.id, use_), text);
        }
        let words = def.piety.as_ref().map(|p| &p.words);
        for standing in super::Standing::ALL {
            if let Some(text) = words.and_then(|w| w.get(standing)) {
                add(faith_piety(&def.id, standing), text);
            }
        }
    }
}

// --- The turn's lines: what the player perceives as a turn ends -------------------

/// Trap `id`'s `message`, said as the player perceives it go off (`traps.toml`'s `[[trap]]`).
pub fn trap_message(id: &str) -> String {
    format!("trap:{id}.message")
}

/// Disease `id`'s `onset`, said as it shows.
pub fn disease_onset(id: &str) -> String {
    format!("disease:{id}.onset")
}

/// Disease `id`'s symptom `i` (from 0), its `symptoms[i]`.
fn disease_symptom_at(id: &str, i: usize) -> String {
    format!("disease:{id}.symptoms.{i}")
}

/// Disease `def`'s symptom at its progression number `n` (1 for the first) when the check
/// fails ([`super::DiseaseDef::symptom_index`]); `None` when it has none.
pub fn disease_symptom(def: &super::DiseaseDef, n: u16) -> Option<String> {
    Some(disease_symptom_at(&def.id, def.symptom_index(n)?))
}

/// Resource `id`'s `ended`, said as it ends (`resources.toml`'s `[[resource]]`).
pub fn resource_ended(id: &str) -> String {
    format!("resources:resource.{id}.ended")
}

/// Resource `id`'s `short`, its status bar label ("Rage", "Sta").
pub fn resource_short(id: &str) -> String {
    format!("resources:resource.{id}.short")
}

/// The turn's lines: the traps' messages, the diseases' onsets and symptoms, and the resources'
/// `ended`.
fn turn_lines(content: &Content, add: &mut impl FnMut(String, &str)) {
    for def in content.trap_defs() {
        if let Some(message) = &def.message {
            add(trap_message(&def.id), message);
        }
    }
    for def in content.disease_defs() {
        add(disease_onset(&def.id), &def.onset);
        for (i, symptom) in def.symptoms.iter().enumerate() {
            add(disease_symptom_at(&def.id, i), symptom);
        }
    }
    for def in content.resources() {
        if let Some(ended) = &def.ended {
            add(resource_ended(&def.id), ended);
        }
    }
}

/// An ending row's words (`title`, `ask`, `coda`, `record`; `content/ending.rs`), what the
/// dialog before leaving, the end screen, and the graveyard say: `ending:<id>.<field>`.
pub fn ending(id: &str, field: &str) -> String {
    format!("ending:{id}.{field}")
}

/// Adds every line above to English by its key; a line naming a role is refused (none is given
/// one).
pub(super) fn add_all(content: &mut Content) -> Result<(), ContentError> {
    let mut lines: Vec<(String, String)> = Vec::new();
    let mut add = |key: String, text: &str| lines.push((key, text.to_string()));
    for def in content.status_defs() {
        if def.stages.is_empty()
            && let Some(start) = &def.start
        {
            add(status_start(def), start);
        }
        for (i, stage) in def.stages.iter().enumerate() {
            add(status_stage(def, i + 1), stage);
        }
        if let Some(end) = &def.end {
            add(status_end(def), end);
        }
        if let Some(treat) = &def.treat {
            add(status_treat(def, true), &treat.made);
            add(status_treat(def, false), &treat.failed);
        }
    }
    for def in content.disease_defs() {
        add(disease_recovered(&def.id), &def.recovered);
    }
    for def in content.worded_creatures() {
        if let Some(message) = def.on_eat.as_ref().and_then(|o| o.message.as_ref()) {
            add(on_eat(&def.id), message);
        }
        if let Some(words) = &def.depart {
            add(depart(&def.id), words);
        }
    }
    for def in content.uniques() {
        if let Some(super::Power::Ward { message, .. } | super::Power::Negate { message, .. }) =
            &def.power
        {
            add(ward(&def.id), message);
        }
    }
    for def in content.object_defs() {
        if let Some(words) = def.flask.as_ref().and_then(|f| f.words.as_ref()) {
            add(flask_words(&def.id), words);
        }
    }
    for spell in content.spells() {
        if let Some(c) = &spell.effect.charm {
            add(charm(&spell.id, false), &c.message);
            add(charm(&spell.id, true), &c.ends);
        }
    }
    let rules = content.familiars();
    for (creature, line) in &rules.arrives {
        add(familiar_arrives(&content.creature(*creature).id), line);
    }
    if let Some(corpses) = &content.hunger().corpses {
        for (skill, news) in &corpses.skills {
            add(skill_gift(skill, true), &news.learn);
            add(skill_gift(skill, false), &news.rise);
        }
    }
    character_lines(content, &mut add);
    magic_lines(content, &mut add);
    crafting_lines(content, &mut add);
    class_lines(content, &mut add);
    fixture_lines(content, &mut add);
    creature_lines(content, &mut add);
    turn_lines(content, &mut add);
    for level in content.levels.iter() {
        if let Some(line) = &level.arrival {
            add(level_arrival(&level.id), line);
        }
    }
    for def in content.dungeons.iter() {
        if let Some(line) = &def.arrival {
            add(dungeon_arrival(&def.id), line);
        }
    }
    for def in content.scenarios.iter() {
        if let Some(line) = &def.arrival {
            add(scenario_arrival(&def.id), line);
        }
    }
    for def in content.endings() {
        for (field, text) in [
            ("title", Some(&def.title)),
            ("ask", Some(&def.ask)),
            ("coda", def.coda.as_ref()),
            ("record", Some(&def.record)),
        ] {
            if let Some(text) = text {
                add(ending(&def.id, field), text);
            }
        }
        for (motive, text) in &def.motives {
            add(ending(&def.id, &format!("motives.{motive}")), text);
        }
    }
    describe_lines(content, &mut add);
    shown_lines(content, &mut add);
    people_lines(content, &mut add);
    place_notes(content, &mut add);
    super::data_word::lines(content, &mut add);
    for (key, text) in lines {
        let line = Line::parse(&text);
        if let Some(role) = line.roles().first() {
            return Err(ContentError::new(
                "data",
                format!("`{key}`: \"{text}\" names `{role}`, which this line is not given"),
            ));
        }
        content.english.add_data_line(key, Template::Line(line));
    }
    quest_speech(content)?;
    saved_names(content)?;
    Ok(())
}

/// The character's lines: alignment, the craving, the laws, the oaths, profane gifts, templates,
/// and cold blood.
fn character_lines(content: &Content, add: &mut impl FnMut(String, &str)) {
    let rules = content.alignment();
    for def in rules.bands() {
        for (rise, text) in [(true, &def.rise), (false, &def.fall)] {
            if let Some(text) = text {
                add(alignment_band(def.band, rise), text);
            }
        }
    }
    let rules = content.piety();
    for band in rules.bands() {
        add(piety_band(band.standing, "words"), &band.words);
        for (field, text) in [("rise", &band.rise), ("fall", &band.fall)] {
            if let Some(text) = text {
                add(piety_band(band.standing, field), text);
            }
        }
    }
    let rules = content.craving();
    add(craving("first"), &rules.first);
    if let Some(again) = &rules.again {
        add(craving("again.message"), &again.message);
    }
    if let Some(surrender) = &rules.surrender {
        add(craving("surrender.first"), &surrender.first);
    }
    for row in &rules.thresholds {
        add(craving_threshold(content, row.talent), &row.message);
    }
    let laws = content.laws();
    add(law_first("eat"), &laws.eat.first);
    add(law_first("summon"), &laws.summon.first);
    let oaths = content.oaths();
    for band in &oaths.bands {
        add(oath_band(content, band.talent), &band.message);
    }
    for gift in content.profane().iter() {
        let fields = [
            ("line", Some(&gift.line)),
            ("undone", gift.undone.as_ref()),
            ("instead", gift.instead.as_ref()),
        ];
        for (field, text) in fields {
            if let Some(text) = text {
                add(profane(&gift.id, field), text);
            }
        }
    }
    for template in content.templates().iter() {
        let fields = [("line", &template.line), ("undone", &template.undone)];
        for (field, text) in fields {
            if let Some(text) = text {
                add(self::template(&template.id, field), text);
            }
        }
    }
    for (_, def) in content.talents().iter() {
        for bands in warmth_bands(def) {
            for (n, band) in bands.iter().enumerate() {
                for (slower, text) in [(true, &band.slower), (false, &band.faster)] {
                    if let Some(text) = text {
                        add(warmth(&def.id, n, slower), text);
                    }
                }
            }
        }
    }
}

/// Crafting's lines: the professions' `description`, `failed`, and `fumbled`, the rigs' `made`
/// and `snaps`.
fn crafting_lines(content: &Content, add: &mut impl FnMut(String, &str)) {
    for text in &content.recipes().professions {
        let skill = &content.skill(text.skill).id;
        add(profession_description(skill), &text.description);
        if let Some(verb) = &text.verb {
            add(profession_verb(skill), verb);
        }
        for (fumbled, line) in [(false, &text.failed), (true, &text.fumbled)] {
            if let Some(line) = line {
                add(profession(skill, fumbled), line);
            }
        }
    }
    for (_, def) in content.rigs().iter() {
        add(rig(&def.id, false), &def.made);
        add(rig(&def.id, true), &def.snaps);
    }
}

// ----- People (`world/people/`): what quests' people say, a town's goodwill, and a
// hidden location opening. -----

/// Quest `quest`'s line at `path` in its `[[quest]]`: `offer`, `variant.<id>.offer`,
/// `joins`, `binding.words.0`, `taker.<npc>.done`, `side.<npc>.join`, `parting.betray`
/// (a taker and a side by their npc).
pub fn quest(quest: &str, path: &str) -> String {
    format!("quest:{quest}.{path}")
}

/// The words of a quest its giver says that a drawn variant may say instead, each a field of
/// the `[[quest]]` and of its `[[quest.variant]]`s.
pub const QUEST_TEXTS: [&str; 5] = ["offer", "accept", "reminder", "done", "where"];

/// What a reward says of the skill `skill` it teaches: `taught` (true) to one untrained, else
/// `more`. `reward` is the reward's path in the quest: `reward`, `taker.<npc>.reward`, or
/// `on_accept`.
pub fn quest_skill(quest: &str, reward: &str, skill: &str, taught: bool) -> String {
    let field = if taught { "taught" } else { "more" };
    self::quest(quest, &format!("{reward}.skills.{skill}.{field}"))
}

/// Campaign `campaign`'s errand's line `field` (`objective`, `where`, `seeking`, `bearing`;
/// [`super::ERRAND_TEXTS`]), its `data/endings/errand.toml`'s `[errand]`.
pub fn errand(campaign: &str, field: &str) -> String {
    format!("errand:{campaign}.{field}")
}

/// Town `id`'s `told` line, said as its goodwill rises.
pub fn town_told(id: &str) -> String {
    format!("town:{id}.told")
}

/// Hidden location `id`'s `opens` line, the location on level `level`.
pub fn hidden_opens(level: &str, id: &str) -> String {
    format!("level:{level}.hidden.{id}.opens")
}

/// The narrator's lines of `world/people/`: a lure quest's binding, a reward's skills, a town's
/// `told`, a campaign's errand, and a hidden location's `opens`.
fn people_lines(content: &Content, add: &mut impl FnMut(String, &str)) {
    for def in content.quests() {
        let id = &def.id;
        if let Some((_, _, _, binding)) = def.lure() {
            for (n, words) in binding.words.iter().enumerate() {
                add(quest(id, &format!("binding.words.{n}")), words);
            }
            if let Some(line) = &binding.shatters {
                add(quest(id, "binding.shatters"), line);
            }
            if let Some(line) = &binding.reforms {
                add(quest(id, "binding.reforms"), line);
            }
        }
        let takers =
            (def.quarrel.takers.iter()).map(|t| (format!("taker.{}.reward", t.npc), &t.reward));
        let accept = (def.on_accept.iter()).map(|o| ("on_accept".to_string(), &o.reward));
        let rewards = std::iter::once(("reward".to_string(), &def.reward)).chain(takers);
        for (path, reward) in rewards.chain(accept) {
            for taught in &reward.skills {
                let skill = &content.skill(taught.skill).id;
                for (yes, text) in [(true, &taught.taught), (false, &taught.more)] {
                    if let Some(text) = text {
                        add(quest_skill(id, &path, skill, yes), text);
                    }
                }
            }
        }
    }
    for town in content.towns() {
        add(town_told(&town.id), &town.told);
    }
    for def in content.errands() {
        for (field, text) in super::ERRAND_TEXTS.iter().zip(&def.texts) {
            add(errand(&def.campaign, field), text);
        }
        for (motive, text) in &def.motives {
            add(errand(&def.campaign, &format!("motives.{motive}")), text);
        }
    }
    for level in content.levels.iter() {
        for hidden in level.hidden.values() {
            if let Some(line) = &hidden.opens {
                add(hidden_opens(&level.id, &hidden.id), line);
            }
        }
    }
}

// The fixtures' and the items' lines: outcomes, special rooms, and a barred slot.

/// Line `n` of `outcome` (`data/outcomes/<table>.toml`'s `[[outcome]]` of its id): its
/// `message` when it has one line, else its `messages[n]`.
pub fn outcome_message(outcome: &OutcomeDef, n: usize) -> String {
    let (table, id) = (&outcome.table, &outcome.id);
    match outcome.messages.len() {
        1 => format!("outcome:{table}.outcome.{id}.message"),
        _ => format!("outcome:{table}.outcome.{id}.messages.{n}"),
    }
}

/// `outcome`'s `otherwise` line.
pub fn outcome_otherwise(outcome: &OutcomeDef) -> String {
    format!("outcome:{}.outcome.{}.otherwise", outcome.table, outcome.id)
}

/// Room effect `def`'s line `field` (`enter`, `near`, `pervade`, `arrive`).
pub fn room_effect(def: &RoomEffectDef, field: &str) -> String {
    format!("room_effect:{}.{field}", def.id)
}

/// What talent `talent` says when something is put on in slot `slot` it bars (the `refused`
/// of its `bars_slot` effect for the slot).
pub fn barred(talent: &str, slot: &str) -> String {
    format!("talent:{talent}.effects.bars_slot.{slot}.refused")
}

/// The fixtures' and the items' lines: every outcome's, every room effect's, and every barred
/// slot's.
fn fixture_lines(content: &Content, add: &mut impl FnMut(String, &str)) {
    for table in content.outcomes().iter() {
        for outcome in &table.outcomes {
            for (n, line) in outcome.messages.iter().enumerate() {
                add(outcome_message(outcome, n), line);
            }
            if let Some(line) = &outcome.otherwise {
                add(outcome_otherwise(outcome), line);
            }
        }
    }
    for def in content.room_effects().defs() {
        add(room_effect(def, "enter"), &def.enter);
        let fields = [
            ("near", &def.near),
            ("pervade", &def.pervade),
            ("arrive", &def.arrive),
        ];
        for (field, line) in fields {
            if let Some(line) = line {
                add(room_effect(def, field), line);
            }
        }
    }
    for (_, def) in content.talents().iter() {
        for effect in def.all_effects() {
            if let TalentEffect::Slots(SlotEffect::BarsSlot { slot, refused, .. }) = effect {
                add(barred(&def.id, slot), refused);
            }
        }
    }
}

// The creatures' lines (`world/creatures/`).

/// Creature type `id`'s `first_sight` line, said the first time a run the player sees one.
pub fn first_sight(id: &str) -> String {
    format!("creature:{id}.first_sight")
}

/// Creature type `id`'s `last_words`, said as it dies.
pub fn last_words(id: &str) -> String {
    format!("creature:{id}.last_words")
}

/// The creatures' lines: a type's first sight and last words, and the first sight a template
/// gives.
fn creature_lines(content: &Content, add: &mut impl FnMut(String, &str)) {
    for def in content.creature_defs() {
        if let Some(line) = &def.first_sight {
            add(first_sight(&def.id), line);
        }
        if let Some(line) = &def.last_words {
            add(last_words(&def.id), line);
        }
    }
    for template in content.templates().iter() {
        if let Some(line) = (template.creature.as_ref()).and_then(|c| c.first_sight.as_ref()) {
            add(first_sight(&format!("template.{}", template.id)), line);
        }
    }
}

// ----- Names kept in saves and the quest log: a shop's sign, an encounter's party, a
// month, and a burial ground's epitaphs, said by their keys so a saved line or a level's graves
// render in any language. -----

/// Shop kind `id`'s sign (its `title`), which names its `keeper` (`shops.toml`).
pub fn shop_sign(id: &str) -> String {
    format!("shop:{id}.title")
}

/// The name of encounter entry `entry` of campaign `campaign`'s tables (an entry's id is its
/// campaign's), as the data writes it, article and all: "a band of footpads".
pub fn encounter_name(campaign: &str, entry: &str) -> String {
    format!("encounter:{campaign}.{entry}.name")
}

/// Line `n` of those the members of row `row` of the entry's `shout`s shout, at a player they
/// know or not (`when`: "known", "first").
pub fn encounter_shout(campaign: &str, entry: &str, row: usize, when: &str, n: usize) -> String {
    format!("encounter:{campaign}.{entry}.shout.{row}.{when}.{n}")
}

/// Month `month`'s name (1 to 12; `calendar.toml`'s `months`, numbered from 0).
pub fn month(month: u32) -> String {
    format!("calendar:months.{}", month.clamp(1, 12) - 1)
}

/// The words of level `level`'s fixed grave of legend character `glyph` (its `epitaph`).
pub fn grave(level: &str, glyph: char) -> String {
    format!("level:{level}.legend.{glyph}.epitaph")
}

/// Level `level`'s words for one of the run's dead laid there (`[burial]`'s `epitaph`), which
/// name them (`name`) and how they died (`death`).
pub fn burial_epitaph(level: &str) -> String {
    format!("level:{level}.burial.epitaph")
}

/// Level `level`'s `n`-th line of words for one who left by an ending that was a loss
/// (`[burial]`'s `departed_epitaphs`), which name them (`name`) and how they left (`ending`).
pub fn departed_epitaph(level: &str, n: usize) -> String {
    format!("level:{level}.burial.departed_epitaphs.{n}")
}

// ----- What is said of places: a legend's named place's note, said by its key so the
// look line renders it in any language. The names of places are lexicon words
// (`super::place_word`). -----

/// Scenario `id`'s `arrival` line, said after the welcome.
pub fn scenario_arrival(id: &str) -> String {
    format!("scenario:{id}.arrival")
}

/// The notes of places, which name no role: every legend's named place's note
/// ([`super::Place::key`]).
fn place_notes(content: &Content, add: &mut impl FnMut(String, &str)) {
    let templates = (content.levels.iter()).chain(content.vaults.iter().map(|v| &v.template));
    for place in templates.flat_map(|t| t.places.values()) {
        if let Some(note) = &place.note {
            add(place.note_key(), note);
        }
    }
}

/// The roles a background story's line is given (`story:<scope>.<line>`,
/// `crate::background::lines`): `who`, the character (a phrase of their name, "they"), and the
/// slot words, `guardian`, `home`, `trade` (`story_word:` lexicon ids).
pub const STORY_ROLES: [&str; 4] = ["who", "guardian", "home", "trade"];

/// Adds the names above and the background story's lines to English by their keys, each naming
/// only the roles it is given.
fn saved_names(content: &mut Content) -> Result<(), ContentError> {
    let mut lines: Vec<(String, String, &[&str])> = Vec::new();
    for def in content.shops().defs() {
        lines.push((shop_sign(&def.id), def.title.clone(), &["keeper"]));
    }
    for table in &content.encounter_tables {
        for entry in &table.entries {
            let key = encounter_name(&table.campaign, &entry.id);
            lines.push((key, entry.name.clone(), &[]));
            for (row, shout) in entry.shouts.iter().enumerate() {
                for (when, said) in [shout.lines(false), shout.lines(true)] {
                    for (n, line) in said.iter().enumerate() {
                        let key = encounter_shout(&table.campaign, &entry.id, row, when, n);
                        lines.push((key, line.clone(), &[]));
                    }
                }
            }
        }
    }
    for n in 1..=12 {
        lines.push((month(n), content.calendar().month(n).to_string(), &[]));
    }
    // A background story's lines: the character and the slot words.
    let background = content.background();
    for (key, text) in background.lines() {
        lines.push((key, text, &STORY_ROLES));
    }
    for level in content.levels.iter() {
        let id = &level.id;
        let Some(burial) = &level.burial else {
            continue;
        };
        if let Some(epitaph) = &burial.epitaph {
            lines.push((burial_epitaph(id), epitaph.clone(), &super::EPITAPH_ROLES));
        }
        for (glyph, words) in burial.epitaphs.values() {
            lines.push((grave(id, *glyph), words.clone(), &[]));
        }
        for (n, words) in burial.departed_epitaphs.iter().enumerate() {
            let roles = &super::DEPARTED_EPITAPH_ROLES;
            lines.push((departed_epitaph(id, n), words.clone(), roles));
        }
    }
    for (key, text, roles) in lines {
        let line = Line::parse(&text);
        if let Some(role) = line.roles().into_iter().find(|r| !roles.contains(r)) {
            return Err(ContentError::new(
                "data",
                format!("`{key}`: \"{text}\" names `{role}`, which this line is not given"),
            ));
        }
        content.english.add_data_line(key, Template::Line(line));
    }
    Ok(())
}

/// Adds what quests' people say to English by its key: a giver's words (and a drawn variant's),
/// an escort's, a taker's, a side's, and the parting's betrayal; and the quest's `name`. Said
/// by a person, a line takes the base form only; a rolled quest's words may name what the roll drew
/// (`content/quest_roll.rs`'s roles), any other quest's none.
fn quest_speech(content: &mut Content) -> Result<(), ContentError> {
    let mut lines: Vec<(QuestId, String, String, &[&str])> = Vec::new();
    for (at, def) in content.quests.ids() {
        let id = &def.id;
        let roles: &'static [&'static str] = if def.is_rolled() {
            &super::quest_roll::ROLES
        } else {
            &[]
        };
        let mut add = |path: String, text: &str, roles: &'static [&'static str]| {
            lines.push((at, quest(id, &path), text.to_string(), roles));
        };
        // Its name (`QuestDef::name_arg`), which names no role.
        add("name".into(), &def.name, &[]);
        let own = [
            Some(&def.texts.offer),
            def.texts.accept.as_ref(),
            Some(&def.texts.reminder),
            Some(&def.texts.done),
            def.where_.as_ref(),
        ];
        // A text a quest's variants each say instead is empty on the quest.
        for (field, text) in QUEST_TEXTS.iter().zip(own) {
            if let Some(text) = text.filter(|t| !t.is_empty()) {
                add(field.to_string(), text, roles);
            }
        }
        if let Some(super::Rolled::Variants(variants)) = &def.roll {
            for v in variants {
                let theirs = [&v.offer, &v.accept, &v.reminder, &v.done, &v.where_];
                for (field, text) in QUEST_TEXTS.iter().zip(theirs) {
                    if let Some(text) = text {
                        add(format!("variant.{}.{field}", v.id), text, roles);
                    }
                }
            }
        }
        if let Some((_, early)) = &def.min_level {
            add("early".into(), early, &[]);
        }
        if let Some(known) = &def.known {
            add("known".into(), known, &[]);
        }
        if let Some(says) = def.on_accept.as_ref().and_then(|o| o.says.as_ref()) {
            add("on_accept.says".into(), says, &[]);
        }
        if let super::Goal::Escort { joins, thanks, .. } = &def.goal {
            add("joins".into(), joins, &[]);
            if let Some(thanks) = thanks {
                add("thanks".into(), thanks, &[]);
            }
        }
        for t in &def.quarrel.takers {
            add(format!("taker.{}.done", t.npc), &t.done, &[]);
            if let Some(betrayed) = &t.betrayed {
                add(format!("taker.{}.betrayed", t.npc), betrayed, &[]);
            }
        }
        for s in &def.quarrel.sides {
            add(format!("side.{}.offer", s.npc), &s.offer, &[]);
            add(format!("side.{}.join", s.npc), &s.join, &[]);
            add(format!("side.{}.refuse", s.npc), &s.refuse, &[]);
        }
        if let Some(parting) = &def.quarrel.parting {
            add("parting.betray".into(), &parting.betray, &[]);
        }
    }
    for (at, key, text, roles) in lines {
        let line = Line::parse(&text);
        if let Some(role) = line.roles().into_iter().find(|r| !roles.contains(r)) {
            return Err(ContentError::new(
                content.quests.file(at),
                format!("`{key}`: \"{text}\" names `{role}`, which this line is not given"),
            ));
        }
        content.english.add_data_line(key, Template::Line(line));
    }
    Ok(())
}

#[cfg(test)]
#[path = "data_line_tests.rs"]
mod tests;
