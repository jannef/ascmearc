//! The character screen (`@`): who the player is, as far as they know it. Their name,
//! their race and class, their age, birthday, and birth sign (when the run has a
//! character), their score in each stat with its abbreviation and full name (as the rules read it:
//! a score a status effect or stat damage lowers is shown lowered, in a warning color), their hit
//! points, Defence, and Protection (the totals only), their alignment band (`Kind`, never
//! the score) and their faith with its description, the status effects they suffer, by name, the diseases they know they have, by name (`Diseased  Filth
//! fever`), what they weigh and carry, their burden, and the weights at which it changes (they follow from
//! scores the player knows). Beside the stats, the attacks they have ready (main hand, off hand,
//! missile weapon), each with its to-hit, damage, and range as a strike would roll them now
//! (`PerceptionView::own_attacks`): the owner's one exception to hidden numbers. Never a
//! modifier, a potential, a creature's to-hit, or how severe an effect is.
//!
//! Read-only: Esc, Enter, or its own key closes it; the Skills key opens the Skills screen over
//! it (Esc there comes back here). It is read from the perception snapshot when
//! it opens; no game time passes while it is open, so it cannot go stale.

use super::menu::{Nav, Panel, Press};
use super::screens::{ScreenAction, ScreenName};
use super::text::{character_screen as T, label, label_in, ui, ui_msg, ui_with, word};
use super::{ACCENT, TEXT, TEXT_DIM};
use crate::input::{Bindings, KeyCommand};
use crate::render::console::Console;
use ascmearc_core::body::{Build, Height, Looks};
use ascmearc_core::burden::{Burden, Load};
use ascmearc_core::character::Character;
use ascmearc_core::color::Rgb;
use ascmearc_core::content::Content;
use ascmearc_core::damage::ResistanceWord;
use ascmearc_core::heal;
use ascmearc_core::lang::{Arg, Phrase};
use ascmearc_core::object::{Weight, format_weight};
use ascmearc_core::perception::{PerceptionView, Progress};
use ascmearc_core::stats::{PerStat, Stat};
use ascmearc_core::text::capitalized;
use ascmearc_core::time::GameTime;

/// Width of the stat name column: the longest name and a space.
const NAME_W: i32 = 14;

/// The player's resistances as rows: one per word, in the order
/// immune, resistant, vulnerable, each listing its kinds in damage type order ("fire, cold":
/// `damage_type:<id>`, joined by `resistance_kinds`); none at 0.
fn resistance_rows(view: &PerceptionView<'_>) -> Vec<(ResistanceWord, String)> {
    let content = view.content();
    let own = view.own_resistances();
    [
        ResistanceWord::Immune,
        ResistanceWord::Resistant,
        ResistanceWord::Vulnerable,
    ]
    .into_iter()
    .filter_map(|resistance| {
        let kinds: Vec<Arg> = (own.iter())
            .filter(|(_, w)| *w == resistance)
            .map(|(k, _)| content.damage_type_phrase(*k).into())
            .collect();
        let listed = kinds.into_iter().rev().reduce(|rest, first| {
            Arg::text(ui_with(
                T::RESISTANCE_KINDS,
                &[("first", first), ("rest", rest)],
            ))
        })?;
        Some((resistance, word(listed, "bare")))
    })
    .collect()
}

/// Width of the identity's label column and a gap: the values line up with the stat names.
const LABEL_W: i32 = 8;

/// Where a value's neighbour on its row begins (Mana beside Hit points, Protection beside
/// Defence), from the value's column: room for the value and a gap.
const BESIDE: i32 = 8;

/// Width of a neighbour's name column: the longest name ("Protection") and a space.
const BESIDE_NAME_W: i32 = 11;

/// Width of the panel: the birth and the burden's thresholds fit on one line each, and an
/// attack's numbers beside the stats.
const WIDTH: i32 = super::info_tabs::panel_width(80);

/// Where the attacks begin, from the stats' column: past the score and a gap.
const ATTACKS_X: i32 = 23;

/// Width of an attack's label column ("Main hand") and a space; its numbers go under the name.
const ATTACK_LABEL_W: i32 = 11;

/// A score lowered by a status effect or stat damage, and the status effects and diseases
/// themselves: a muted red.
const LOWERED: Rgb = Rgb::new(0xd0, 0x78, 0x68);

#[derive(Debug)]
pub struct CharacterScreen {
    name: String,
    /// Race and class: the label and the name; empty for a run without a character.
    identity: Vec<(String, String)>,
    /// Age, birthday, and birth sign ([`birth_parts`]); empty without a character.
    birth: Vec<String>,
    /// The birth sign's gifts and flaw by name, in grant order: the
    /// dimmed Stars line; empty without any.
    stars: Vec<String>,
    /// The kept beasts by name and kind, "Snel, a hound", "Tibb, a cat" (a
    /// companion, a familiar), in actor id order; none without one.
    kept: Vec<String>,
    scores: PerStat<u8>,
    /// The scores without status effects: a score below its own is lowered.
    base: PerStat<u8>,
    /// Every condition on them, by name, as the status bar names them ([`super::conditions`]):
    /// the status effects (the most important first), Dazzled, Averted, hunger, and the burden.
    /// All of them, where the status bar may give some up for room (#1695).
    conditions: Vec<String>,
    /// The diseases they know they have, by name (one that has not progressed yet is only
    /// "Diseased").
    diseases: Vec<Phrase>,
    /// What they resist, in words only: a row per word ("Resistant
    /// to", "Vulnerable to", "Immune to") with the kinds it holds for, in that order.
    resistances: Vec<(ResistanceWord, String)>,
    weight: Weight,
    /// What they carry against what they can; `None` outside a run.
    load: Option<Load>,
    /// Character level and experience.
    progress: Progress,
    /// Hit points left and the most.
    hp: (i32, i32),
    /// What their shield has left, while one holds (`Shield  12` under the resources).
    shield: Option<i32>,
    /// Mana left and the most.
    mana: (i32, i32),
    /// Defence: the total only.
    defence: i32,
    /// Protection: the total only.
    protection: i32,
    /// The combat stance's name.
    stance: String,
    /// The alternative resources they hold, in resource order: the name,
    /// and what it holds of its maximum (`7/20`).
    resources: Vec<(String, String)>,
    /// How many talents they have: picked, and the sign's; not the class's
    /// abilities.
    talents: usize,
    /// Their alignment band's name, never the score; `None` without
    /// alignment rules.
    alignment: Option<String>,
    /// The faith they profess; `None`: none. Boxed: the screens' enum holds this screen inline.
    faith: Option<Box<FaithRows>>,
    /// Where they stand with their god, one word (`Heard`), never the score; `None` without a
    /// faith whose god keeps an opinion.
    standing: Option<String>,
    /// Their oath kills (a dwarf with a Slayer's Oath, `docs/dev/character.md`): the tally, which
    /// they could keep themselves; `None` without an oath.
    oath_kills: Option<u32>,
    /// The guilds they belong to: the rank's title, in its metal's
    /// colour, and the guild by its name (`guild:<id>`, "the Weyfarers' Gilde").
    guilds: Vec<(String, Rgb, Phrase)>,
    /// The attacks they have ready: where each comes from, what it is made with, and its
    /// numbers (`+4 to hit, 1d8+2 slashing`), beside the stats.
    attacks: Vec<(String, String, String)>,
}

/// The faith the player professes, as the sheet shows it.
#[derive(Debug)]
struct FaithRows {
    /// By name (`the Mynster`).
    name: String,
    /// What it is (`faith:<id>.description`), wrapped under the name.
    description: String,
}

/// The known diseases as the screen lists them: one list, its names as written, their own
/// articles kept, capitalised once (`{diseases:Bare}`: "Filth fever and the shakes").
fn disease_names(diseases: &[Phrase]) -> String {
    let list = Arg::List(diseases.iter().cloned().map(Arg::from).collect());
    ui_with(T::DISEASES, &[("diseases", list)])
}

/// `value` of `max`, as hit points, mana, and a resource are shown: `18/24`.
fn value_max(value: impl Into<i64>, max: impl Into<i64>) -> [(&'static str, Arg); 2] {
    [
        ("value", Arg::Number(value.into())),
        ("max", Arg::Number(max.into())),
    ]
}

impl CharacterScreen {
    /// The screen for what the player perceives of themselves (`None` outside a run: average
    /// scores and no weight).
    pub fn new(view: Option<&PerceptionView<'_>>) -> Self {
        let Some(view) = view else {
            return Self {
                name: ui(T::YOU),
                identity: Vec::new(),
                birth: Vec::new(),
                stars: Vec::new(),
                kept: Vec::new(),
                scores: PerStat::splat(ascmearc_core::stats::AVERAGE),
                base: PerStat::splat(ascmearc_core::stats::AVERAGE),
                conditions: Vec::new(),
                diseases: Vec::new(),
                resistances: Vec::new(),
                weight: Weight::default(),
                load: None,
                progress: Progress {
                    level: 1,
                    xp: 0,
                    next: None,
                },
                hp: (0, 0),
                shield: None,
                mana: (0, 0),
                defence: ascmearc_core::combat::BASE_DEFENCE,
                protection: 0,
                stance: ui(T::STANCE_NEUTRAL),
                resources: Vec::new(),
                talents: 0,
                alignment: None,
                faith: None,
                standing: None,
                oath_kills: None,
                guilds: Vec::new(),
                attacks: Vec::new(),
            };
        };
        let content = view.content();
        // The character's name, as typed, with a lucky day's title; without a character, what
        // the player is called.
        let name = match view.character() {
            Some(c) => c.titled_name(content),
            None => capitalized(
                content
                    .creature_id("player")
                    .map_or("you", |id| content.creature(id).name.as_str()),
            ),
        };
        let identity = view.character().map_or(Vec::new(), |c| {
            vec![
                (ui(T::RACE), {
                    // A creature type's for one changed into it for good, else the lineage: a
                    // half-elf, never the human they are by race.
                    let id = match c.species {
                        Some(_) => c.species_id(content),
                        None => view.own_lineage().unwrap_or(&c.spec.race).to_string(),
                    };
                    match content.is_species(&id) {
                        true => label(content.species_phrase(&id)),
                        false => id,
                    }
                }),
                (ui(T::CLASS), label(c.class_arg(content))),
            ]
        });
        let mut birth =
            (view.character()).map_or(Vec::new(), |c| birth_parts(c, content, view.time()));
        // The body's words beside the age.
        if let Some(looks) = view.own_looks() {
            birth.insert(1.min(birth.len()), looks_part(looks));
        }
        let stars = (view.own_talents().into_iter())
            // The sign's gifts only: a profane gift is no star's (the Talents page lists those).
            .filter(|t| t.granted && !t.race && !t.boon && !t.story && t.profane.is_none())
            .map(|t| {
                let talent = content.talent_arg(t.id, t.choice.as_deref());
                match t.spent {
                    true => ui_with(T::SPENT, &[("talent", talent)]),
                    false => label(talent),
                }
            })
            .collect();
        let kept = (view.kept()).map(|(ally, data)| {
            let kind = Phrase::id(format!("creature:{}", content.creature(ally.creature).id));
            let name = Arg::text(data.name.as_str());
            ui_with(T::KEPT, &[("name", name), ("kind", kind.into())])
        });
        let kept = kept.collect();
        Self {
            name,
            identity,
            birth,
            stars,
            kept,
            scores: view.own_scores(),
            base: view.own_base_scores(),
            conditions: (super::conditions(view).into_iter())
                .map(|s| s.text)
                .collect(),
            diseases: (view.own_diseases())
                .map(|d| heal::phrase(content, d))
                .collect(),
            resistances: resistance_rows(view),
            weight: view.own_weight(),
            load: Some(view.own_load()),
            progress: view.own_experience(),
            hp: view.own_hp(),
            shield: view.own_shield(),
            mana: view.own_mana(),
            defence: view.own_defence(),
            protection: view.own_protection(),
            stance: label_in(content, content.stance_phrase(view.own_stance())),
            resources: (view.own_resources().iter())
                .map(|r| {
                    let name = label(content.resource_phrase(r.resource));
                    let [value, max] = value_max(r.value, r.max);
                    (name, ui_with(T::VALUE_MAX, &[value, max]))
                })
                .collect(),
            talents: view.own_talents().iter().filter(|t| !t.class).count(),
            alignment: view.own_alignment().map(|b| word(b.name(), "Bare")),
            faith: (view.own_faith()).map(|f| {
                Box::new(FaithRows {
                    name: label(content.faith_phrase(f)),
                    description: super::text::data_line(
                        ascmearc_core::content::data_line::description(
                            "faith",
                            &content.faith(f).id,
                        ),
                    ),
                })
            }),
            standing: view.own_standing().map(standing_word),
            oath_kills: view.own_oath_kills(),
            guilds: (view.own_guilds().iter())
                .map(|g| {
                    let color = g.guild.color(content, g.rank, TEXT);
                    (
                        g.title().to_string(),
                        color,
                        content.guild_phrase(&g.guild.id),
                    )
                })
                .collect(),
            attacks: (view.own_attacks().iter())
                .map(|a| {
                    let label = word(a.source.label(), "Bare");
                    (
                        label,
                        word(a.name.clone(), "bare"),
                        ui_msg(a.summary(content)),
                    )
                })
                .collect(),
        }
    }

    /// Reads the run again: the page stays beneath the Skills page its key opens, which turns
    /// to the pages where actions are taken.
    pub fn refresh(&mut self, view: &PerceptionView<'_>) {
        *self = Self::new(Some(view));
    }

    /// Applies a key press: Esc, Enter, or the screen's own key closes it; the Skills key opens
    /// the Skills screen.
    pub fn handle(&mut self, press: &Press, bindings: &Bindings) -> ScreenAction {
        let owner = (press.binding.as_ref()).and_then(|key| bindings.owner(key));
        match owner {
            Some(KeyCommand::Character) => ScreenAction::Close,
            Some(KeyCommand::Skills) => ScreenAction::Open(ScreenName::Skills),
            _ if matches!(press.nav, Nav::Back | Nav::Enter) => ScreenAction::Close,
            _ => ScreenAction::Stay,
        }
    }

    /// The attacks beside the stats, from (`x`, `y`) and at most `width` wide: two rows each,
    /// `Main hand  long sword` and its numbers under the name; three attacks fill the stats'
    /// six rows.
    fn draw_attacks(
        &self,
        console: &mut Console,
        x: i32,
        mut y: i32,
        width: i32,
        fits: impl Fn(i32) -> bool,
    ) {
        let clip =
            |text: &str, w: i32| -> String { text.chars().take(w.max(0) as usize).collect() };
        for (label, name, numbers) in &self.attacks {
            let value_w = width - ATTACK_LABEL_W;
            if fits(y) {
                console.print(x, y, label, TEXT_DIM);
                console.print(x + ATTACK_LABEL_W, y, &clip(name, value_w), TEXT);
            }
            if fits(y + 1) {
                console.print(x + ATTACK_LABEL_W, y + 1, &clip(numbers, value_w), TEXT);
            }
            y += 2;
        }
    }

    pub fn draw(&self, console: &mut Console, bindings: &Bindings) {
        // Rows: margin, the name, a gap, race, class, the birth, and a gap (with a
        // character), the stats, a gap, level, experience, talents, hit points and mana, Defence and
        // Protection, and stance (and the resources held, the conditions and known diseases, if any), a gap, the weight, the
        // burden's thresholds, a gap, the footer, frame.
        let width = WIDTH.min(console.cols() as i32) - 4;
        let birth = fit_parts(&self.birth, width);
        let stars = stars_lines(&self.stars, width);
        let identity_rows = match self.identity.len() {
            0 => 0,
            n => (n + birth.len() + stars.len()) as i32 + self.kept.len() as i32 + 1,
        };
        let thresholds = (self.load.as_ref()).map_or(Vec::new(), |l| thresholds(l, width));
        // A comma ends each line but the last (the width leaves it room).
        let mut conditions = fit_joined(&self.conditions, ", ", width - 5 - NAME_W);
        let last = conditions.len().saturating_sub(1);
        conditions[..last].iter_mut().for_each(|l| l.push(','));
        // The faith's description, dimmed, under its name in the value column.
        let mut faith_lines = (self.faith.as_ref()).map_or(Vec::new(), |f| {
            super::menu::wrap(&f.description, width - 4 - NAME_W)
        });
        let status_rows = self.resources.len() as i32
            + i32::from(self.alignment.is_some())
            + i32::from(self.faith.is_some())
            + i32::from(self.standing.is_some())
            + i32::from(self.oath_kills.is_some())
            + self.guilds.len() as i32
            + conditions.len() as i32
            + i32::from(!self.diseases.is_empty())
            + self.resistances.len() as i32;
        let mut h = Stat::COUNT as i32 + 16 + identity_rows + thresholds.len() as i32 + status_rows;
        // The description is what the sheet can spare: whole where the console has room
        // for it, else left out, so it never pushes the rows below it off a short console.
        if h + faith_lines.len() as i32 <= console.rows() as i32 {
            h += faith_lines.len() as i32;
        } else {
            faith_lines.clear();
        }
        let panel = Panel::new(console, &format!(" {} ", ui(T::TITLE)), WIDTH, h);
        super::info_tabs::draw_tabs(console, &panel, super::ScreenName::Character);
        let x = panel.inner_x();
        // Rows from the footer's down would draw over it, or the frame, of a panel cut short.
        let fits = |y: i32| y < panel.y + panel.h - 2;
        let mut y = panel.y + 2;
        if fits(y) {
            console.print(x, y, &self.name, ACCENT);
        }
        y += 2;
        for (label, value) in &self.identity {
            // `Race    Dwarf`: the value lines up with the stat names.
            if fits(y) {
                console.print_in(x, y, label, TEXT_DIM, LABEL_W - 1);
                console.print(x + LABEL_W, y, value, TEXT);
            }
            y += 1;
        }
        for line in &birth {
            if fits(y) {
                console.print(x, y, line, TEXT);
            }
            y += 1;
        }
        for (i, line) in stars.iter().enumerate() {
            // `Stars   Fleet, Slight, Supple`: dimmed, the names lined up with the values.
            if fits(y) {
                if i == 0 {
                    console.print_in(x, y, &ui(T::STARS), TEXT_DIM, LABEL_W - 1);
                }
                console.print(x + LABEL_W, y, line, TEXT_DIM);
            }
            y += 1;
        }
        for (i, beast) in self.kept.iter().enumerate() {
            // `With    Snel, a hound`: the beasts at the character's side, a
            // companion and a familiar each on its own row.
            if fits(y) {
                if i == 0 {
                    console.print_in(x, y, &ui(T::WITH), TEXT_DIM, LABEL_W - 1);
                }
                console.print(x + LABEL_W, y, beast, TEXT);
            }
            y += 1;
        }
        y += i32::from(!self.identity.is_empty());
        self.draw_attacks(console, x + ATTACKS_X, y, width - ATTACKS_X, fits);
        for (stat, score) in self.scores.iter() {
            // `St  Strength      12`: the abbreviation, the name, the score right-aligned.
            if fits(y) {
                let color = if score < self.base[stat] {
                    LOWERED
                } else {
                    TEXT
                };
                console.print(x, y, &word(stat.abbrev(), "bare"), TEXT_DIM);
                console.print(x + 4, y, &word(stat.name(), "Bare"), TEXT);
                console.print(x + 4 + NAME_W, y, &format!("{score:>2}"), color);
            }
            y += 1;
        }
        y += 1;
        // `Lv  Level  3`, `XP  Experience  85 / 120` (the total alone at the highest level),
        // `HP  Hit points  18/24`, and `Dv  Defence  15` in the stats' columns, with
        // `MP  Mana  5/12` beside the hit points and `Pv  Protection  3` beside the Defence.
        let (hp, max) = self.hp;
        let (mana, max_mana) = self.mana;
        let mana = (
            ui(T::ABBREV_MANA),
            ui(T::MANA),
            ui_with(T::VALUE_MAX, &value_max(mana, max_mana)),
        );
        let protection = (
            ui(T::ABBREV_PROTECTION),
            ui(T::PROTECTION),
            format!("{:>2}", self.protection),
        );
        for (abbrev, name, value, beside) in [
            (
                ui(T::ABBREV_LEVEL),
                ui(T::LEVEL),
                self.progress.level.to_string(),
                None,
            ),
            (
                ui(T::ABBREV_EXPERIENCE),
                ui(T::EXPERIENCE),
                experience_text(&self.progress),
                None,
            ),
            (
                String::new(),
                ui(T::TALENTS),
                self.talents.to_string(),
                None,
            ),
            (
                ui(T::ABBREV_HIT_POINTS),
                ui(T::HIT_POINTS),
                ui_with(T::VALUE_MAX, &value_max(hp, max)),
                Some(mana),
            ),
            (
                ui(T::ABBREV_DEFENCE),
                ui(T::DEFENCE),
                format!("{:>2}", self.defence),
                Some(protection),
            ),
            (String::new(), ui(T::STANCE), self.stance.clone(), None),
        ] {
            if fits(y) {
                console.print_in(x, y, &abbrev, TEXT_DIM, 3);
                console.print_in(x + 4, y, &name, TEXT, NAME_W - 1);
                console.print(x + 4 + NAME_W, y, &value, TEXT);
                if let Some((abbrev, name, value)) = beside {
                    let x = x + 4 + NAME_W + BESIDE;
                    console.print_in(x, y, &abbrev, TEXT_DIM, 3);
                    console.print_in(x + 4, y, &name, TEXT, BESIDE_NAME_W - 1);
                    console.print(x + 4 + BESIDE_NAME_W, y, &value, TEXT);
                }
            }
            y += 1;
        }
        // `    Rage          7/20`: each resource held, under the stance.
        for (name, value) in &self.resources {
            if fits(y) {
                console.print(x + 4, y, name, TEXT);
                console.print(x + 4 + NAME_W, y, value, TEXT);
            }
            y += 1;
        }
        // `    Shield        12`: the temporary hit points left, while a shield holds.
        if let Some(shield) = self.shield {
            if fits(y) {
                console.print_in(x + 4, y, &ui(T::SHIELD), TEXT, NAME_W - 1);
                console.print(x + 4 + NAME_W, y, &shield.to_string(), TEXT);
            }
            y += 1;
        }
        // `    Alignment     Kind`: the band, never the score.
        if let Some(band) = &self.alignment {
            if fits(y) {
                console.print_in(x + 4, y, &ui(T::ALIGNMENT), TEXT, NAME_W - 1);
                console.print(x + 4 + NAME_W, y, band, TEXT);
            }
            y += 1;
        }
        // `    Faith         the Mynster`: the faith they profess.
        if let Some(faith) = &self.faith {
            if fits(y) {
                console.print_in(x + 4, y, &ui(T::FAITH), TEXT, NAME_W - 1);
                console.print(x + 4 + NAME_W, y, &faith.name, TEXT);
            }
            y += 1;
        }
        // `                  The humans' church of the Light: ...`: what the faith is, wrapped.
        for line in &faith_lines {
            if fits(y) {
                console.print(x + 4 + NAME_W, y, line, TEXT_DIM);
            }
            y += 1;
        }
        // `    Standing      Heard`: where they stand with their god, never the score.
        if let Some(standing) = &self.standing {
            if fits(y) {
                console.print_in(x + 4, y, &ui(T::STANDING), TEXT, NAME_W - 1);
                console.print(x + 4 + NAME_W, y, standing, TEXT);
            }
            y += 1;
        }
        // `    Oath kills    37`: the tally of a dwarf's Slayer's Oaths.
        if let Some(kills) = self.oath_kills {
            if fits(y) {
                console.print_in(x + 4, y, &ui(T::OATH_KILLS), TEXT, NAME_W - 1);
                console.print(x + 4 + NAME_W, y, &kills.to_string(), TEXT);
            }
            y += 1;
        }
        // `    Guild         Tin of the Weyfarers' Gilde`: the title in its metal's colour.
        for (title, color, guild) in &self.guilds {
            if fits(y) {
                let at = x + 4 + NAME_W;
                console.print_in(x + 4, y, &ui(T::GUILD), TEXT, NAME_W - 1);
                // The row in the text's words, then the title over it in its metal's colour.
                let args = [
                    ("title", Arg::text(title.as_str())),
                    ("guild", guild.clone().into()),
                ];
                let row = ui_with(T::GUILD_RANK, &args);
                console.print(at, y, &row, TEXT);
                if let Some(i) = row.find(title.as_str()) {
                    console.print(at + row[..i].chars().count() as i32, y, title, *color);
                }
            }
            y += 1;
        }
        // `    Status        Bleeding, Poisoned, Hungry, Burdened`: names only, never how bad,
        // every one, wrapped under each other.
        for (i, line) in conditions.iter().enumerate() {
            if fits(y) {
                if i == 0 {
                    console.print_in(x + 4, y, &ui(T::STATUS), TEXT, NAME_W - 1);
                }
                console.print(x + 4 + NAME_W, y, line, LOWERED);
            }
            y += 1;
        }
        // `    Diseased      Filth fever`: the diseases they know they have, as written (`{diseases:Bare}`).
        if !self.diseases.is_empty() {
            if fits(y) {
                let names = disease_names(&self.diseases);
                console.print_in(x + 4, y, &ui(T::DISEASED), TEXT, NAME_W - 1);
                console.print(x + 4 + NAME_W, y, &names, LOWERED);
            }
            y += 1;
        }
        // `    Resistant to  fire, cold`, `    Vulnerable to acid`: words, never a percentage.
        for (resistance, kinds) in &self.resistances {
            if fits(y) {
                let color = if *resistance == ResistanceWord::Vulnerable {
                    LOWERED
                } else {
                    TEXT
                };
                console.print(x + 4, y, &word(resistance.label(), "Bare"), TEXT);
                console.print(x + 4 + NAME_W, y, kinds, color);
            }
            y += 1;
        }
        y += 1;
        if fits(y) {
            let w = &self.weight;
            // `Carrying 28.4 kg (burdened)`: the burden is named when there is one; the body's own
            // weight never (its words are the birth line's).
            let burden = (self.load.map(|l| l.burden())).filter(|b| *b != Burden::Unburdened);
            let weight = match (w.carried, burden) {
                (0, _) => ui(T::WEIGHT_NOTHING),
                (carried, burden) => {
                    let carried = ("carried", Arg::text(format_weight(carried)));
                    match burden {
                        Some(b) => ui_with(
                            T::WEIGHT_BURDENED,
                            &[carried, ("burden", Arg::text(b.id()))],
                        ),
                        None => ui_with(T::WEIGHT_CARRYING, &[carried]),
                    }
                }
            };
            console.print(x, y, &weight, TEXT);
        }
        for line in &thresholds {
            y += 1;
            if fits(y) {
                console.print(x, y, line, TEXT_DIM);
            }
        }
        let close = match bindings.keys_of(KeyCommand::Character).first() {
            Some(key) => ui_with(T::CLOSE_OWN, &[("own", Arg::text(key.display()))]),
            None => ui(T::CLOSE),
        };
        let footer = match bindings.keys_of(KeyCommand::Skills).first() {
            Some(key) => {
                let skills = ui_with(T::SKILLS, &[("own", Arg::text(key.display()))]);
                format!("{close}   {skills}")
            }
            None => close,
        };
        panel.footer(console, &footer);
    }
}

/// Experience as shown: `85 / 120`, the total and the total at which the next level comes; just
/// the total at the highest level.
pub fn experience_text(progress: &Progress) -> String {
    match progress.next {
        Some(next) => ui_with(
            T::EXPERIENCE_NEXT,
            &[
                ("xp", Arg::Number(i64::from(progress.xp))),
                ("next", Arg::Number(i64::from(next))),
            ],
        ),
        None => progress.xp.to_string(),
    }
}

/// The Stars line's names, fitted to `width` cells after the label: one
/// line, two at most (the second ending in "…" if even that is too little).
fn stars_lines(names: &[String], width: i32) -> Vec<String> {
    let mut lines = fit_joined(names, ", ", width - 8);
    if lines.len() > 2 {
        lines.truncate(2);
        lines[1].push('…');
    }
    lines
}

/// Age on `now`, birthday, and birth sign, as shown: `Age 27`, `born 3 Seedtide 1417`, `year of
/// the Fire Manticore` (no sign without a horoscope).
pub fn birth_parts(character: &Character, content: &Content, now: GameTime) -> Vec<String> {
    let age = Arg::Number(i64::from(character.age_on(now)));
    let mut parts = vec![
        ui_with(T::AGE, &[("age", age)]),
        ui_with(T::BORN, &[("date", character.born.arg())]),
    ];
    if let Some(sign) = character.sign_arg(content) {
        parts.push(ui_with(T::YEAR_OF, &[("sign", sign)]));
    }
    parts
}

/// What the character screen says of a body, a part of the birth line: `tall and heavy-set`,
/// `of middling height and build`; never a number.
pub fn looks_part(looks: Looks) -> String {
    let height = match looks.height {
        Height::VeryShort => Some(T::HEIGHT_VERY_SHORT),
        Height::Short => Some(T::HEIGHT_SHORT),
        Height::Middling => None,
        Height::Tall => Some(T::HEIGHT_TALL),
        Height::VeryTall => Some(T::HEIGHT_VERY_TALL),
    };
    let build = match looks.build {
        Build::Slight => Some(T::BUILD_SLIGHT),
        Build::Slim => Some(T::BUILD_SLIM),
        Build::Middling => None,
        Build::Sturdy => Some(T::BUILD_STURDY),
        Build::HeavySet => Some(T::BUILD_HEAVY_SET),
        Build::Massive => Some(T::BUILD_MASSIVE),
    };
    let text = |id| Arg::text(ui(id));
    match (height, build) {
        (Some(h), Some(b)) => ui_with(T::LOOKS_BOTH, &[("height", text(h)), ("build", text(b))]),
        (Some(h), None) => ui_with(T::LOOKS_HEIGHT, &[("height", text(h))]),
        (None, Some(b)) => ui_with(T::LOOKS_BUILD, &[("build", text(b))]),
        (None, None) => ui(T::LOOKS_MIDDLING),
    }
}

/// `parts` joined with ` · ` into lines of at most `width` characters, a new line where the next
/// part would not fit: `Age 27 · born 3 Seedtide 1417 · year of the Fire Manticore`.
pub fn fit_parts(parts: &[String], width: i32) -> Vec<String> {
    fit_joined(parts, " · ", width)
}

/// `parts` joined with `sep` into lines of at most `width` characters, a new line where the next
/// part would not fit.
pub fn fit_joined(parts: &[String], sep: &str, width: i32) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    let sep_len = sep.chars().count();
    for part in parts {
        match lines.last_mut() {
            Some(line)
                if (line.chars().count() + sep_len + part.chars().count()) as i32 <= width =>
            {
                line.push_str(sep);
                line.push_str(part);
            }
            _ => lines.push(part.clone()),
        }
    }
    lines
}

/// The weights at which the player's burden changes, in lines of at most
/// `width` characters: `Burdened over 15 kg, strained over 30 kg, overloaded over 45 kg`.
pub fn thresholds(load: &Load, width: i32) -> Vec<String> {
    let mut parts: Vec<String> = (load.over().into_iter().enumerate())
        .map(|(i, part)| word(part, if i == 0 { "Bare" } else { "bare" }))
        .collect();
    let last = parts.len() - 1;
    for part in &mut parts[..last] {
        part.push(',');
    }
    fit_joined(&parts, " ", width)
}

/// A standing's one word on the character screen.
fn standing_word(standing: ascmearc_core::content::Standing) -> String {
    use ascmearc_core::content::Standing;
    ui(match standing {
        Standing::Chosen => T::STANDING_CHOSEN,
        Standing::Exalted => T::STANDING_EXALTED,
        Standing::Blessed => T::STANDING_BLESSED,
        Standing::Favoured => T::STANDING_FAVOURED,
        Standing::Heard => T::STANDING_HEARD,
        Standing::Unheard => T::STANDING_UNHEARD,
        Standing::Shunned => T::STANDING_SHUNNED,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::KeyBinding;
    use ascmearc_core::content::{CombatStance, Content};
    use ascmearc_core::{Action, Dir, Positions, World};
    use std::sync::Arc;

    /// The showcase's thief, professing the Mynster (everyone starts faithless, #2810: the
    /// sheet's faith rows come with one held).
    fn showcase() -> World {
        let content = Arc::new(ascmearc_assets::content().expect("content"));
        let mut world = World::new(content, "showcase", None).expect("world");
        world.apply(&Action::Profess("mynster".into()));
        world
    }

    fn text(console: &Console) -> Vec<String> {
        (0..console.rows() as i32)
            .map(|y| {
                (0..console.cols() as i32)
                    .map(|x| console.get(x, y).map_or(' ', |c| c.ch))
                    .collect()
            })
            .collect()
    }

    fn drawn(world: &World, cols: u32, rows: u32) -> Vec<String> {
        let screen = CharacterScreen::new(Some(&world.perception()));
        let mut console = Console::default();
        console.resize(cols, rows);
        screen.draw(&mut console, &Bindings::default());
        text(&console)
    }

    #[test]
    fn shows_the_name_scores_and_weight() {
        let mut world = showcase();
        // Pick up the start room's jerkin, for something carried.
        world.apply(&Action::Move(Dir::SW));
        world.apply(&Action::Move(Dir::SW));
        world.apply(&Action::PickUp(Positions::of([0])));
        let text = drawn(&world, 80, 34);
        let row = |needle: &str| {
            text.iter()
                .find(|l| l.contains(needle))
                .unwrap_or_else(|| panic!("{needle} in {text:#?}"))
        };
        assert!(row(" Character ").contains('┌') || row(" Character ").contains('─'));
        // The character's name heads it.
        assert!(
            row("Tamsin")
                .trim_matches(|c| c == ' ' || c == '│')
                .starts_with("Tamsin")
        );
        for expected in [
            "Race    Human",
            "Class   Thief",
            "Age 34 · of middling height and build · born 29 Greenleaf 1410",
            "year of the Water Basilisk",
            "St  Strength      10",
            "Dx  Dexterity     13",
            "To  Toughness     10",
            "In  Intelligence  11",
            "Wi  Willpower     12",
            "Pr  Presence       9",
            // Toughness 10 and a human's 5 (a class adds none, #2807); Defence 10 and
            // Dexterity's and Dodging's shares, and no Protection beside it.
            // Beside them a human's 5 mana, and the mental stats' +0, +1, and -1.
            "HP  Hit points    15/15   MP  Mana       5/5",
            "Dv  Defence       12      Pv  Protection  0",
            "Lv  Level         1",
            // A human thief's level 2: 128 × a human's 100 %.
            "XP  Experience    0 / 128",
            // A thief starts Callous: the band, never the score.
            "    Alignment     Callous",
        ] {
            row(expected);
        }
        assert!(row("Stance").contains("Neutral"));
        world.apply(&Action::SetStance(CombatStance::Aggressive.to_string()));
        // Rows taller: one for the standing, and two for the faith's description.
        let text = drawn(&world, 80, 34);
        assert!(
            (text.iter()).any(|l| l.contains("Stance") && l.contains("Aggressive")),
            "{text:#?}"
        );
        row("Carrying 3.9 kg");
        // St 10 To 10: a limit of 45 kg, by thirds; the line right below the weight.
        let at = |needle: &str| text.iter().position(|l| l.contains(needle));
        let thresholds = "Burdened over 15 kg, strained over 30 kg, overloaded over 45 kg";
        assert_eq!(at(thresholds), at("Carrying 3.9 kg").map(|y| y + 1));
        row("@ or Esc close   A skills");
        let empty_handed = drawn(&showcase(), 80, 34);
        assert!(
            (empty_handed.iter()).any(|l| l.contains("Carrying 400 g")),
            "{empty_handed:#?}"
        );
    }

    #[test]
    fn names_the_guild_rank_in_its_metals_colour() {
        let content = Arc::new(ascmearc_assets::content().expect("content"));
        let mut world = World::new(content.clone(), "ceaptun", None).expect("Cēaptūn");
        assert!(!drawn(&world, 80, 30).join("\n").contains("Guild"));
        // Beside Wat One-Eye in the Gildhalle (put there, #2931), and the first link of his
        // chain.
        let walk = "goto:81,26 ask:S:quest-guild_quarry";
        for action in ascmearc_core::action::parse_actions(walk).expect("actions") {
            world.apply(&action);
        }
        let screen = CharacterScreen::new(Some(&world.perception()));
        let mut console = Console::default();
        console.resize(80, 33);
        screen.draw(&mut console, &Bindings::default());
        let text = text(&console);
        let y = (text.iter())
            .position(|l| l.contains("    Guild         Tin of the Weyfarers' Gilde"))
            .unwrap_or_else(|| panic!("{text:#?}"));
        let x = text[y].find("Tin").expect("the title") as i32;
        let x = text[y][..x as usize].chars().count() as i32;
        let tin = content.material(content.material_id("tin").expect("tin"));
        assert_eq!(console.get(x, y as i32).map(|c| c.fg), tin.color);
        assert_eq!(console.get(x + 4, y as i32).map(|c| c.fg), Some(TEXT));
    }

    #[test]
    fn leaves_the_faiths_description_out_on_a_short_console() {
        let world = showcase();
        let has = |text: &[String], needle: &str| text.iter().any(|l| l.contains(needle));
        let described = |text: &[String]| has(text, "church of the Light");
        // The shortest console that shows the description shows it whole, and every row below.
        let rows = (20..60)
            .find(|&rows| described(&drawn(&world, 80, rows)))
            .expect("the description on a tall console");
        let tall = drawn(&world, 80, rows);
        assert!(
            has(&tall, "penance") && has(&tall, "@ or Esc close"),
            "{tall:#?}"
        );
        // A row shorter, it is left out, and the rows below it keep their places on the sheet.
        let short = drawn(&world, 80, rows - 1);
        for needle in [
            "Faith",
            "Standing",
            "Carrying",
            "Burdened over",
            "@ or Esc close",
        ] {
            assert!(has(&short, needle), "{needle}: {short:#?}");
        }
        assert!(!has(&short, "penance"), "{short:#?}");
    }

    #[test]
    fn every_standing_has_its_own_word() {
        use ascmearc_core::content::Standing;
        let words = Standing::ALL.map(standing_word);
        assert_eq!(
            words,
            [
                "Chosen", "Exalted", "Blessed", "Favoured", "Heard", "Unheard", "Shunned"
            ]
        );
    }

    #[test]
    fn names_the_burden_and_wraps_the_thresholds_to_the_width() {
        let mut world = showcase();
        let load = world.perception().own_load();
        assert_eq!(
            thresholds(&load, 68),
            ["Burdened over 15 kg, strained over 30 kg, overloaded over 45 kg"]
        );
        assert_eq!(
            thresholds(&load, 44),
            [
                "Burdened over 15 kg, strained over 30 kg,",
                "overloaded over 45 kg"
            ]
        );
        // Two chain mails (22 kg) for average scores (St 10 To 10: burdened over 15 kg).
        world = crate::ui::hoard();
        world.apply(&Action::PickUp(Positions::default()));
        let text = drawn(&world, 80, 30).join("\n");
        for expected in [
            "Carrying 22 kg (burdened)",
            "Burdened over 15 kg, strained over 30 kg, overloaded over 45 kg",
        ] {
            assert!(text.contains(expected), "{expected:?} in\n{text}");
        }
    }

    #[test]
    fn lists_status_effects_and_marks_the_scores_they_lower() {
        let mut world = showcase();
        assert!(!drawn(&world, 80, 30).join("\n").contains("Status"));
        // Strong poison (four degrees) and a wound.
        for status in ["poisoned", "poisoned", "poisoned", "poisoned", "bleeding"] {
            world.apply(&Action::Afflict(status.into()));
        }
        let text = drawn(&world, 80, 33);
        let joined = text.join("\n");
        for expected in [
            "St  Strength       9",
            "Dx  Dexterity     12",
            "To  Toughness     10",
            "Status        Bleeding, Poisoned",
        ] {
            assert!(joined.contains(expected), "{expected:?} in\n{joined}");
        }
        // The lowered scores in their own color.
        let screen = CharacterScreen::new(Some(&world.perception()));
        let mut console = Console::default();
        console.resize(80, 30);
        screen.draw(&mut console, &Bindings::default());
        let y = text
            .iter()
            .position(|l| l.contains("St  Strength"))
            .expect("St");
        let score = (0..80)
            .filter_map(|x| console.get(x, y as i32))
            .find(|c| c.ch == '9')
            .expect("the score");
        assert_eq!(score.fg, LOWERED);
    }

    #[test]
    fn lists_every_condition_the_status_bar_can_show_wrapped() {
        // Burdened in the hoard, with five statuses: more than a narrow bar holds (#1695).
        let mut world = crate::ui::hoard();
        world.apply(&Action::PickUp(Positions::default()));
        for status in ["bleeding", "poisoned", "fortified", "owl_eyed", "staggered"] {
            world.apply(&Action::Afflict(status.into()));
        }
        let view = world.perception();
        let named: Vec<String> = (crate::ui::conditions(&view).into_iter())
            .map(|s| s.text)
            .collect();
        assert!(named.contains(&"Burdened".to_string()), "{named:?}");
        assert!(named.len() >= 6, "{named:?}");
        let text = drawn(&world, 60, 40);
        let at = text.iter().position(|l| l.contains("Status")).expect("row");
        let rows = text[at..]
            .iter()
            .take_while(|l| l.contains(", ") || l.contains("Burdened"));
        let listed = rows.map(|l| {
            l.trim_matches(['│', ' '])
                .trim_start_matches("Status")
                .trim()
        });
        let listed = listed.collect::<Vec<_>>().join(" ");
        assert!(
            listed.contains(&named.join(", ")),
            "{named:?} in {listed:?}"
        );
        assert!(
            text[at].trim_end_matches(['│', ' ']).ends_with(','),
            "{}",
            text[at]
        );
    }

    #[test]
    fn names_a_disease_once_known_and_shows_its_stat_damage() {
        use ascmearc_core::Rest;
        use ascmearc_core::time::Duration;
        let mut world = crate::ui::hoard();
        world.apply(&Action::Infect("the_shakes".into()));
        let day = Action::Rest(Rest::For(Duration::hours(24)));
        world.apply(&day);
        // It shows: Diseased, but not yet which disease.
        let text = drawn(&world, 80, 30).join("\n");
        assert!(text.contains("Status        Diseased"), "{text}");
        assert!(!text.contains("shakes"), "{text}");
        // A day later it has progressed once: named. (A check lost shows as Dexterity lowered.)
        // Hunger may cut a rest short ("You are getting hungry."): rest on until it has.
        for _ in 0..4 {
            if world.perception().own_diseases().next().is_some() {
                break;
            }
            world.apply(&day);
        }
        let text = drawn(&world, 80, 30).join("\n");
        for expected in ["Status        Diseased", "Diseased      The shakes"] {
            assert!(text.contains(expected), "{expected:?} in\n{text}");
        }
        let dexterity = world.perception().own_scores()[Stat::Dexterity];
        assert!(
            text.contains(&format!("Dx  Dexterity     {dexterity:>2}")),
            "{text}"
        );
        assert_eq!(world.perception().own_base_scores()[Stat::Dexterity], 10);
    }

    #[test]
    fn names_a_disease_without_an_article_as_written() {
        // "Filth fever", not "The filth fever": a screen says the name as written
        // (`{diseases:Bare}`), as main did; "The shakes" keeps its own article. Two are one
        // list, capitalised once: "the shakes" second keeps its small letter.
        let world = crate::ui::hoard();
        let content = world.content();
        let named = |id: &str| heal::phrase(content, content.disease_id(id).expect(id));
        let mut screen = CharacterScreen::new(Some(&world.perception()));
        for (ids, shown) in [
            (&["filth_fever"][..], "Filth fever"),
            (&["the_shakes"][..], "The shakes"),
            (
                &["filth_fever", "the_shakes"][..],
                "Filth fever and the shakes",
            ),
        ] {
            screen.diseases = ids.iter().map(|id| named(id)).collect();
            let mut console = Console::default();
            console.resize(80, 30);
            screen.draw(&mut console, &Bindings::default());
            let text = text(&console).join("\n");
            assert!(text.contains(&format!("Diseased      {shown}")), "{text}");
        }
    }

    #[test]
    fn never_shows_potentials_or_modifiers() {
        let world = showcase();
        let mut text = drawn(&world, 80, 30).join("\n");
        // The attacks' numbers are the one exception (the owner's): take them out first.
        let view = world.perception();
        for attack in view.own_attacks() {
            let numbers = ui_msg(attack.summary(view.content()));
            assert!(text.contains(&numbers), "{numbers:?} in\n{text}");
            text = text.replace(&numbers, "");
        }
        // The showcase player's potentials (16 each), and their modifiers (+2, -1), appear
        // nowhere else; neither do signs or the words.
        for hidden in ["16", "+", "-", "otential", "odifier"] {
            assert!(!text.contains(hidden), "{hidden:?} in\n{text}");
        }
    }

    #[test]
    fn shows_the_chosen_character_and_nothing_without_one() {
        let content = Arc::new(ascmearc_assets::content().expect("content"));
        let spec = "half_orc,witch".parse().expect("a character");
        let world =
            World::with_character(content.clone(), "showcase", None, Some(&spec)).expect("world");
        let text = drawn(&world, 80, 30).join("\n");
        for expected in ["Race    Half-orc", "Class   Witch", "year of the"] {
            assert!(text.contains(expected), "{expected:?} in\n{text}");
        }
        // No row names a gender (#3546).
        assert!(!text.contains("Gender"), "{text}");
        let mut files = ascmearc_assets::files();
        files.insert(
            "scenarios/plain.toml",
            "name = \"P\"\nstart_level = \"hub\"\n",
        );
        let content = Arc::new(Content::load(&files).expect("valid"));
        let plain = World::new(content, "plain", None).expect("world");
        let text = drawn(&plain, 80, 30).join("\n");
        assert!(!text.contains("Race") && !text.contains("Class"), "{text}");
        assert!(!text.contains("Age") && !text.contains("born"), "{text}");
        assert!(text.contains("St  Strength      10"), "{text}");
    }

    #[test]
    fn the_age_counts_birthdays_and_the_parts_fit_the_width() {
        let world = showcase();
        let c = world.character().expect("a character").clone();
        let content = world.content().clone();
        let parts = birth_parts(&c, &content, world.time());
        assert_eq!(
            parts,
            [
                "Age 34",
                "born 29 Greenleaf 1410",
                "year of the Water Basilisk"
            ]
        );
        assert_eq!(
            fit_parts(&parts, 60),
            ["Age 34 · born 29 Greenleaf 1410 · year of the Water Basilisk"]
        );
        assert_eq!(
            fit_parts(&parts, 44),
            [
                "Age 34 · born 29 Greenleaf 1410",
                "year of the Water Basilisk"
            ]
        );
        assert_eq!(fit_parts(&parts, 5).len(), 3);
        // Past the birthday (29 Greenleaf), a year older.
        let later =
            ascmearc_core::time::GameTime::from_calendar(1445, 5, 29, 0, 0).expect("a date");
        assert_eq!(birth_parts(&c, &content, later)[0], "Age 35");
    }

    #[test]
    fn closes_on_its_key_esc_or_enter() {
        let b = Bindings::default();
        let mut screen = CharacterScreen::new(None);
        assert_eq!(screen.handle(&Press::typed('a'), &b), ScreenAction::Stay);
        assert_eq!(
            screen.handle(&Press::nav(Nav::Down), &b),
            ScreenAction::Stay
        );
        let at = Press {
            binding: KeyBinding::from_text("@"),
            ..Press::typed('@')
        };
        assert_eq!(screen.handle(&at, &b), ScreenAction::Close);
        assert_eq!(
            screen.handle(&Press::nav(Nav::Back), &b),
            ScreenAction::Close
        );
        assert_eq!(
            screen.handle(&Press::nav(Nav::Enter), &b),
            ScreenAction::Close
        );
        let s = Press {
            binding: KeyBinding::from_text("A"),
            ..Press::typed('A')
        };
        assert_eq!(
            screen.handle(&s, &b),
            ScreenAction::Open(ScreenName::Skills)
        );
    }

    #[test]
    fn draws_in_small_consoles() {
        let world = showcase();
        for (cols, rows) in [(48, 15), (30, 8), (5, 3), (0, 0)] {
            let text = drawn(&world, cols, rows);
            assert_eq!(text.len(), rows as usize);
        }
        let screen = CharacterScreen::new(None);
        let mut console = Console::default();
        console.resize(40, 12);
        screen.draw(&mut console, &Bindings::default());
    }
}
