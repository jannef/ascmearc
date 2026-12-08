//! The one Pray (`docs/dev/prayer.md`; the design `docs/design/prayer-streamlined.md` §2.2): the
//! Faith group's ability, `pray`, had by everyone with a faith. On or beside an altar it prays at
//! the altar (`altar.rs`: the prayer below at an altar of the player's own faith, heresy at the
//! other side's, `heresy.rs`, the gamble at an old one, refused at any other); anywhere else it is
//! the prayer below. A prayer answers what ails the player most among the uses they hold, in the
//! priority order of `data/prayer.toml`: the **band of favour** of their standing with their god
//! ([`held_prayer`]; `prayer.toml`'s `[[favour]]`, the design §2.3, the same for everyone, whatever
//! their class), which also names Pray and says what it does ([`prayer_title`]). It is paid for in
//! the god's regard (piety), and a hidden **strain** ([`Strain`]) that every answered prayer raises
//! and time lowers tells whether the god is tired of being asked.
//!
//! - **The face**: the player's faith's ([`Actor::prayer_face`]): the holy powers or the dark
//!   ones, each with its own words and titles; the faith may say any line its own way
//!   ([`World::prayer_line`]). The dark powers answer the same problems with a twist
//!   (`dark_face.rs`: a plague and a poison passed on, a hex turned back, a meal to the brim).
//! - **Refused** (no time, nothing taken): without a faith, with a faith whose god answers
//!   nothing here (the Frogs Beyond; the Big Ones away from their altar), while a status blocks
//!   casting, without the file, or with nothing among the uses held to answer (the `nothing`
//!   line; below `heard` the uses judged are the lowest band's). A disease still brewing is no
//!   problem of its own, so a prayer tells the player nothing of one.
//! - **Unheard**: below the standing `heard` (a piety under 0, `standing.rs`): the `unheard`
//!   line, a cast's time, no price, no strain, no draw.
//! - **Answered, always**: a cast's time; the first `answers` problems (every one with `all`,
//!   and every resource pool filled) are fixed, each through its one place, each said in the
//!   face's or the faith's words; the statuses and diseases it ends say nothing of their own.
//!   The curse and identify uses are the temple's services (`World::decurse`, `World::identify`
//!   on every stack not known), which name each thing: their line comes first.
//!   Then the **price** is taken off the player's piety with their god
//!   (`Price::at` of the piety the prayer found, times the place's percent and the player's
//!   talents' (Ordained's `prayer_price`), rounded up once: `[place] own` at an altar of their
//!   own faith), whole even below 0; and the strain rises by
//!   `strain`. A prayer that found the strain above `patience` asked too much: after all that,
//!   the god's wrath falls (`wrath.rs`, [`Trigger::Weary`], the face's `weary` line).
//!
//! - **Worship** (`worship.rs`): where the god is near (a living altar of the player's own faith,
//!   the Big Ones' crude one for them), a prayer with nothing to answer, or one its god does not
//!   hear, is worship instead of the refusal or the silence.
//!
//! The strain is lazy: its value at a moment, less a point for every `decay` since; reading it
//! writes nothing, so however time is cut it passes the same. Nothing trains. A prayer draws
//! nothing unless it brings wrath.

use super::wrath::Trigger;
use crate::ability::Ability;
use crate::action::{DiseaseNews, Event};
use crate::content::data_line;
use crate::content::{ActionKind, Content, Face, FaithId, Favour, Prayer, PrayerRules};
use crate::content::{OutcomeTier, PrayerUse, Standing};
use crate::hunger::Hunger;
use crate::lang::Msg;
use crate::msg;
use crate::piety::Piety;
use crate::time::GameTime;
use crate::world::Actor;
use crate::world::{Spent, World};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The strain of the player's prayers (saved in `Progress::prayer`): its value at `at`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Strain {
    pub(crate) value: u16,
    pub(crate) at: GameTime,
    /// How fast it passes since `at`, in percent of the rules' `decay`: a worn unique's
    /// `strain_decay` (Swīge's 200, #2112); `None` is 100 ([`World::keep_strain_pace`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) pace: Option<u16>,
}

impl Strain {
    /// Its value at `time`: a point less for every `decay` since `at` (at its `pace`), never
    /// below 0.
    pub(crate) fn now(&self, rules: &PrayerRules, time: GameTime) -> u16 {
        let pace = u64::from(self.pace.unwrap_or(100));
        let passed =
            time.since(self.at).as_seconds() * pace / (rules.decay.as_seconds().max(1) * 100);
        self.value
            .saturating_sub(u16::try_from(passed).unwrap_or(u16::MAX))
    }
}

impl Actor {
    /// Who answers its prayers: its faith's face; `None` without a faith or for a faith with no
    /// face (the Frogs Beyond, the Big Ones).
    pub fn prayer_face(&self, content: &Content) -> Option<Face> {
        self.rare().faith.and_then(|f| content.faith(f).face)
    }
}

/// The prayer `actor` holds wherever it is heard (also for a faith heard only at an altar: the
/// Big Ones' goblin at an altar that hears strangers): the band of favour of its standing with
/// its faith by the scores `piety` (`prayer.toml`'s `[[favour]]`; [`PrayerRules::held`]).
/// `None` without a faith or the rules.
pub(crate) fn held_prayer(
    content: &Content,
    actor: &Actor,
    piety: &BTreeMap<FaithId, Piety>,
) -> Option<Prayer> {
    let standing = super::piety::standing_of(content, piety, actor.rare().faith?);
    content.prayer()?.held(standing)
}

/// The face of `actor`'s prayer and the band of favour of its standing (the scores `piety`):
/// the abilities menu names Pray by the band's title as the face gives it ("Bede", "Orison",
/// "Whisper"; `prayer_title:<standing>.<face>`, [`Content::prayer_title_phrase`]) and shows the
/// band's description. `None` without a faith whose god hears it anywhere, or without the rules.
pub(crate) fn prayer_title<'c>(
    content: &'c Content,
    actor: &Actor,
    piety: &BTreeMap<FaithId, Piety>,
) -> Option<(Face, &'c Favour)> {
    let faith = actor.rare().faith?;
    if !content.faith(faith).hears_anywhere() {
        return None;
    }
    let face = actor.prayer_face(content)?;
    let standing = super::piety::standing_of(content, piety, faith);
    let band = content.prayer()?.band(standing)?;
    Some((face, band))
}

/// Who hears a prayer, and what the place takes of its price: the player's own god anywhere, or
/// an altar (`altar.rs`).
#[derive(Clone, Copy, Debug)]
pub(super) struct Hearer {
    /// The faith whose words are said (its own where it has them, else the face's); `None`: an
    /// unnamed altar's, the face's alone.
    pub(super) words: Option<FaithId>,
    /// Who answers: the twists are the dark face's.
    pub(super) face: Face,
    /// The faith whose standing toward the player is asked, and whose regard pays (their own);
    /// `None`: none is (a stranger at an altar that hears anyone: nothing is paid).
    pub(super) asks: Option<FaithId>,
    /// The percent of the price the place takes (100 away from an altar).
    pub(super) percent: u16,
    /// Whether the place takes worship (`worship.rs`): a living altar of the player's own faith
    /// (the Big Ones' crude one for them).
    pub(super) worships: bool,
}

/// How a prayer went.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Prayed {
    /// Nothing to answer: no time, nothing taken.
    Refused,
    /// Not heard by the standing asked: a cast's time, nothing taken.
    Unheard,
    /// Answered.
    Answered,
    /// Worship (`worship.rs`): a cast's time, no price.
    Worshipped,
}

/// The prayer as the dev dumps show it (ground truth): the strain now and whether it is above
/// the patience (the god is tired), the face that answers, the god's standing, the uses held in
/// priority order, and the answers a prayer gives (`None`: every one).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PrayerState {
    pub strain: u16,
    pub tired: bool,
    pub face: Face,
    pub standing: Standing,
    pub uses: Vec<PrayerUse>,
    pub answers: Option<u8>,
}

impl World {
    /// The prayer the player holds now, wherever it is heard ([`held_prayer`]).
    fn held_prayer(&self) -> Option<Prayer> {
        held_prayer(
            &self.content,
            self.state.player(),
            &self.state.progress.piety,
        )
    }

    /// The player's prayer (dev; `None` without a faith whose god hears them anywhere, or the
    /// rules).
    pub fn prayer_state(&self) -> Option<PrayerState> {
        let rules = self.content.prayer()?;
        let me = self.state.player();
        if !self.content.faith(me.rare().faith?).hears_anywhere() {
            return None;
        }
        let prayer = self.held_prayer()?;
        let strain = self.strain_now();
        Some(PrayerState {
            strain,
            tired: rules.asks_too_much(strain),
            face: me.prayer_face(&self.content)?,
            standing: self.standing(me.rare().faith?),
            uses: (rules.uses.iter())
                .map(|u| u.id)
                .filter(|&u| prayer.answers_to(u))
                .collect(),
            answers: (!prayer.all).then_some(prayer.answers),
        })
    }

    /// `pray` ([`crate::action::Action::Pray`]): at the altar the player is on or beside, the
    /// altar's prayer (`altar.rs`); anywhere else, the prayer (module docs).
    pub(in crate::world) fn pray_action(&mut self, events: &mut Vec<Event>) -> Spent {
        if let Some((at, altar)) = self.prayer_altar() {
            return self.pray_at_altar(at, altar, events);
        }
        self.prayer(events)
    }

    /// The line `field` (`pray`, `nothing`, `unheard`, `stranger`, `weary`) said for a prayer
    /// to `faith` (`None`: an unnamed altar's) in `face`: the faith's own if it says one, else the
    /// face's.
    pub(super) fn prayer_line(&self, faith: Option<FaithId>, face: Face, field: &str) -> Msg {
        let def = faith.map(|f| self.content.faith(f));
        data_line::said(match def.filter(|d| d.words.get(field).is_some()) {
            Some(def) => data_line::faith_words(&def.id, field),
            None => data_line::prayer_words(face, field),
        })
    }

    /// The line of use `id` answered: the faith's own if it says one, else the face's.
    fn prayer_use_line(&self, faith: Option<FaithId>, face: Face, id: PrayerUse) -> Msg {
        let def = faith.map(|f| self.content.faith(f));
        data_line::said(match def.filter(|d| d.uses.contains_key(&id)) {
            Some(def) => data_line::faith_use(&def.id, id),
            None => data_line::prayer_use(id, face),
        })
    }

    /// The player prays away from an altar (module docs).
    fn prayer(&mut self, events: &mut Vec<Event>) -> Spent {
        let content = self.content.clone();
        let me = self.state.player();
        if let Some(why) = Ability::Pray.unavailable(me, &content) {
            let refusal = self.unavailable_msg(why);
            self.say(refusal);
            return Spent::Nothing;
        }
        let (Some(faith), Some(face)) = (me.rare().faith, me.prayer_face(&content)) else {
            return Spent::Nothing;
        };
        let hearer = Hearer {
            words: Some(faith),
            face,
            asks: Some(faith),
            percent: 100,
            worships: false,
        };
        self.pray_to(hearer, events).0
    }

    /// What ails the player among the uses of the prayer they hold, in priority order; `None`
    /// without the rules or a faith (`prayer.toml`, [`held_prayer`]).
    pub(super) fn prayer_problems(&self) -> Option<Vec<PrayerUse>> {
        let rules = self.content.prayer()?;
        let prayer = self.held_prayer()?;
        Some(
            (rules.uses.iter())
                .map(|u| u.id)
                .filter(|&u| prayer.answers_to(u) && self.ails(rules, u))
                .collect(),
        )
    }

    /// The player prays to `hearer`, an attempt of the prayer they hold (module docs): refused
    /// with nothing to answer, unheard below the standing `heard`, else answered in its words
    /// and face, then paid for, the strain raised, and the god's wrath if it asked too much.
    pub(super) fn pray_to(&mut self, hearer: Hearer, events: &mut Vec<Event>) -> (Spent, Prayed) {
        let content = self.content.clone();
        let player = self.state.player;
        let Hearer { words, face, .. } = hearer;
        let (Some(rules), Some(prayer)) = (content.prayer(), self.held_prayer()) else {
            self.say(msg::classes::NOTHING_TO_PRAY_FOR);
            return (Spent::Nothing, Prayed::Refused);
        };
        let problems = self.prayer_problems().unwrap_or_default();
        let unheard = hearer.asks.is_some_and(|f| !self.standing(f).answers());
        // Where the god is near, nothing to ask or no ear to ask it of is worship.
        if (problems.is_empty() || unheard) && self.takes_worship(&hearer) {
            return self.worship(hearer);
        }
        if problems.is_empty() {
            self.say(self.prayer_line(words, face, "nothing"));
            return (Spent::Nothing, Prayed::Refused);
        }
        let spent = Spent::Turn(self.price_of(player, ActionKind::Cast));
        // Not heard: silence, and nothing is taken.
        if unheard {
            self.say(self.prayer_line(words, face, "unheard"));
            return (spent, Prayed::Unheard);
        }
        // The price is of the piety the prayer finds, and the patience of the strain it finds.
        let found = self.strain_now();
        let price = (hearer.asks).map(|f| (f, self.prayer_price(rules, f, hearer.percent)));
        self.say(self.prayer_line(words, face, "pray"));
        let answers = if prayer.all {
            problems.len()
        } else {
            usize::from(prayer.answers.max(1))
        };
        let mut quiet = Vec::new();
        for answer in problems.into_iter().take(answers) {
            let own = words.is_some_and(|f| content.faith(f).uses.contains_key(&answer));
            let line = (rules.use_words(answer).is_some() || own)
                .then(|| self.prayer_use_line(words, face, answer));
            // The temple's services name each thing they touch: the prayer's line comes first.
            let first = matches!(answer, PrayerUse::Curse | PrayerUse::Identify);
            if let Some(line) = line.clone().filter(|_| first) {
                self.say(line);
            }
            self.answer_prayer(rules, answer, face, &mut quiet);
            if let Some(line) = line.filter(|_| !first) {
                self.say(line);
            }
        }
        if prayer.all {
            self.fill_pools();
        }
        // What the prayer ended says nothing of its own: the prayer's lines cover it.
        events.extend(quiet.into_iter().filter(|e| {
            !matches!(
                e,
                Event::Status { began: false, .. }
                    | Event::Disease {
                        news: DiseaseNews::Recovered,
                        ..
                    }
            )
        }));
        if let Some((faith, price)) = price {
            self.pay_piety(faith, price);
        }
        self.state.progress.prayer = Some(Strain {
            value: found.saturating_add(rules.strain),
            at: self.state.time,
            pace: self.strain_pace(),
        });
        if rules.asks_too_much(found) {
            let line = self.prayer_line(words, face, "weary");
            self.divine_wrath(Trigger::Weary, line, OutcomeTier::Minor, events);
        }
        (spent, Prayed::Answered)
    }

    /// What a prayer to `faith` costs now at the place's `percent` (module docs): the price of
    /// the piety it finds, the place's share of it and the talents' (Ordained), rounded up.
    fn prayer_price(&self, rules: &PrayerRules, faith: FaithId, percent: u16) -> i32 {
        let whole = i64::from(rules.price.at(self.piety_score(faith)));
        let mods = self.state.player().talent_mods(&self.content);
        let talents = i64::from(mods.faith.prayer_price.unwrap_or(100));
        let share = whole * i64::from(percent) * talents;
        i32::try_from((share + 9_999) / 10_000).unwrap_or(i32::MAX)
    }

    /// The strain of the player's prayers now (0 without the rules or a prayer yet).
    pub(in crate::world) fn strain_now(&self) -> u16 {
        let (Some(rules), Some(strain)) = (self.content.prayer(), self.state.progress.prayer)
        else {
            return 0;
        };
        strain.now(rules, self.state.time)
    }

    /// Whether `id` ails the player now: the problem its use answers.
    fn ails(&self, rules: &PrayerRules, id: PrayerUse) -> bool {
        let content = &self.content;
        let me = self.state.player();
        let suffers = |status: Option<_>| status.is_some_and(|s| me.effects.has(s));
        match id {
            PrayerUse::Disease => me.rare().diseases.iter().any(|i| i.shown),
            PrayerUse::Poison => suffers(content.ids().poisoned),
            PrayerUse::Wounds => suffers(content.ids().bleeding) || me.hp < me.max_hp(content),
            PrayerUse::Release => rules.release.iter().any(|&s| me.effects.has(s)),
            PrayerUse::Mana => me.mana < me.max_mana(content),
            PrayerUse::Hunger => me.hunger(content).is_some_and(|h| h <= Hunger::Hungry),
            PrayerUse::Restoration => {
                me.rare().damage.is_damaged()
                    || !crate::world::turn::actor::undrained(&me.rare().drained)
            }
            PrayerUse::Curse => self.cursed_worn() > 0,
            PrayerUse::Identify => !self.unidentified().is_empty(),
        }
    }

    /// Use `id` answered by `face`: its problem fixed through its one place, and the dark
    /// face's twist (`dark_face.rs`).
    fn answer_prayer(
        &mut self,
        rules: &PrayerRules,
        id: PrayerUse,
        face: Face,
        events: &mut Vec<Event>,
    ) {
        let content = self.content.clone();
        let player = self.state.player;
        let dark = face == Face::Dark;
        match id {
            PrayerUse::Disease => {
                let diseases: Vec<_> = (self.state.player().rare().diseases.iter())
                    .map(|i| i.disease)
                    .collect();
                for &disease in &diseases {
                    self.end_disease(player, disease, events);
                }
                if dark {
                    self.pass_on_diseases(&diseases);
                }
            }
            PrayerUse::Poison => {
                let ended = self.end_statuses(&[content.ids().poisoned], events);
                if dark {
                    self.pass_on_poison(&ended, events);
                }
            }
            PrayerUse::Wounds => {
                self.end_statuses(&[content.ids().bleeding], events);
                let max = self.state.player().max_hp(&content);
                let me = self.player_mut();
                me.hp = me.hp.max(max);
            }
            PrayerUse::Release => {
                let release: Vec<_> = rules.release.iter().copied().map(Some).collect();
                let ended = self.end_statuses(&release, events);
                if dark {
                    self.turn_hexes_back(&ended, events);
                }
            }
            PrayerUse::Mana => {
                let max = self.state.player().max_mana(&content);
                let me = self.player_mut();
                me.mana = me.mana.max(max);
            }
            PrayerUse::Hunger => {
                let Some(hunger) = content.hunger() else {
                    return;
                };
                // The dark feeds to the brim: one short of Bloated.
                let to = if dark {
                    hunger.states.bloated - 1
                } else {
                    hunger.states.satiated
                };
                if let Some(satiation) = self
                    .player_mut()
                    .rare_held_mut()
                    .and_then(|r| r.satiation.as_mut())
                {
                    satiation.nutrition = satiation.nutrition.max(to);
                }
            }
            PrayerUse::Restoration => self.mend(player),
            // The temple's decursing and identifying, exactly (`world/items/curse.rs`,
            // `world/people/service.rs`).
            PrayerUse::Curse => self.decurse(),
            PrayerUse::Identify => {
                for item in self.unidentified() {
                    self.identify(item);
                }
            }
        }
    }

    /// Every status of `statuses` the player suffers ends; returns what ended.
    fn end_statuses(
        &mut self,
        statuses: &[Option<crate::content::StatusId>],
        events: &mut Vec<Event>,
    ) -> Vec<crate::status::Effect> {
        let player = self.state.player;
        let me = self.player_mut();
        let ended: Vec<crate::status::Effect> = (statuses.iter().flatten())
            .filter_map(|&status| me.effects.get(status).copied())
            .collect();
        for e in &ended {
            me.effects.remove(e.status);
        }
        self.ended(player, &ended, events);
        ended
    }

    /// Every resource pool the player holds fills to its maximum (Miracle's).
    fn fill_pools(&mut self) {
        let player = self.state.player;
        let pools: Vec<_> = (self.state.player().rare().resources.iter())
            .map(|p| p.resource)
            .collect();
        for resource in pools {
            let max = self.resource_max(player, resource);
            self.player_mut().rare_mut().resources.set(resource, max);
        }
    }
}

impl World {
    /// The pace the player's prayer strain passes at now, in percent, if not the usual 100: the
    /// fastest a unique they wear sets (`strain_decay`, Swīge's 200, #2112).
    pub(super) fn strain_pace(&self) -> Option<u16> {
        let content = &self.content;
        let fastest = (self.state.player().worn_uniques(content))
            .map(|u| u.strain_decay)
            .max()?;
        (fastest != 100).then_some(fastest)
    }

    /// Keeps the player's prayer strain passing at the pace of what they wear (once a turn, from
    /// `run_turn`): when the pace has changed (a unique with a `strain_decay` put on or taken
    /// off), the strain is written down as it stands now, to pass at the new pace from here.
    /// Nothing changes while the pace holds, so a run without such a unique saves as before.
    pub(in crate::world) fn keep_strain_pace(&mut self) {
        let (Some(rules), Some(strain)) = (self.content.prayer(), self.state.progress.prayer)
        else {
            return;
        };
        let pace = self.strain_pace();
        if strain.pace == pace {
            return;
        }
        let time = self.state.time;
        self.state.progress.prayer = Some(Strain {
            value: strain.now(rules, time),
            at: time,
            pace,
        });
    }

    /// Takes `amount` of the player's prayer strain off (`None`: all of it), never below 0: a
    /// blow of Scrift's (#2111, `world/combat/shrive.rs`). Nothing without strain (one who has
    /// never prayed).
    pub(in crate::world) fn ease_strain(&mut self, amount: Option<u16>) {
        let (Some(rules), Some(strain)) = (self.content.prayer(), self.state.progress.prayer)
        else {
            return;
        };
        let time = self.state.time;
        let now = strain.now(rules, time);
        if now == 0 {
            return;
        }
        let value = amount.map_or(0, |a| now.saturating_sub(a));
        self.state.progress.prayer = Some(Strain {
            value,
            at: time,
            pace: strain.pace,
        });
    }

    /// Adds `amount` to the player's prayer strain (a rite's, `world/classes/rite.rs`), passing
    /// from now at the pace of what they wear. Nothing without the prayer's rules.
    pub(in crate::world) fn raise_strain(&mut self, amount: u16) {
        if self.content.prayer().is_none() {
            return;
        }
        self.state.progress.prayer = Some(Strain {
            value: self.strain_now().saturating_add(amount),
            at: self.state.time,
            pace: self.strain_pace(),
        });
    }
}
