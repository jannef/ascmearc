//! Hearing: how loud each noise is where it is made, how far it carries, what muffles it, and
//! the hearing check (`[heard]` of `data/surprise.toml`) with its chances, from the rules'
//! constants and the content.

use super::util::{article, capital, percent_of, signed};
use ascmearc_core::check::ways;
use ascmearc_core::content::Content;
use ascmearc_core::noise::{
    self, DIAGONAL_LOSS, DIG_NOISE, KICK_NOISE, MAX_REACH, MELEE_NOISE, ROAR_NOISE, SHOT_NOISE,
    SONG_NOISE, SPELL_NOISE, STEP_LOSS, SoundKind, THROW_NOISE, VOICE_NOISE,
};
use ascmearc_core::skills::Effect;
use ascmearc_core::stats::{self, Stat};
use std::fmt::Write as _;

/// This topic's generated files: name and table (`super::generate`).
pub(super) const TABLES: &[(&str, super::Table)] = &[
    ("noises.md", noises),
    ("sound-travel.md", sound_travel),
    ("muffling.md", muffling),
    ("hearing-check.md", hearing_check),
    ("hearing-chances.md", hearing_chances),
];

/// What a sound of `kind` is heard as, in English: "footsteps", "a door open".
pub(super) fn heard_as(content: &Content, kind: SoundKind) -> String {
    ascmearc_core::messages::english_msg(content, &kind.heard_as().into())
}

/// How far a noise of `loudness` carries in open space, to the last cell it arrives at with
/// some loudness left: `5 cells (4 diagonally)`; `-` if it reaches no neighbour.
fn reach(loudness: u16) -> String {
    let Some(over) = loudness.checked_sub(1) else {
        return "-".into();
    };
    let straight = (over / STEP_LOSS).min(MAX_REACH as u16);
    let diagonal = (over / DIAGONAL_LOSS).min(MAX_REACH as u16);
    let cells = |n: u16| {
        if n == 1 {
            "1 cell".into()
        } else {
            format!("{n} cells")
        }
    };
    format!("{} ({} diagonally)", cells(straight), diagonal)
}

/// Every noise and how loud it is where it is made ([`noise::noise`]'s constants, the doors'
/// `toggle_noise`, the traps' noise), what the player hears it as, and how far it carries in
/// open space.
pub(super) fn noises(content: &Content) -> String {
    let player = content.creature_id("player").map(|p| content.creature(p));
    let mut rows: Vec<(String, SoundKind, u16)> = Vec::new();
    if let Some(p) = player.filter(|p| p.footsteps > 0) {
        rows.push((
            "Your step onto normal ground".into(),
            SoundKind::Footsteps,
            p.footsteps,
        ));
    }
    for t in content.terrain_defs().iter().filter(|t| t.toggle_noise > 0) {
        let (verb, kind) = if t.is_closed_door() {
            ("Opening", SoundKind::DoorOpened)
        } else {
            ("Closing", SoundKind::DoorClosed)
        };
        let name = t.name.to_lowercase();
        rows.push((
            format!("{verb} {} {name}", article(&name)),
            kind,
            t.toggle_noise,
        ));
    }
    rows.extend([
        ("Kicking a door".to_string(), SoundKind::Banging, KICK_NOISE),
        ("A blow up close".into(), SoundKind::Fighting, MELEE_NOISE),
        ("A shot".into(), SoundKind::Bowstring, SHOT_NOISE),
        ("A throw".into(), SoundKind::Fighting, THROW_NOISE),
        ("A spell".into(), SoundKind::Chanting, SPELL_NOISE),
        ("A dragon's breath".into(), SoundKind::Roar, ROAR_NOISE),
        ("A turn of digging".into(), SoundKind::Digging, DIG_NOISE),
        ("Muttering".into(), SoundKind::Voice, VOICE_NOISE),
        (
            "A song (a bard's inspire)".into(),
            SoundKind::Voice,
            SONG_NOISE,
        ),
    ]);
    for t in content.trap_defs() {
        if let Some(n) = t.noise {
            let name = t.name.to_lowercase();
            rows.push((
                capital(&format!("{} {name} going off", article(&name))),
                n.sound,
                n.loudness,
            ));
        }
    }
    let mut out = String::from(
        "| Noise | Heard as | Loudness where it is made | It carries up to |\n|---|---|:---:|---|\n",
    );
    for (what, kind, loudness) in rows {
        let _ = writeln!(
            out,
            "| {what} | {} | {loudness} | {} |",
            heard_as(content, kind),
            reach(loudness)
        );
    }
    out
}

/// How sound travels and how it is placed, from the rules' constants ([`noise::propagate`],
/// [`noise::RECALL_TURNS`]).
pub(super) fn sound_travel(_content: &Content) -> String {
    format!(
        "- A sound loses {STEP_LOSS} loudness for every cell it travels straight and \
         {DIAGONAL_LOSS} for every diagonal one, more where something muffles it (below), and \
         nothing carries farther than {MAX_REACH} cells.\n\
         - It arrives wherever some loudness is left. Everyone it arrives at who is not deaf and \
         does not see who made it makes a hearing check (below).\n\
         - A sound is no news, and gets no message, if you heard the same kind of sound near the \
         same place within the last {recall} turns.\n",
        recall = noise::RECALL_TURNS,
    )
}

/// The terrain sound passes through but loses loudness entering (`muffle`): doors.
pub(super) fn muffling(content: &Content) -> String {
    let mut out = String::from("| Terrain | Muffles by | As much as |\n|---|:---:|---|\n");
    for t in content.terrain_defs() {
        if let Some(m) = t.muffle.filter(|&m| m > 0) {
            let _ = writeln!(
                out,
                "| {} | {m} | {} more cells |",
                capital(&t.name),
                m / STEP_LOSS
            );
        }
    }
    out
}

/// The hearing check's terms and stages (`[notice]` and `[heard]`, `world/turn/hearing.rs`).
pub(super) fn hearing_check(content: &Content) -> String {
    let surprise = content.surprise();
    let (Some(n), Some(h)) = (
        surprise.and_then(|s| s.notice),
        surprise.and_then(|s| s.heard),
    ) else {
        return "Whoever a sound arrives at hears it, loud, where it was made.\n".into();
    };
    let loudness: Vec<String> = [15, 30, 60, 80, 120, 150, 300]
        .map(|l| format!("{l}: {}", signed(h.loudness(l))))
        .to_vec();
    format!(
        "The listener rolls 2d12 + its Willpower modifier + its Listen, and hears the sound on \
         {} + the sound's passive or more. The passive is the sum of these:\n\n\
         | Term | What it adds |\n|---|---|\n\
         | Dexterity | the modifier of whoever made it (none for a trap) |\n\
         | Quiet | what their Stealth gives, on steps and doors only |\n\
         | Distance | the cells the sound travelled (loudness lost ÷ {STEP_LOSS}): {} a cell beyond \
         {} cells, {} a cell nearer; from {} to {} |\n\
         | Loudness | ({} − its loudness where it is made) ÷ {}, rounded down: {} |\n\
         | A busy listener | {} if it saw another foe it noticed within {} turns |\n\n\
         How much the roll beats the number needed is the **stage**:\n\n\
         | Made by | Stage | Placed on |\n|---|---|---|\n\
         | 0 to {} | faint | its cell or one of the 8 around it |\n\
         | {} to {} | clear | its cell or one of the 4 beside it |\n\
         | {} or more | loud | its cell |\n",
        n.base,
        signed(n.per_cell),
        n.neutral,
        signed(-n.per_cell),
        signed(n.least),
        signed(n.most),
        h.reference,
        h.per_loudness,
        loudness.join(", "),
        signed(n.busy),
        n.busy_turns,
        h.clear - 1,
        h.clear,
        h.loud - 1,
        h.loud,
    )
}

/// The chance a step is heard, and heard loud, by a goblin, a kobold, and a skeleton, straight
/// across open floor (the design's §5.2), from the dice exactly (`check::ways`).
pub(super) fn hearing_chances(content: &Content) -> String {
    let surprise = content.surprise();
    let (Some(n), Some(h)) = (
        surprise.and_then(|s| s.notice),
        surprise.and_then(|s| s.heard),
    ) else {
        return String::new();
    };
    let quiet = |value: u16| -> i32 {
        (content.skills().iter())
            .flat_map(|s| s.benefits.iter())
            .filter(|b| b.effect == Effect::Quiet)
            .map(|b| b.at(value))
            .sum()
    };
    let step = content
        .creature_id("player")
        .map_or(60, |p| content.creature(p).footsteps);
    // Each mover: its name, its step's loudness, its Dexterity modifier, and its Quiet.
    let movers: [(String, u16, i32, i32); 6] = [
        (format!("Untrained ({step})"), step, 0, 0),
        (format!("Burdened ({})", step * 5 / 4), step * 5 / 4, 0, 0),
        (format!("Strained ({})", step * 3 / 2), step * 3 / 2, 0, 0),
        ("Dexterity +1, Stealth 17".into(), step, 1, quiet(17)),
        ("Dexterity +1, Stealth 100".into(), step, 1, quiet(100)),
        ("Dexterity +1, Stealth 200".into(), step, 1, quiet(200)),
    ];
    let mut out = String::new();
    for id in ["goblin", "kobold", "skeleton"] {
        let Some(c) = content.creature_id(id).map(|c| content.creature(c)) else {
            continue;
        };
        let will = stats::modifier(i32::from(c.stats.score(Stat::Willpower)));
        let listen = c.ears.unwrap_or(0) + c.skills.effect(content, Effect::Listen);
        let modifier = will + listen;
        let _ = write!(
            out,
            "\nA {} (Willpower and Listen {}): heard, and in brackets heard loud.\n\n\
             | Your step | 1 cell | 3 cells | 5 cells |\n|---|:---:|:---:|:---:|\n",
            c.name,
            signed(modifier)
        );
        for (name, loudness, dexterity, quiet) in &movers {
            let cells: Vec<String> = [1u16, 3, 5]
                .map(|d| {
                    if loudness.saturating_sub(d * STEP_LOSS) == 0 {
                        return "out of reach".to_string();
                    }
                    let needed = n.base
                        + dexterity
                        + quiet
                        + n.distance(i32::from(d), false)
                        + h.loudness(i32::from(*loudness));
                    let heard = ways(modifier, needed);
                    let loud = ways(modifier, needed + h.loud);
                    format!("{} ({})", percent_of(heard, 144), percent_of(loud, 144))
                })
                .to_vec();
            let _ = writeln!(out, "| {name} | {} |", cells.join(" | "));
        }
    }
    out
}
