//! Abilities: every ability the abilities menu can list, from the one
//! registry (`ascmearc_core::ability`).

use super::util::stat_name;
use super::util::{Term, anchored, at_normal_pace, link, percent_of, word};
use ascmearc_core::ability::{Ability, Aim, Source};
use ascmearc_core::check;
use ascmearc_core::content::{
    ActionKind, BASE_TURN, ClassActive, Content, Offer, SignActive, SongCost, SongOn, TalentDef,
    TalentEffect, price,
};
use ascmearc_core::skills::Effect;
use ascmearc_core::stats::Stat;
use ascmearc_core::talent::{FaithEffect, MagicEffect, StealthEffect};
use std::fmt::Write as _;

/// This topic's generated files: name and table (`super::generate`).
pub(super) const TABLES: &[(&str, super::Table)] = &[
    ("abilities.md", abilities),
    ("songs.md", songs),
    ("song-music.md", song_music),
    ("song-odds.md", song_odds),
];

/// Every ability, grouped as the menu groups them (by where they come from) and by name within a
/// group: who has it, what it asks for, what it does, how long it takes at a normal pace, and the
/// section that explains it. A skill used as an action whose use is not in the game yet says so.
pub(super) fn abilities(content: &Content) -> String {
    let mut out = String::from(
        "| Ability | In the menu under | Who has it | Asks for | What it does | Takes at a normal \
         pace | Read more |\n|---|---|---|---|---|---:|---|\n",
    );
    let mut every = Ability::every(content);
    every.sort_by_key(|&a| (source(content, a), a.name(content).to_string()));
    for a in every {
        let who = match a {
            Ability::Sign(active) => match profane_gift(content, active) {
                Some(gift) => format!(
                    "those who are {}, a [profane gift](profane-gifts.md#talent-{})",
                    gift.name,
                    gift.id.replace('_', "-")
                ),
                None => sign_holders(content, active),
            },
            Ability::Class(active) => class_holders(content, active),
            Ability::Spell(spell) => {
                let id = content.spell_of(spell).map_or("", |s| s.id.as_str());
                let who = table_holders(
                    content,
                    |e| matches!(e, TalentEffect::Magic(MagicEffect::Spell { spell }) if spell == id),
                );
                let who = if who.is_empty() {
                    "whoever learns it from a scroll".to_string()
                } else {
                    format!("{who}, or whoever learns it from a scroll")
                };
                let spell = content.spell_of(spell).zip(content.spell_rules());
                let (difficulty, cost) =
                    spell.map_or((0, 0), |(s, r)| (s.difficulty, r.mana(s, 0)));
                format!("{who} (a spell of difficulty {difficulty}, {cost} mana a cast)")
            }
            Ability::Skill(_) => "everyone trained in the skill".into(),
            Ability::Disarm => "everyone trained in Disable device".into(),
            Ability::Listen => "everyone trained in Listen".into(),
            Ability::PickLock => "everyone trained in Open lock".into(),
            Ability::Steal => "everyone trained in Steal".into(),
            Ability::Wedge => "everyone trained in Woodcraft".into(),
            Ability::Mark => content.mark().map_or(String::new(), |r| {
                format!(
                    "everyone with {} {} or more, at any level",
                    content.skill(r.skill).name,
                    r.from
                )
            }),
            Ability::Tame => {
                "everyone trained in Handle animal, at any level (not while they have a companion; \
                 see [Taming](companions.md#taming))"
                    .into()
            }
            Ability::Song(id) => match content.songs().get(id).least {
                0 => "everyone trained in Music, at any level".into(),
                least => format!("everyone with Music {least} or more, at any level"),
            },
            Ability::Intimidate => "everyone trained in Intimidate".into(),
            Ability::Decipher => {
                "everyone trained in Decipher script (usable with a scroll of a kind they have not \
                 identified in the pack; see [Scrolls](scrolls.md))"
                    .into()
            }
            Ability::Scribe => {
                "everyone who knows a spell that has a scroll, of any class (usable with a blank \
                 scroll in the pack; see [Writing scrolls](scrolls.md#writing-scrolls))"
                    .into()
            }
            Ability::Heal => "everyone trained in Heal (with something to treat)".into(),
            Ability::Profession(skill) => {
                format!("everyone trained in {}", content.skill(skill).name)
            }
            Ability::Forage => {
                "everyone trained in Survival (usable in the wild: the overworld's land and its \
                 local areas)"
                    .into()
            }
            Ability::Vigour => "everyone with the Vigour talent (not while winded)".into(),
            Ability::BloodMagic => "everyone with the Blood magic talent".into(),
            Ability::Fade => format!(
                "{} (not while invisible or its cooldown, Invisibility spent, lasts)",
                table_holders(content, |e| matches!(e, TalentEffect::Stealth(StealthEffect::Fade { .. })))
            ),
            Ability::Resume => {
                "everyone in a shape they took themselves, such as Bear shape (never in one \
                 another forced on them)"
                    .into()
            }
            Ability::ShieldBash => "everyone (usable with a shield in hand)".into(),
            Ability::ThrowVoice => {
                table_holders(content, |e| matches!(e, TalentEffect::Stealth(StealthEffect::ThrowVoice)))
            }
            Ability::Pray => {
                "everyone with a faith whose god answers (the Frogs Beyond never do, the Big Ones \
                 only at an altar); everyone, faith or none, on or beside an altar of an altar \
                 room not yet spent, where it takes a minute"
                    .into()
            }
            Ability::Salvage => {
                "everyone (anywhere, with nothing; see [Salvage](salvage.md))".into()
            }
            Ability::Drink => "everyone beside a healing spring (a drink takes ten seconds)".into(),
            Ability::Gather => {
                "everyone trained in [Herbalism](skills.md#skill-herbalism) beside the [glowing fungus](herbs.md)".into()
            }
            Ability::Heel | Ability::Hold | Ability::SetOn => {
                "everyone with an ally (usable while one is on the level)".into()
            }
            Ability::Give => "everyone who keeps a beast, a companion or a familiar (usable while one is beside them)".into(),
            // Weapon abilities have a table of their own (`weapon_abilities.rs`).
            Ability::Weapon(..) => continue,
        };
        let (asks, takes) = match a.cost() {
            // The breath between actions (Step of the wind).
            Some(_) if matches!(a, Ability::Class(active) if active.takes_no_time()) => {
                (aim(a.aim(content)), "no time".to_string())
            }
            // A long action: its prayer's time, whatever the pace.
            Some(_) if a == Ability::Class(ClassActive::Consecrate) => {
                let book = content.talents();
                let time = (book.id("consecrate").into_iter())
                    .flat_map(|t| book.get(t).effects.iter())
                    .find_map(|e| match e {
                        TalentEffect::Faith(FaithEffect::Consecrate { time, .. }) => {
                            Some(time.clone())
                        }
                        _ => None,
                    })
                    .unwrap_or_default();
                (aim(a.aim(content)), format!("{time} (a prayer)"))
            }
            // Its wicked mirror: the dark rite's time.
            Some(_) if a == Ability::Class(ClassActive::Defile) => {
                let book = content.talents();
                let time = (book.id("defile").into_iter())
                    .flat_map(|t| book.get(t).effects.iter())
                    .find_map(|e| match e {
                        TalentEffect::Faith(FaithEffect::Defile { time, .. }) => Some(time.clone()),
                        _ => None,
                    })
                    .unwrap_or_default();
                (aim(a.aim(content)), format!("{time} (a rite)"))
            }
            // A long action too: the rite's kneeling.
            Some(_) if a == Ability::Class(ClassActive::Sanctuary) => {
                let book = content.talents();
                let time = (book.id("sanctuary").into_iter())
                    .flat_map(|t| book.get(t).effects.iter())
                    .find_map(|e| match e {
                        TalentEffect::Faith(FaithEffect::Sanctuary { time, .. }) => {
                            Some(time.clone())
                        }
                        _ => None,
                    })
                    .unwrap_or_default();
                (aim(a.aim(content)), format!("{time} (a rite)"))
            }
            // A place's: its outcome table's time.
            Some(_) if place_seconds(content, a).is_some() => {
                let seconds = place_seconds(content, a).unwrap_or_default();
                (aim(a.aim(content)), format!("{seconds} seconds"))
            }
            // A long action too: a study's turns of writing, by the spell's difficulty.
            Some(_) if a == Ability::Scribe => {
                let points = (content.study_rules()).map_or(String::new(), |r| {
                    let at = r.turns.points().iter().map(|(d, t)| format!("{t} at {d}"));
                    at.collect::<Vec<_>>().join(", ")
                });
                let turn = at_normal_pace(price(
                    content.action_costs().cost(ActionKind::Scribe),
                    BASE_TURN,
                ));
                let time = format!(
                    "turns by the spell's difficulty ({points}, straight between), each {turn} \
                     (a study's)"
                );
                (aim(a.aim(content)), time)
            }
            // A long action too: the calling's turns.
            Some(_) if a == Ability::Class(ClassActive::CallFamiliar) => {
                let turns = content.familiars().map_or(0, |r| r.call_turns);
                let turn = at_normal_pace(price(
                    content.action_costs().cost(ActionKind::CallFamiliar),
                    BASE_TURN,
                ));
                (
                    aim(a.aim(content)),
                    format!("{turns} turns, each {turn} (a ritual)"),
                )
            }
            // A long action too: the forage's time.
            // Survival's Mark: its own time, by Survival.
            Some(_) if a == Ability::Mark => {
                let time = content.mark().map_or(String::new(), |r| {
                    let fastest = r.cost.last().map_or(0, |c| u32::try_from(c.1).unwrap_or(0));
                    format!(
                        "{} at first, down to {} (the Marking table)",
                        at_normal_pace(price(r.cost_at(r.from), BASE_TURN)),
                        at_normal_pace(price(fastest, BASE_TURN))
                    )
                });
                (aim(a.aim(content)), time)
            }
            Some(_) if a == Ability::Decipher => {
                let minutes = content.decipher().map_or(0, |r| r.seconds / 60);
                (aim(a.aim(content)), format!("{minutes} minutes (a try)"))
            }
            Some(_) if a == Ability::Salvage => {
                let minutes = content.salvage().map_or(0, |r| r.seconds / 60);
                (aim(a.aim(content)), format!("{minutes} minutes (a try)"))
            }
            Some(_) if a == Ability::Forage => {
                let minutes = content.forage().map_or(0, |r| r.seconds / 60);
                (aim(a.aim(content)), format!("{minutes} minutes (a forage)"))
            }
            Some(_) if a == Ability::Gather => {
                let minutes = content.herbs().map_or(0, |r| r.seconds / 60);
                (aim(a.aim(content)), format!("{minutes} minutes (a gather)"))
            }
            Some(kind) => {
                let cost = content.action_costs().cost(kind);
                (aim(a.aim(content)), at_normal_pace(price(cost, BASE_TURN)))
            }
            // An order is a shout, and a fading free as the duergar monsters': no time at all.
            None if a.source() == Source::Ally || a == Ability::Fade => {
                (aim(a.aim(content)), "no time".to_string())
            }
            // A profession's list: each recipe takes its own time.
            None if matches!(a, Ability::Profession(_)) => {
                (aim(a.aim(content)), "the recipe's time".to_string())
            }
            None => ("—", "not usable yet".to_string()),
        };
        let _ = writeln!(
            out,
            "| {} | {} | {who} | {asks} | {} | {takes} | {} |",
            anchored(Term::Ability, a.id(content), &a.name(content)),
            word(source(content, a).name(), "Bare"),
            a.description(content),
            read_more(content, a),
        );
    }
    out
}

/// The section that explains ability `a`, as a link: a skill use's section, a class ability's
/// class (or the page of its own a few have), a spell's row, a birth sign's gift.
fn read_more(content: &Content, a: Ability) -> String {
    let page = |name: &str, target: &str| format!("[{name}]({target})");
    match a {
        Ability::Sign(active) if profane_gift(content, active).is_some() => {
            let id = profane_gift(content, active).map_or("", |g| g.id.as_str());
            page(
                "Profane gifts",
                &format!("profane-gifts.md#talent-{}", id.replace('_', "-")),
            )
        }
        Ability::Sign(active) => content.sign_active(active).map_or_else(
            || page("Horoscope", "horoscope.md#what-a-sign-does"),
            // A birth sign's gift is anchored on the horoscope page (`horoscope.rs`).
            |t| {
                page(
                    "Horoscope",
                    &format!("horoscope.md#talent-{}", t.id.replace('_', "-")),
                )
            },
        ),
        Ability::Song(_) => page("Songs", "#songs"),
        Ability::Class(ClassActive::CallFamiliar) => page("Familiars", "familiars.md"),
        Ability::Class(ClassActive::FieldForge) => page(
            "The makeshift anvil",
            "altars-forges-springs.md#the-makeshift-anvil",
        ),
        Ability::Class(ClassActive::Rig) => page("Rigging traps", "traps.md#rigging-traps"),
        Ability::Class(active) => class_of(content, active),
        Ability::Spell(spell) => content.spell_of(spell).map_or_else(
            || page("Magic", "magic.md"),
            |s| link(Term::Spell, &s.id, "Magic"),
        ),
        Ability::Skill(skill) => link(Term::Skill, &content.skill(skill).id, "Skills"),
        Ability::Disarm => page("Disarming traps", "traps.md#disarming-traps"),
        Ability::Listen => page("Listening at a door", "hearing.md#listening-at-a-door"),
        Ability::PickLock => page("Picking locks", "doors.md#picking-locks"),
        Ability::Steal => page("Stealing", "skill-uses.md#stealing"),
        Ability::Wedge => page("Wedging a door", "doors.md#wedging-a-door"),
        Ability::Tame => page("Taming", "companions.md#taming"),
        Ability::Intimidate => page("Intimidating", "skill-uses.md#intimidating"),
        Ability::Mark => page("Marking a foe", "skill-uses.md#marking-a-foe"),
        Ability::Decipher => page("Making out a scroll", "scrolls.md#making-out-a-scroll"),
        Ability::Scribe => page("Writing scrolls", "scrolls.md#writing-scrolls"),
        Ability::Heal => page("Treating yourself", "skill-uses.md#treating-yourself"),
        // A profession with a page of its own links it.
        Ability::Profession(skill) => match content.skill(skill).id.as_str() {
            "alchemy" => page("Brewing potions", "recipes-alchemy.md"),
            "enchanting" => page("Enchanting", "enchanting.md"),
            "jewelcraft" => page("Gem cutting", "gem-cutting.md"),
            _ => page("Professions", "skill-uses.md#professions"),
        },
        Ability::Forage => page("Foraging", "skill-uses.md#foraging"),
        Ability::Vigour => super::talents::talent_link(content, "vigour", "Talents"),
        Ability::BloodMagic => super::talents::talent_link(content, "blood_magic", "Talents"),
        Ability::Fade => page("Duergar", "races.md#race-duergar"),
        Ability::Resume => page("Bear shape", "polymorph.md#bear-shape"),
        Ability::ShieldBash => link(Term::WeaponSkill, "shield_bash", "Weapon skills"),
        Ability::ThrowVoice => page("Throwing your voice", "hearing.md#throwing-your-voice"),
        Ability::Pray => page("Prayer", "prayer.md"),
        Ability::Salvage => page("Salvage", "salvage.md"),
        Ability::Drink => page(
            "Healing springs",
            "altars-forges-springs.md#healing-springs",
        ),
        Ability::Gather => page("Gathering", "herbs.md#gathering"),
        Ability::Heel | Ability::Hold | Ability::SetOn => page("Orders", "allies.md#orders"),
        Ability::Give => page("The collar", "companions.md#the-collar"),
        Ability::Weapon(..) => page("Weapon skills", "weapon-skills.md#what-a-value-teaches"),
    }
}

/// The class whose table first gives class active `active`, linked to its section on the
/// classes page; for one no table gives, its talent, picked (War cry, #2999).
fn class_of(content: &Content, active: ClassActive) -> String {
    let book = content.talents();
    let gives = |abilities: &[(u8, String)]| {
        abilities.iter().any(|(_, talent)| {
            (book.id(talent))
                .is_some_and(|t| (book.get(t).effects.iter()).any(|e| e.active() == Some(active)))
        })
    };
    if let Some(c) = (content.classes().iter()).find(|c| gives(&c.abilities)) {
        return format!("[{}]({})", c.name, super::character::class_page(&c.id));
    }
    match picked(content, active) {
        Some(def) => super::talents::talent_link(content, &def.id, &def.name),
        None => "[Classes](classes.md#levels)".to_string(),
    }
}

/// How long a place's ability takes: the seconds of the outcome table the place that offers it
/// draws on. `None` for any other ability (Pray's prayer is a cast's time; the forgotten
/// altar's minute is in its row's who-has-it).
fn place_seconds(content: &Content, a: Ability) -> Option<u32> {
    let offer = match a {
        Ability::Drink => Offer::Drink,
        _ => return None,
    };
    (content.room_effects().defs().iter())
        .filter_map(|e| e.offers.as_ref())
        .find(|(o, _)| *o == offer)
        .and_then(|(_, table)| content.outcomes().get(table.as_deref()?))
        .map(|t| t.seconds)
}

/// Who has class active `active`: the classes whose table gives it, from which level, by name
/// ("paladins from level 12"); for one no table gives, who picks its talent and what that
/// needs ("those who pick it (Rage, level 25)").
fn class_holders(content: &Content, active: ClassActive) -> String {
    let who = table_holders(content, |e| e.active() == Some(active));
    match picked(content, active) {
        Some(def) if who.is_empty() => format!(
            "those who pick it ({})",
            super::talents::needs_text(content, def)
        ),
        _ => who,
    }
}

/// The talent that gives class active `active` when it is a pick, not a table's (War cry).
fn picked(content: &Content, active: ClassActive) -> Option<&TalentDef> {
    content.class_active(active).filter(|def| !def.granted)
}

/// The races that grant a talent with an effect `has` says yes to ("every gnome"), then the
/// classes whose table gives one, from which level, by name ("bards from level 16").
fn table_holders(content: &Content, has: impl Fn(&TalentEffect) -> bool) -> String {
    let book = content.talents();
    let races = (content.races().list.iter()).filter(|r| {
        (r.talents.iter())
            .any(|talent| (book.id(talent)).is_some_and(|t| book.get(t).effects.iter().any(&has)))
    });
    let races: Vec<String> = races
        .map(|r| format!("every {}", r.name.to_lowercase()))
        .collect();
    let mut who: Vec<(String, u8)> = (content.classes().iter())
        .filter_map(|c| {
            let (level, _) = c.abilities.iter().find(|(_, talent)| {
                (book.id(talent)).is_some_and(|t| (book.get(t).effects.iter()).any(&has))
            })?;
            Some((c.name.to_lowercase(), *level))
        })
        .collect();
    who.sort();
    let mut parts: Vec<String> = (who.iter())
        .map(|(class, level)| format!("{} from level {level}", plural(class)))
        .collect();
    parts.splice(0..0, races);
    parts.join(", ")
}

/// The profane gift that gives sign active `active` when no birth sign's talent does (Frost
/// breath, Frost-breathed's; #1828).
fn profane_gift(content: &Content, active: SignActive) -> Option<&TalentDef> {
    let def = content.sign_active(active)?;
    let id = content.talents().id(&def.id)?;
    content.profane().gift(id).map(|_| def)
}

/// The menu group `a` is listed under: a sign active only a profane gift gives under Profane, a
/// class active picked as a talent under Talents (as `Ability::source_for` lists them).
fn source(content: &Content, a: Ability) -> Source {
    match a {
        Ability::Sign(active) if profane_gift(content, active).is_some() => Source::Profane,
        Ability::Class(active)
            if a.source() == Source::Class && picked(content, active).is_some() =>
        {
            Source::Talent
        }
        _ => a.source(),
    }
}

/// Who has the birth sign's active `active`: those born under the animals and elements (and on
/// the lucky days) whose gifts name its talent ("those born in the year of the Unicorn").
fn sign_holders(content: &Content, active: SignActive) -> String {
    let Some(h) = content.horoscope() else {
        return String::new();
    };
    let gives = |grants: &[String]| {
        (grants.iter()).any(|id| content.sign_active(active).is_some_and(|t| &t.id == id))
    };
    let mut who: Vec<String> = (h.animals.iter())
        .filter(|p| gives(&p.grants))
        .map(|p| format!("those born in the year of the {}", p.name))
        .collect();
    who.extend(
        (h.elements.iter())
            .filter(|p| gives(&p.grants))
            .map(|p| format!("the {}-born", p.name)),
    );
    who.extend(
        (h.lucky.iter())
            .filter(|l| gives(&l.grants))
            .map(|l| format!("those born on the day of {}", l.title)),
    );
    // A sign's pick (a Stars talent that asks for the sign) is had by those who take it.
    if let Some(def) = content.sign_active(active) {
        let level = match def.needs.level {
            0 => String::new(),
            l => format!(", from level {l}"),
        };
        let animal = (def.needs.animal.as_deref())
            .and_then(|id| h.animals.iter().find(|p| p.id == id))
            .map(|p| format!("those born in the year of the {}", p.name));
        let element = (def.needs.element.as_deref())
            .and_then(|id| h.elements.iter().find(|p| p.id == id))
            .map(|p| format!("the {}-born", p.name));
        who.extend(
            (animal.into_iter().chain(element))
                .map(|born| format!("{born} who pick it (a sign's pick{level})")),
        );
    }
    if who.is_empty() {
        // An active in the rules that no sign hands out: say so, not an empty cell.
        return "nobody: no birth sign gives it".to_string();
    }
    who.join(", ")
}

/// What an ability asks for before it is used, in words.
fn aim(aim: Aim) -> &'static str {
    match aim {
        Aim::Nothing => "nothing",
        Aim::Direction => "a direction",
        Aim::Cell => "a place you see",
        Aim::Corpse => "a corpse you see",
        Aim::Ailment => "what to treat, when there is more than one",
        Aim::Item(_) => "an item you carry",
        Aim::Rig => "a rig, from the list of them with what each takes, then a direction",
        Aim::Spell => "a spell you know, from the list of them with their prices",
        Aim::Recipes => "a recipe, from the profession's list",
    }
}

/// The songs (Music's uses, `data/rules/songs.toml`): by name, the Music each asks for, what it is
/// paid in, whom it is sung over, the status it brings, and the check its hearers make.
pub(super) fn songs(content: &Content) -> String {
    let mut rows: Vec<(String, String)> = Vec::new();
    for (_, def) in content.songs().iter() {
        let least = match def.least {
            0 => "trained".to_string(),
            least => least.to_string(),
        };
        let paid = match def.cost {
            SongCost::Resource(cost) => {
                let r = content.resource(cost.resource);
                format!(
                    "{} {}",
                    cost.amount,
                    link(Term::Resource, &r.id, &r.name.to_lowercase())
                )
            }
            SongCost::Mana(mana) => format!("{mana} [mana](mana.md#spending-it)"),
        };
        let status = content.status(def.status);
        let brings = format!(
            "{} at {}",
            link(Term::Status, &status.id, &status.name.to_lowercase()),
            def.severity
        );
        let (over, against) = match (def.on, def.check) {
            (SongOn::Singer, _) => ("you".to_string(), "—".to_string()),
            (SongOn::Hearers, Some((stat, difficulty))) => (
                "every hostile creature that hears it".to_string(),
                format!(
                    "{} against {difficulty} + Music's",
                    link(Term::Stat, stat.id(), &stat_name(stat))
                ),
            ),
            (SongOn::Hearers, None) => ("its hearers".to_string(), "—".to_string()),
        };
        let row = format!(
            "| {} | {least} | {paid} | {over} | {brings} | {against} |",
            link(Term::Ability, &def.id, &def.name)
        );
        rows.push((def.name.clone(), row));
    }
    if rows.is_empty() {
        return "Nobody sings yet.\n".into();
    }
    rows.sort();
    let mut out = String::from(
        "| Song | Music needed | Paid in | Sung over | Brings (degrees) | Their check |\n\
         |---|---:|---|---|---|---|\n",
    );
    for (_, row) in rows {
        out.push_str(&row);
        out.push('\n');
    }
    out
}

/// The Music values the song tables show.
const MUSIC_VALUES: [u16; 6] = [0, 50, 100, 150, 200, 300];

/// What Music adds to every song (`skills/`'s `song_degrees` and `song_craft`), by value.
pub(super) fn song_music(content: &Content) -> String {
    let Some(music) = content.skills().iter().find(|s| s.id == "music") else {
        return "Nothing makes a song better.\n".into();
    };
    let at = |effect: Effect, value: u16| {
        (music.benefits.iter())
            .find(|b| b.effect == effect)
            .map_or(0, |b| b.at(value))
    };
    let mut out = String::from(
        "| [Music](skills.md#skill-music) | Degrees added to every song | Added to the hearers' \
         difficulty |\n|---:|:---:|:---:|\n",
    );
    for value in MUSIC_VALUES {
        let _ = writeln!(
            out,
            "| {value} | +{} | +{} |",
            at(Effect::SongDegrees, value),
            at(Effect::SongCraft, value)
        );
    }
    out
}

/// The chance a hearer shakes off each song sung over its hearers, by its edge (its modifier of
/// the stat the song checks) and the singer's Music: 2d12 + the edge against the song's
/// difficulty plus Music's craft (`check::ways`, as the surprise table's).
pub(super) fn song_odds(content: &Content) -> String {
    let Some(music) = content.skills().iter().find(|s| s.id == "music") else {
        return String::new();
    };
    let craft = |value: u16| {
        (music.benefits.iter())
            .find(|b| b.effect == Effect::SongCraft)
            .map_or(0, |b| b.at(value))
    };
    let values: Vec<u16> = (MUSIC_VALUES.into_iter())
        .filter(|v| v % 100 == 0)
        .collect();
    let mut songs: Vec<(&str, Stat, i32)> = (content.songs().iter())
        .filter(|(_, s)| s.on == SongOn::Hearers)
        .filter_map(|(_, s)| {
            s.check
                .map(|(stat, difficulty)| (s.name.as_str(), stat, difficulty))
        })
        .collect();
    songs.sort_by_key(|s| s.0);
    let mut out = String::new();
    for (name, stat, difficulty) in songs {
        let _ = write!(
            out,
            "**{name}**, shaken off:\n\n| Their {} edge |",
            stat_name(stat)
        );
        for v in &values {
            let _ = write!(out, " Music {v} ({}) |", difficulty + craft(*v));
        }
        out.push_str("\n|:---:|");
        out.push_str(&":---:|".repeat(values.len()));
        out.push('\n');
        for edge in -2..=8 {
            let sign = if edge < 0 { "\u{2212}" } else { "+" };
            let _ = write!(out, "| {sign}{} |", i32::abs(edge));
            for v in &values {
                let ways = check::ways(edge, difficulty + craft(*v));
                let _ = write!(out, " {} |", percent_of(ways, 144));
            }
            out.push('\n');
        }
        out.push('\n');
    }
    if out.is_empty() {
        out.push_str("No song is sung against anyone yet.\n");
    }
    out
}

/// A class name in the plural: "witch" is "witches", "thief" "thieves", "mystic" "mystics".
fn plural(name: &str) -> String {
    if let Some(stem) = name.strip_suffix("ief") {
        format!("{stem}ieves")
    } else if ["s", "x", "z", "ch", "sh"]
        .iter()
        .any(|e| name.ends_with(e))
    {
        format!("{name}es")
    } else {
        format!("{name}s")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_song_tables_read_the_data() {
        let content = ascmearc_assets::content().expect("content");
        let songs = songs(&content);
        assert!(
            songs.contains("[Inspire](abilities.md#ability-inspire)"),
            "{songs}"
        );
        assert!(songs.contains("| 50 | 6 [mana]"), "{songs}");
        assert!(songs.contains("6 [mana]"), "{songs}");
        let music = song_music(&content);
        assert!(music.contains("| 100 | +2 | +4 |"), "{music}");
        let odds = song_odds(&content);
        assert!(odds.contains("Music 100 (17)"), "{odds}");
        assert!(odds.contains("| +0 | 54.2% | 25% |"), "{odds}");
    }
}
