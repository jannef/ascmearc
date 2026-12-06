//! Healing, status effects, and diseases.

use super::order;
use super::util::{Term, anchored, capital, link, percent_of, signed, stat_link, yes};
use super::util::{stat_name, time_words, word};
use ascmearc_core::check;
use ascmearc_core::content::{
    Affliction, Content, DiseaseDef, DiseaseId, PrayerUse, SmiteRiderKind, StatusDef, StatusId,
    TalentEffect,
};
use ascmearc_core::dice::Dice;
use ascmearc_core::hunger::Hunger;
use ascmearc_core::stats;
use ascmearc_core::status::MAGICAL_HEALING;
use ascmearc_core::talent::{FaithEffect, MartialEffect, SignEffect};
use ascmearc_core::time::Duration;
use std::fmt::Write as _;

/// This topic's generated files: name and table (`super::generate`).
pub(super) const TABLES: &[(&str, super::Table)] = &[
    ("healing.md", healing),
    ("status-effects.md", status_effects),
    ("status-causes.md", status_causes),
    ("rider-checks.md", rider_checks),
    ("diseases.md", diseases),
    ("disease-checks.md", disease_checks),
];

/// A pace of healing in percent of normal, in words: `twice as fast`, `half as fast`, `not at
/// all`.
pub(super) fn pace(percent: u32) -> String {
    match percent {
        0 => "not at all".into(),
        100 => "as usual".into(),
        200 => "twice as fast".into(),
        300 => "three times as fast".into(),
        50 => "half as fast".into(),
        25 => "a quarter as fast".into(),
        p if p % 100 == 0 => format!("{} times as fast", p / 100),
        p => format!("at {p}% of the usual pace"),
    }
}

/// How fast hit points come back: resting, each status that changes it,
/// and each disease that slows it more than Diseased does.
pub(super) fn healing(content: &Content) -> String {
    let mut out = String::from("| While | Hit points come back |\n|---|---|\n");
    let resting = u32::from(content.healing().resting);
    let _ = writeln!(out, "| Resting (`R`) | {} |", pace(resting));
    for def in content.status_defs().iter().filter(|s| s.regen != 100) {
        let _ = writeln!(out, "| {} | {} |", def.name, pace(u32::from(def.regen)));
    }
    for (_, def) in content.disease_ids() {
        if def.regen.is_some_and(|r| r < diseased_regen(content)) {
            let _ = writeln!(
                out,
                "| Diseased with {} | {} |",
                def.name,
                pace(u32::from(disease_regen(content, def)))
            );
        }
    }
    if content.hunger().is_some() {
        let _ = writeln!(
            out,
            "| {} | {} |",
            word(Hunger::Starving.name(), "Bare"),
            pace(0)
        );
    }
    out
}

/// How fast hit points come back while Diseased (its status's `regen`), in percent.
fn diseased_regen(content: &Content) -> u16 {
    content
        .disease_status()
        .map_or(100, |s| content.status(s).regen)
}

/// How fast hit points come back while disease `def` shows: the slower of Diseased's pace and
/// its own.
fn disease_regen(content: &Content, def: &DiseaseDef) -> u16 {
    def.regen
        .map_or(diseased_regen(content), |r| r.min(diseased_regen(content)))
}

/// How often, in words: `a minute`, `every 40 seconds`, `every 2 minutes`.
fn every(seconds: u32) -> String {
    match seconds {
        60 => "a minute".into(),
        s => format!("every {}", exactly(s)),
    }
}

/// A time in words, to the second: `40 seconds`, `2 minutes`, `2 minutes and 30 seconds`.
fn exactly(seconds: u32) -> String {
    let d = Duration::seconds(u64::from(seconds));
    match (seconds / 60, seconds % 60) {
        (0, _) | (_, 0) => time_words(d),
        (m, s) if m < 60 => format!(
            "{} and {}",
            time_words(Duration::minutes(u64::from(m))),
            time_words(Duration::seconds(u64::from(s)))
        ),
        _ => time_words(d),
    }
}

/// A creature's attack (or gaze) a hit with which may cause something: the creature, the
/// attack's name, the chance a hit has, and what the matcher added after the chance.
struct Causing<'a> {
    creature: &'a ascmearc_core::content::CreatureDef,
    attack: String,
    chance: u8,
    detail: String,
}

/// The creatures' natural attacks, throws, and gazes a hit with which may cause `what` (an
/// `on_hit` entry it matches; `what` returns what to add after the chance), by creature name.
fn causing<'a>(
    content: &'a Content,
    what: impl Fn(&Affliction) -> Option<String>,
) -> Vec<Causing<'a>> {
    let mut found = Vec::new();
    for (_, c) in order::creatures(content) {
        let thrown = c.throw.as_ref().map(|t| &t.attack);
        for attack in c.attack.iter().chain(thrown) {
            for o in &attack.on_hit {
                if let Some(detail) = what(&o.what) {
                    found.push(Causing {
                        creature: c,
                        attack: attack.name.clone(),
                        chance: o.chance,
                        detail,
                    });
                }
            }
        }
        // A gaze's riders, at sight.
        for o in c.gaze.iter().flat_map(|g| &g.riders) {
            if let Some(detail) = what(&o.what) {
                found.push(Causing {
                    creature: c,
                    attack: "gaze".into(),
                    chance: o.chance,
                    detail,
                });
            }
        }
    }
    found
}

/// [`causing`] in words: "the giant rat's bite (10%, 2 degrees)", "the drow crossbowman's
/// poisoned bolt (20%, 1 degree)".
fn attacks_causing(content: &Content, what: impl Fn(&Affliction) -> Option<String>) -> Vec<String> {
    (causing(content, what).iter())
        .map(|c| {
            format!(
                "the {}'s {} ({}%{})",
                c.creature.name, c.attack, c.chance, c.detail
            )
        })
        .collect()
}

/// What a creature's hit adds to status `status` after the chance: its degrees and the check
/// that wards it off, or a hold's grip.
fn status_detail(def: &StatusDef, status: usize, what: &Affliction) -> Option<String> {
    match *what {
        Affliction::Status {
            status: s,
            severity,
            check,
        } if usize::from(s.0) == status => {
            let degrees = if severity == 1 { "degree" } else { "degrees" };
            let resisted = match check {
                Some((stat, d)) => {
                    format!(", unless a {} check against {d} is made", stat_name(stat))
                }
                None => String::new(),
            };
            Some(format!(", {severity} {degrees}{resisted}"))
        }
        Affliction::Hold {
            status: s,
            difficulty,
            check,
            ..
        } if usize::from(s.0) == status => {
            let grip = difficulty.or(def.hold.map(|h| h.difficulty)).unwrap_or(0);
            let slipped = match check {
                Some((stat, d)) => {
                    format!(", unless a {} check against {d} is made", stat_name(stat))
                }
                None => String::new(),
            };
            Some(format!(", grip {grip}{slipped}"))
        }
        _ => None,
    }
}

/// What causes a status, in words: wounds, diseases, the creatures' attacks whose `on_hit` names
/// it (with the chance a hit has and the degrees it gives), and rotten corpses when it is the
/// sickness of food.
fn causes(content: &Content, status: usize, def: &StatusDef) -> String {
    // The creatures are only counted here: the Who causes it table names them (#1558).
    let creatures = causing(content, |what| status_detail(def, status, what)).len();
    let attacks = match creatures {
        0 => None,
        1 => Some("[a creature's attack](status-list.md#who-causes-it)".to_string()),
        n => Some(format!(
            "[the attacks of {n} creatures](status-list.md#who-causes-it)"
        )),
    };
    let mut causes = Vec::new();
    if content
        .disease_status()
        .is_some_and(|s| usize::from(s.0) == status)
    {
        causes.push("any disease, once it shows");
    }
    if let Some(w) = &def.wound {
        match (w.big_hit > 0, w.critical > 0) {
            (true, true) => causes.push("big hits and confirmed criticals"),
            (true, false) => causes.push("big hits"),
            (false, _) => causes.push("confirmed criticals"),
        }
    }
    let mut causes: Vec<String> = causes.into_iter().map(String::from).collect();
    causes.extend(attacks);
    let brought = brought_by(content, status).map(|r| format!("holding {r}"));
    let sickness = (content.hunger()).and_then(|h| content.status_id(h.sickness.as_deref()?));
    if sickness.is_some_and(|s| usize::from(s.0) == status) {
        causes.push("eating rotten food".into());
    }
    causes.extend(brought);
    // The special rooms that give it to everyone inside (the Special rooms page).
    causes.extend(
        (content.room_effects().defs().iter())
            .filter(|e| e.status.is_some_and(|s| usize::from(s.0) == status))
            .map(|e| format!("standing in {}", e.with_article())),
    );
    // The weapon abilities that leave it (the Weapon skills and Fighting styles pages).
    causes.extend(
        (content.weapon_abilities().iter())
            .filter(|a| {
                matches!(a.effect, ascmearc_core::content::WeaponDoes::Status { status: s, .. }
                    if usize::from(s.0) == status)
            })
            .map(|a| format!("{} (a weapon ability)", a.name)),
    );
    // The potions that lend it (the Potions page).
    causes.extend(
        (content.object_defs().iter())
            .filter(|o| {
                (o.drink.as_ref().and_then(|d| d.does.lends()))
                    .is_some_and(|(s, _)| usize::from(s.0) == status)
            })
            .map(|o| format!("drinking a {}", o.name)),
    );
    // The class abilities whose bare-handed blow leaves it (Stunning strike, Quivering palm).
    causes.extend(
        (content.talents().iter())
            .map(|(_, t)| t)
            .filter(|t| {
                t.effects.iter().any(|e| match e {
                    ascmearc_core::content::TalentEffect::Martial(
                        MartialEffect::StunningStrike { status: s, .. },
                    )
                    | ascmearc_core::content::TalentEffect::Martial(
                        MartialEffect::QuiveringPalm { status: s, .. },
                    ) => content
                        .status_id(s)
                        .is_some_and(|s| usize::from(s.0) == status),
                    _ => false,
                })
            })
            .map(|t| format!("a wounding hit of {} (a class ability)", t.name)),
    );
    // The modes of smiting (the paladin's): a wounding smite, with a check failed for fear.
    for (_, t) in content.talents().iter() {
        for e in &t.effects {
            if let ascmearc_core::content::TalentEffect::Faith(FaithEffect::SmiteMode {
                status: s,
                mode,
                ..
            }) = e
                && content
                    .status_id(s)
                    .is_some_and(|s| usize::from(s.0) == status)
            {
                causes.push(match mode {
                    SmiteRiderKind::Fear => format!(
                        "a wounding hit of {} (a class ability) and failing the check: 2d12 + \
                         the Willpower modifier against its difficulty plus the smiter's aim",
                        t.name
                    ),
                    _ => format!("a wounding hit of {} (a class ability)", t.name),
                });
            }
        }
    }
    // The songs sung over their hearers (the Lullaby): a check failed.
    for (_, song) in content.songs().iter() {
        if let (ascmearc_core::content::SongOn::Hearers, Some((stat, difficulty))) =
            (song.on, song.check)
            && usize::from(song.status.0) == status
        {
            causes.push(format!(
                "hearing {} (a song, Music's use) and failing the check: 2d12 + the {} \
                 modifier against {difficulty} plus the singer's Music",
                song.name,
                stat_name(stat)
            ));
        }
    }
    // Survival's Mark, and a bow that marks (the Using your skills page).
    if content
        .mark()
        .is_some_and(|r| usize::from(r.status.0) == status)
    {
        causes.push(
            "[Mark](skill-uses.md#marking-a-foe) (Survival's use), or Fēolaga's arrow".into(),
        );
    }
    let ending = (content.status_defs().iter())
        .filter(|s| s.follows.is_some_and(|f| usize::from(f.0) == status))
        .map(|s| format!("the end of {}", s.name));
    causes.extend(ending);
    if causes.is_empty() {
        "—".into()
    } else {
        let causes = causes.join("; ");
        // The creatures' link first: its text starts with the capital.
        match causes.strip_prefix('[') {
            Some(rest) => format!("[{}", capital(rest)),
            None => capital(&causes),
        }
    }
}

/// The resource that brings status `status` while it is held (Rage brings Raging), by name.
fn brought_by(content: &Content, status: usize) -> Option<String> {
    (content.resources().iter())
        .find(|r| r.status.is_some_and(|s| usize::from(s.0) == status))
        .map(|r| r.name.clone())
}

/// What else a status does while it lasts and as it ends, in words: its fighting bonuses (as a
/// stance's), how much slower it makes every action, what it keeps you from doing, and what
/// follows it: a phrase each, not capitalised, to join.
fn also(content: &Content, def: &StatusDef) -> Vec<String> {
    let mut parts = Vec::new();
    let c = def.combat;
    let fighting: Vec<String> = [
        ("to hit", c.to_hit),
        ("damage", c.damage),
        ("Dodge", c.dodge),
        ("Parry", c.parry),
        ("Shield (on top of a held shield's)", c.shield),
    ]
    .into_iter()
    .filter(|&(_, n)| n != 0)
    .map(|(what, n)| format!("{what} {}", signed(n)))
    .collect();
    if !fighting.is_empty() {
        parts.push(fighting.join(", "));
    }
    if def.flat_footed {
        parts.push(
            "flat-footed: Dexterity and Dodge count nothing toward your Defence; no free blow \
             out of your turn (riposte, opportunist, gatekeeper, a point-blank shot); every \
             attack on you is a sneak attack"
                .to_string(),
        );
    }
    if def.auto_critical {
        parts.push(
            "every hit is a critical with no confirmation roll, and each hit spends a degree"
                .to_string(),
        );
    }
    if def.cost != 100 {
        parts.push(format!("every action takes {}% of the time", def.cost));
    }
    if def.attack_cost != 100 {
        parts.push(format!(
            "every attack takes {}% of the time",
            def.attack_cost
        ));
    }
    if !def.blocks.is_empty() {
        let doing: Vec<String> = (def.blocks.iter())
            .map(|k| word(k.doing(), "bare"))
            .collect();
        let list = match doing.as_slice() {
            [init @ .., one, last] if !init.is_empty() => {
                format!("{}, {one}, or {last}", init.join(", "))
            }
            _ => doing.join(" or "),
        };
        parts.push(format!("you cannot {list}"));
    }
    if !def.denies.is_empty() {
        let needs = super::spells::needs(&def.denies, "or");
        parts.push(format!(
            "you cannot cast a [spell](spellcasting.md#components) that needs {needs}"
        ));
    }
    if def.flees {
        parts.push(
            "a creature suffering it runs from whoever gave it while a step takes it farther \
             away, and fights only when cornered"
                .to_string(),
        );
    }
    if def.sleeps {
        parts.push(
            "a creature suffering it sleeps: it takes no turn, and a loud enough noise, a blow, \
             or a cry wakes it"
                .to_string(),
        );
    }
    if let Some(next) = def.follows {
        parts.push(format!("{} follows it", content.status(next).name));
    }
    if let Some(hold) = def.hold {
        parts.push(format!(
            "a step is a struggle to break free: a {} check against the holder's grip ({} \
             unless its attack says otherwise); made, you step, failed, the turn is lost",
            stat_name(hold.check),
            hold.difficulty
        ));
    }
    let rider = |r: ascmearc_core::damage::Rider| {
        format!("{} {}", r.dice, content.damage_type(r.kind).name)
    };
    if let Some(r) = def.blows {
        parts.push(format!(
            "your melee blows do {} besides, in either hand (no spell type's rule)",
            rider(r)
        ));
    }
    if let Some(r) = def.retaliates {
        parts.push(format!(
            "a melee blow that lands on you does {} to the striker, as a spell of that type, its \
             rule and all",
            rider(r)
        ));
    }
    if def.wades_free {
        parts.push("wading costs no more than a step on dry land".to_string());
    }
    if def.ice_holds {
        parts.push(
            "ice never gives way under you, however thin, nor melts or shatters under you in a \
             burst"
                .to_string(),
        );
    }
    if let Some(light) = def.light {
        let preset = content.light(light);
        let reach = match preset.radius {
            1 => "on your cell and the cells beside you".to_string(),
            r => format!("{r} cells around you"),
        };
        parts.push(format!("you shed light {reach}"));
    }
    if let Some(senses) = def.senses {
        parts.push(format!(
            "every living creature within {} cells you do not see (not the undead, animated \
             things, or constructs) is heard as {} at a rough place, up to 2 cells off, each turn",
            senses.reach,
            super::hearing::heard_as(content, senses.kind)
        ));
    }
    if let Some(vision) = def.vision {
        let eyes = &content.vision_profiles()[vision];
        parts.push(format!(
            "you see with {} eyes where they are better than yours",
            eyes.name
        ));
    }
    if def.kills_at_max {
        let remains = if def.statue {
            ", and a creature it kills leaves no corpse but a statue holding what it carried"
        } else {
            ""
        };
        parts.push(format!(
            "at its {}th degree its bearer dies of it{remains}",
            def.max
        ));
    }
    if def.stages.len() > 1 {
        let lines: Vec<String> = (def.stages.iter().enumerate())
            .map(|(i, line)| format!("{}: \"{line}\"", i + 1))
            .collect();
        parts.push(format!("you are told each degree ({})", lines.join(", ")));
    }
    if !def.resist.is_empty() {
        let kinds: Vec<String> = (def.resist.iter())
            .map(|&(kind, r)| format!("{r}% {}", content.damage_type(kind).name))
            .collect();
        parts.push(format!("you resist {}, as armour does", kinds.join(", ")));
    }
    parts
}

/// The four groups the status effects page shows its tables in (#1558), each between mdBook
/// anchors of its id.
#[derive(Clone, Copy, PartialEq, Eq)]
enum StatusGroup {
    /// It costs hit points or mana as time passes, or kills.
    Harmful,
    /// It only hinders: weaker, slower, held, kept from doing something.
    Hindering,
    /// It helps whoever has it in some way (and may cost something too, as a rage does).
    Helpful,
    /// It does nothing but wait to wear off.
    Cooldown,
}

impl StatusGroup {
    const ALL: [StatusGroup; 4] = [
        StatusGroup::Harmful,
        StatusGroup::Hindering,
        StatusGroup::Helpful,
        StatusGroup::Cooldown,
    ];

    fn id(self) -> &'static str {
        match self {
            StatusGroup::Harmful => "harmful",
            StatusGroup::Hindering => "hindering",
            StatusGroup::Helpful => "helpful",
            StatusGroup::Cooldown => "cooldowns",
        }
    }

    /// The group a status falls in, from what it does.
    fn of(content: &Content, status: usize, def: &StatusDef) -> StatusGroup {
        let diseased = (content.disease_status()).is_some_and(|s| usize::from(s.0) == status);
        let costs = def.tick.is_some() && (def.damage > 0 || def.mana_damage > 0);
        if costs || def.kills_at_max || diseased {
            return StatusGroup::Harmful;
        }
        let c = def.combat;
        let bonuses = [c.to_hit, c.damage, c.dodge, c.parry, c.shield];
        let stats: Vec<i8> = (def.penalty.iter())
            .flat_map(|p| p.by.iter().map(|(_, by)| by))
            .collect();
        let helps = bonuses.iter().any(|&n| n > 0)
            || stats.iter().any(|&n| n > 0)
            || def.cost < 100
            || def.regen > 100
            || def.blows.is_some()
            || def.retaliates.is_some()
            || def.wades_free
            || def.ice_holds
            || def.vision.is_some()
            || def.senses.is_some()
            || def.sees_unseen
            || def.unseen
            || def.hides
            || def.auto_critical
            || !def.resist.is_empty();
        let hinders = bonuses.iter().any(|&n| n < 0)
            || stats.iter().any(|&n| n < 0)
            || def.cost > 100
            || def.attack_cost > 100
            || def.regen < 100
            || def.mana_regen < 100
            || !def.blocks.is_empty()
            || !def.denies.is_empty()
            || def.flat_footed
            || def.hold.is_some()
            || def.sleeps
            || def.flees;
        match (helps, hinders) {
            (true, _) => StatusGroup::Helpful,
            (false, true) => StatusGroup::Hindering,
            (false, false) => StatusGroup::Cooldown,
        }
    }
}

/// The status effects in four tables by what they do (#1558), each
/// between mdBook anchors of its group: what each does (what it costs, its stats, healing, the
/// rest, and how it shows on others), what causes it (the creatures only counted:
/// [`status_causes`] names them), and how it ends.
pub(super) fn status_effects(content: &Content) -> String {
    let mut out = String::new();
    for group in StatusGroup::ALL {
        let _ = writeln!(out, "<!-- ANCHOR: {} -->\n", group.id());
        out.push_str("| Status | What it does | Caused by | How it ends |\n|---|---|---|---|\n");
        for (i, def) in content.status_defs().iter().enumerate() {
            if StatusGroup::of(content, i, def) != group {
                continue;
            }
            let _ = writeln!(
                out,
                "| {} | {} | {} | {} |",
                anchored(Term::Status, &def.id, &def.name),
                status_does(content, def),
                causes(content, i, def),
                status_ends(content, i, def),
            );
        }
        let _ = writeln!(out, "\n<!-- ANCHOR_END: {} -->\n", group.id());
    }
    out
}

/// What a status does while it lasts, in words: what it costs, its stats, how fast hit points
/// come back, the rest ([`also`]), and how others show it.
fn status_does(content: &Content, def: &StatusDef) -> String {
    let mut parts = Vec::new();
    match def.tick {
        Some(tick) if def.damage > 0 => {
            let hp = if def.damage == 1 {
                "a hit point".to_string()
            } else {
                format!("{} hit points", def.damage)
            };
            let faster = if def.max > 1 {
                ", faster the worse it is"
            } else {
                ""
            };
            parts.push(format!("costs {hp} {}{faster}", every(tick)));
        }
        Some(tick) if def.mana_damage > 0 => {
            let none = if def.mana_regen == 0 {
                ", and none comes back"
            } else {
                ""
            };
            parts.push(format!(
                "costs {} mana {}{none}",
                def.mana_damage,
                every(tick)
            ));
        }
        _ => {}
    }
    if let Some(p) = &def.penalty {
        let changed: Vec<String> = (p.by.iter())
            .filter(|(_, by)| *by != 0)
            .map(|(stat, by)| format!("{} {}", stat_link(stat), signed(i32::from(by))))
            .collect();
        let when = if p.from > 1 { " when strong" } else { "" };
        let per = if p.per_degree { " a degree" } else { "" };
        parts.push(format!("{}{per}{when}", changed.join(", ")));
    }
    match def.regen {
        100 => {}
        0 => parts.push("hit points do not come back".into()),
        r => parts.push(format!("hit points come back {}", pace(u32::from(r)))),
    }
    parts.extend(also(content, def));
    if let Some(seen) = &def.seen {
        parts.push(format!("shows on others as \"{seen}\""));
    }
    if parts.is_empty() {
        "—".into()
    } else {
        capital(&parts.join("; "))
    }
}

/// How a status ends, in words: how it wears off, the bonds an Escape artist slips, and what
/// cures it at once.
fn status_ends(content: &Content, status: usize, def: &StatusDef) -> String {
    let diseased = (content.disease_status()).is_some_and(|s| usize::from(s.0) == status);
    let eases = match def.eases {
        Some(e) if def.hold.is_some() => {
            let turns = def.hold.map(|h| h.turns.to_string()).unwrap_or_default();
            format!(
                "after {turns} turns ({} each) at most; at once when the holder dies, leaves \
                 your side, or is held or slowed",
                exactly(e)
            )
        }
        Some(e) if def.max == 1 => format!("after {}", exactly(e)),
        Some(e) => format!("a degree {}", every(e)),
        None if def.per_action && def.max == 1 => {
            "after your next action (one given during an action outlasts it)".to_string()
        }
        None if def.per_action => {
            "a degree with each action you take (one given during an action outlasts it)"
                .to_string()
        }
        None if diseased => "when the diseases are gone".to_string(),
        None if brought_by(content, status).is_some() => {
            let r = brought_by(content, status).unwrap_or_default();
            format!("when {} ends (the Resources page)", r.to_lowercase())
        }
        None if content
            .mark()
            .is_some_and(|r| usize::from(r.status.0) == status) =>
        {
            "when the creature dies, a newer mark replaces it, or its marker leaves the level"
                .to_string()
        }
        None => "only when cured".to_string(),
    };
    let mut parts = vec![eases];
    // Bonds a trained Escape artist may slip; a hold's grip is on the creature's attack.
    if let Some(d) = def.escape {
        parts.push(format!("a trained Escape artist may slip it, against {d}"));
    }
    let cures = status_cures(content, status, def);
    if !cures.is_empty() {
        parts.push(format!("ended at once by {}", cures.join(", ")));
    }
    capital(&parts.join("; "))
}

/// Every way to end status `status` sooner than it wears off (#1563), from the data: what you
/// drink or eat that names one of its `cured_by` means, any magical healing, the scroll of restoration and a
/// temple's cure by theirs, the spells that cleanse it, a prayer, the Heal skill's
/// treatment, the talents' actives that end it, and an altar's answers.
fn status_cures(content: &Content, status: usize, def: &StatusDef) -> Vec<String> {
    let id = StatusId(status as u16);
    let named = |cures: &[String]| cures.iter().any(|c| def.cured_by.contains(c));
    let mut out = Vec::new();
    // Every heal by magic (a healing potion's among them, so those are not named again).
    if def.cured_by.iter().any(|c| c == MAGICAL_HEALING) {
        out.push("any [magical healing](healing.md#magical-healing)".into());
    }
    for object in content.object_defs() {
        if (object.drink.as_ref()).is_some_and(|d| named(d.does.cures())) {
            out.push(link(Term::Potion, &object.id, &object.name));
        } else if named(&object.cures) {
            out.push(format!("eating {}", object.name));
        }
    }
    // The means `world/magic/restore.rs` and `world/people/service.rs` cure by (private there).
    if def.cured_by.iter().any(|c| c == "restoration") {
        out.push("the [scroll of restoration](scrolls.md#the-scroll-of-restoration)".into());
    }
    if def.cured_by.iter().any(|c| c == "prayer") {
        out.push("a temple's [cure](npcs.md#services)".into());
    }
    for spell in content.spells() {
        if spell.effect.cures.contains(&id) {
            let spell = link(Term::Spell, &spell.id, &spell.name);
            out.push(format!("the {spell} spell"));
        }
    }
    if let Some(rules) = content.prayer() {
        let ids = content.ids();
        for u in &rules.uses {
            let anchor = match u.id {
                PrayerUse::Poison if ids.poisoned == Some(id) => "poison",
                PrayerUse::Wounds if ids.bleeding == Some(id) => "wounds",
                PrayerUse::Release if rules.release.contains(&id) => "release",
                _ => continue,
            };
            out.push(format!("a [prayer](prayer.md#prayer-{anchor})"));
        }
    }
    if let Some(treat) = &def.treat {
        let does = if treat.stops { "binds it" } else { "eases it" };
        out.push(format!(
            "the [Heal](skill-uses.md#treating-yourself) skill ({does})"
        ));
    }
    for (_, talent) in content.talents().iter() {
        for effect in &talent.effects {
            match effect {
                TalentEffect::Martial(MartialEffect::Stillness { name, statuses })
                    if statuses.contains(&def.id) =>
                {
                    out.push(link(Term::Ability, name, name));
                }
                TalentEffect::Sign(SignEffect::HornsGrace { cures, .. })
                    if cures.contains(&def.id) =>
                {
                    out.push(link(Term::Ability, &talent.id, &talent.name));
                }
                _ => {}
            }
        }
    }
    let altar = (content.outcomes().iter())
        .flat_map(|t| t.outcomes.iter())
        .any(|o| {
            o.effect.cure.contains(&id)
                || (o.effect.cure_by.as_ref()).is_some_and(|c| def.cured_by.contains(c))
        });
    if altar {
        out.push("now and then an [altar](altars-forges-springs.md#praying-at-an-altar)".into());
    }
    out
}

/// Who causes each status with an attack (#1558): every creature whose attack, throw, or gaze
/// may cause it, with the chance a hit has and the degrees it gives (or a hold's grip), the
/// status named on its first row.
pub(super) fn status_causes(content: &Content) -> String {
    let mut out = String::from(
        "| Status | Creature | Attack | Chance a hit has | Gives |\n|---|---|---|---:|---|\n",
    );
    for (i, def) in content.status_defs().iter().enumerate() {
        let rows = causing(content, |what| status_detail(def, i, what));
        for (n, c) in rows.iter().enumerate() {
            let status = if n == 0 {
                link(Term::Status, &def.id, &def.name)
            } else {
                String::new()
            };
            let _ = writeln!(
                out,
                "| {status} | {} | {} | {}% | {} |",
                link(Term::Creature, &c.creature.id, &capital(&c.creature.name)),
                c.attack,
                c.chance,
                c.detail.trim_start_matches(", "),
            );
        }
    }
    out
}

/// The creature levels [`rider_checks`] gives the difficulty at.
const RIDER_LEVELS: [u8; 3] = [10, 30, 60];

/// How a creature's attack that carries a status is resisted (#2581): each status's
/// `rider_check`, its stat, how many creature levels raise its difficulty by a point, and the
/// difficulty at a few creature levels. A creature whose rider
/// names its own check is in the Who causes it table.
pub(super) fn rider_checks(content: &Content) -> String {
    let levels: String = RIDER_LEVELS
        .iter()
        .map(|l| format!(" Level {l} |"))
        .collect();
    let mut out = format!(
        "| Status | Resisted by |{levels}\n|---|---|{}\n",
        ":---:|".repeat(RIDER_LEVELS.len())
    );
    for def in content.status_defs() {
        let Some(r) = def.rider_check else {
            continue;
        };
        let at: String = (RIDER_LEVELS.iter())
            .map(|&l| format!(" {} |", r.at(l).1))
            .collect();
        let _ = writeln!(
            out,
            "| {} | {} (+1 every {} levels) |{at}",
            link(Term::Status, &def.id, &def.name),
            stat_link(r.check),
            r.levels.max(1),
        );
    }
    out
}

/// The scores [`disease_checks`] gives the odds for.
const CHECK_SCORES: [u8; 8] = [4, 6, 8, 10, 12, 14, 16, 18];

/// Each disease's check (2d12 plus the stat's modifier against the
/// difficulty, [`check::ways`]): the stat, the difficulty, and how often it is won by score.
pub(super) fn disease_checks(content: &Content) -> String {
    let scores: String = CHECK_SCORES.iter().map(|s| format!(" {s} |")).collect();
    let mut out = format!(
        "| Disease | Stat | Difficulty |{scores}\n|---|---|:---:|{}\n",
        ":---:|".repeat(CHECK_SCORES.len())
    );
    for (_, def) in content.disease_ids() {
        let odds: String = (CHECK_SCORES.iter())
            .map(|&s| {
                let modifier = stats::modifier(i32::from(s));
                format!(
                    " {} |",
                    percent_of(check::ways(modifier, def.difficulty), 144)
                )
            })
            .collect();
        let _ = writeln!(
            out,
            "| {} | {} | {} |{odds}",
            capital(&def.name),
            stat_name(def.check),
            def.difficulty
        );
    }
    out
}

/// Days, as dice or a number: `1d3 days`, `1 day`.
fn days(dice: Dice) -> String {
    if dice.is_fixed() && dice.min() == 1 {
        "1 day".into()
    } else {
        format!("{dice} days")
    }
}

/// How a disease is caught, in words: the creatures' attacks that may pass it on (with the chance
/// a hit has), the terrain that does (with the chance an hour), and the other sources.
fn caught_by(content: &Content, disease: DiseaseId, def: &DiseaseDef) -> String {
    let mut ways: Vec<String> = attacks_causing(content, |what| {
        matches!(*what, Affliction::Disease(d) if d == disease).then(String::new)
    });
    if let Some(wading) = &def.wading {
        let lands: Vec<String> = (wading.terrain.iter())
            .map(|&t| content.terrain(t).name.clone())
            .collect();
        ways.push(format!(
            "crossing {} ({}% an hour)",
            lands.join(" or "),
            wading.per_hour
        ));
    }
    for source in &def.caught {
        ways.push(match source.as_str() {
            "rotten_food" => "eating rotten food".into(),
            other => other.replace('_', " "),
        });
    }
    if ways.is_empty() {
        "—".into()
    } else {
        capital(&ways.join("; "))
    }
}

/// The diseases: how they are caught and resisted (the stat, and how often
/// an average one makes the check), how long they incubate, how often they progress, what a
/// failed check does, how they are shaken off, whether they kill, and healing meanwhile.
pub(super) fn diseases(content: &Content) -> String {
    let mut out = String::from(
        "| Disease | Caught by | Resisted with (an average score) | Incubation | Progresses | \
         A failed check costs | Shaken off | Can kill | Healing |\n|---|---|---|---|---|---|---|:---:|---|\n",
    );
    for (disease, def) in content.disease_ids() {
        let resisted = format!(
            "{}, {}",
            stat_link(def.check),
            percent_of(check::ways(0, def.difficulty), 144)
        );
        let progresses = match def.interval {
            1 => "Every day".to_string(),
            n => format!("Every {n} days"),
        };
        let mut costs: Vec<String> = (def.damage.iter())
            .filter(|(_, d)| !d.is_zero())
            .map(|(stat, d)| format!("{d} {}", stat_link(stat)))
            .collect();
        if let Some(hp) = def.hp {
            costs.push(format!("{hp} hit points"));
        }
        let shaken = match def.recovery {
            0 => "Never by itself".to_string(),
            1 => "A check won".to_string(),
            2 => "Two checks won in a row".to_string(),
            n => format!("{n} checks won in a row"),
        };
        let _ = writeln!(
            out,
            "| {} | {} | {resisted} | {} | {progresses} | {} | {shaken} | {} | {} |",
            anchored(Term::Disease, &def.id, &capital(&def.name)),
            caught_by(content, disease, def),
            capital(&days(def.incubation)),
            costs.join(", "),
            yes(def.kills),
            capital(&pace(u32::from(disease_regen(content, def)))),
        );
    }
    out
}
