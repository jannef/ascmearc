//! Background stories (docs/dev/background.md): a chosen character's
//! youth, told in eight chapters of one line each (the last the campaign's own), with what it
//! left them. [`tell`] is pure: given the content, the run seed, and what the conditions may read
//! of the finished character ([`Witness`]), it draws each chapter from its own stream,
//! [`Rng::background`] (`background/<race>,<gender>,<class>/<chapter>`), so no other roll moves:
//!
//! 1. the tier: one draw of `below(1000)` against `[tiers]`;
//! 2. the pool: the chapter's lines of that tier whose `when` holds (against the witness and the
//!    tags earlier lines set) and whose stat points, on the scores earlier lines left, take no
//!    score below what a talent held needs (the creation picks are taken first, #3054), falling to
//!    the tier below, down to common, when none does; if an `only` line of the chapter fits, the
//!    fitting `only` lines alone (common, whatever the tier);
//! 3. the line: one draw by weight;
//! 4. its effects' dice, in order, from the same stream (gold, skills, an item's alternatives and
//!    a magic item's loot draws).
//!
//! Nothing else is counted across chapters, capped, dropped, or drawn again. The ids are saved ([`Told`], `Character::story`); the text is
//! told again from the content ([`retell`]), so an edited sentence reaches a saved character
//! and a line removed from the content is skipped.
//!
//! The epilogue ([`tell_epilogue`], docs/design/first-victory.md §7) is told the same way over
//! the epilogue's chapters as the run ends by an ending, each from [`Rng::epilogue`], to a
//! witness of the character as it ends with the end's [`Deeds`]; the tags the opening story's
//! lines set hold from its start, and its slot words are the opening story's
//! ([`epilogue_lines`]). Its ids are saved on the ending (`Ending::told`).

use crate::alignment::Band;
use crate::character::Character;
use crate::content::{
    Chapter, ChapterWhen, Content, CreatureId, DeedsWhen, EndingOutcome, Keep, Marks, SET_SLOTS,
    StoryEffect, StoryLine, WeaponSkillId,
};
use crate::lang::{Arg, Msg, Phrase};
use crate::magic::loot::{self, Finder, Origin, Spec};
use crate::object::Stack;
use crate::rng::Rng;
use crate::skills::SkillId;
use crate::skills::Skills;
use crate::stats::{Stat, Stats};
use crate::talent::{self, Candidate, Talents};

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// One chapter's line of a story, by ids (what a save keeps).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Told {
    pub chapter: String,
    pub line: String,
}

impl Told {
    /// `chapter/line`, as dumps name it.
    pub fn id(&self) -> String {
        format!("{}/{}", self.chapter, self.line)
    }
}

/// What a story's conditions may read of the character, all settled before it is told.
#[derive(Clone, Copy, Debug)]
pub struct Witness<'a> {
    /// The spec (race, gender, class), the sign, and the birth date.
    pub character: &'a Character,
    /// The lineage, by race id: the race, or the lineage whose template the character holds (a
    /// half-elf's `half_elf`, docs/design/polymorph.md §3). What `when.race` asks.
    pub lineage: &'a str,
    /// The age at the start of the run.
    pub age: u32,
    /// Born on a lucky day.
    pub lucky: bool,
    /// The starting band, before the story's own nudges (`None` without alignment).
    pub band: Option<Band>,
    /// Trained skills (the optional class and race skills included).
    pub skills: &'a Skills,
    /// Talents held: the creation picks (Random ones too), the sign's gifts, the class's level 1
    /// grants.
    pub talents: &'a Talents,
    /// Weapon skills and styles with a rank: what an item line's `prefer_trained` prefers.
    pub trained: &'a [WeaponSkillId],
    /// What the held talents' prerequisites read, the scores as the story begins: a line never
    /// takes a score below what one of them needs ([`breaks_a_talent`]).
    pub candidate: Candidate<'a>,
    /// The run's campaign (`""` outside every campaign).
    pub campaign: &'a str,
    /// The type of the companion at their side as the run begins, if any (made before the story is
    /// told).
    pub companion: Option<CreatureId>,
    /// A kept beast at their side as the run begins, a companion: what the companion chapter's
    /// `when` reads.
    pub kept: bool,
    /// What the end of the run did, for the epilogue; `None` while the opening story is told.
    pub deeds: Option<Deeds<'a>>,
}

/// What the end of the run did, as the epilogue's `when` reads it (design §7.2).
#[derive(Clone, Copy, Debug)]
pub struct Deeds<'a> {
    /// The ending row taken.
    pub ending: &'a str,
    /// The row's outcome.
    pub outcome: EndingOutcome,
    /// The unique creature types slain, at any hand (`Quests::slain`).
    pub slain: &'a BTreeSet<String>,
    /// The faith the character follows as the run ends, by id.
    pub faith: Option<&'a str>,
}

impl Witness<'_> {
    /// Whether a chapter whose `when` is `when` is told to this witness at all.
    pub fn fits_chapter(&self, when: &ChapterWhen) -> bool {
        when.companion.is_none_or(|c| c == self.kept) && self.did(&when.deeds)
    }

    /// Whether the end did what `when` asks: always for one that asks nothing, never while the
    /// opening story is told.
    fn did(&self, when: &DeedsWhen) -> bool {
        if when.is_empty() {
            return true;
        }
        let Some(d) = self.deeds else {
            return false;
        };
        (when.ending.is_empty() || when.ending.iter().any(|e| e == d.ending))
            && when.outcome.is_none_or(|o| o == d.outcome)
            && when.slain.iter().all(|c| d.slain.contains(c))
            && (when.faith.is_empty() || d.faith.is_some_and(|f| when.faith.iter().any(|w| w == f)))
    }

    /// Whether `line`'s `when` holds for this character with `tags` set so far.
    pub fn fits(&self, line: &StoryLine, tags: &BTreeSet<String>) -> bool {
        let w = &line.when;
        let any = |ids: &[String], id: &str| ids.is_empty() || ids.iter().any(|i| i == id);
        let spec = &self.character.spec;
        let sign = self.character.sign.as_ref();
        any(&w.race, self.lineage)
            && any(&w.class, &spec.class)
            && (w.gender.is_empty() || w.gender.contains(&spec.gender))
            && (w.animal.is_empty() || sign.is_some_and(|s| w.animal.contains(&s.animal)))
            && (w.element.is_empty() || sign.is_some_and(|s| w.element.contains(&s.element)))
            && w.lucky.is_none_or(|l| l == self.lucky)
            && w.band
                .is_none_or(|r| self.band.is_some_and(|b| r.allows(b)))
            && w.talents.iter().all(|t| self.talents.has(t))
            && !w.not_talents.iter().any(|t| self.talents.has(t))
            && w.skills.iter().all(|&s| self.skills.value(s).is_some())
            && w.tags.iter().all(|t| tags.contains(t))
            && !w.not_tags.iter().any(|t| tags.contains(t))
            && w.age.is_none_or(|a| a.holds(self.age))
            && any(&w.campaign, self.campaign)
            && (w.companion.is_empty() || self.companion.is_some_and(|c| w.companion.contains(&c)))
            && self.did(&w.deeds)
    }
}

/// An effect with its dice rolled, to apply to the character (`World::tell_background`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Rolled {
    /// The score and its potential by this much.
    Stat(Stat, i32),
    /// Gold coins given (taken when negative; never below none).
    Gold(i32),
    /// An item, kept so; a magic one identified.
    Item(Stack, Keep),
    /// A skill started or raised by this much.
    Skill(SkillId, i32),
    /// Marks toward the next rank.
    WeaponMarks(Marks, u32),
    /// The starting alignment score moved.
    Alignment(i32),
    /// A talent (by id, with its choice), kept among the boons.
    Talent(String, Option<String>),
    /// A birth sign's flaw (by id), kept among the boons.
    Flaw(String),
}

/// A story told: the lines (saved), and their effects rolled (applied once, never saved).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Story {
    pub told: Vec<Told>,
    pub effects: Vec<Rolled>,
}

/// The story of the character `witness` describes in a run with `seed` (see the module docs).
/// Empty for content without background stories.
pub fn tell(content: &Content, seed: u64, witness: &Witness) -> Story {
    let Some(background) = content.background() else {
        return Story::default();
    };
    let chapters = background.chapters_for(witness.campaign);
    let stream = |chapter: &str| Rng::background(seed, &witness.character.spec, chapter);
    draw(content, chapters, stream, witness, BTreeSet::new())
}

/// The epilogue of the character `witness` describes (its `deeds` the end's) in a run with
/// `seed`, whose opening story was `opening`: the epilogue's chapters drawn as [`tell`] draws, each
/// from [`Rng::epilogue`], with the tags the opening story's lines set holding from the start.
/// Its lines give nothing (the loader refuses effects), so only the ids come back. Empty for
/// content without background stories or epilogue chapters.
pub fn tell_epilogue(
    content: &Content,
    seed: u64,
    witness: &Witness,
    opening: &[Told],
) -> Vec<Told> {
    let Some(background) = content.background() else {
        return Vec::new();
    };
    let tags = told_tags(content, witness.campaign, opening)
        .map(str::to_string)
        .collect();
    let chapters = background.epilogue_for(witness.campaign);
    let stream = |chapter: &str| Rng::epilogue(seed, &witness.character.spec, chapter);
    draw(content, chapters, stream, witness, tags).told
}

/// The tags the lines of `told`, a story told in `campaign`, set, in the story's order.
pub fn told_tags<'c>(
    content: &'c Content,
    campaign: &'c str,
    told: &'c [Told],
) -> impl Iterator<Item = &'c str> {
    let background = content.background();
    (told.iter())
        .filter_map(move |t| background?.chapter(campaign, &t.chapter)?.line(&t.line))
        .flat_map(|l| l.tags.iter().map(String::as_str))
}

/// Draws a line from each of `chapters` that fits the witness (see the module docs), each
/// chapter from its own `stream`, with `tags` set before the first.
fn draw<'c>(
    content: &Content,
    chapters: impl Iterator<Item = &'c Chapter>,
    stream: impl Fn(&str) -> Rng,
    witness: &Witness,
    mut tags: BTreeSet<String>,
) -> Story {
    let mut story = Story::default();
    let Some(background) = content.background() else {
        return story;
    };
    // The talents and flaws earlier lines gave: a line never gives one again.
    let mut given: Vec<(String, Option<String>)> = Vec::new();
    // The scores as the lines told so far left them.
    let mut scores = *witness.candidate.stats;
    for chapter in chapters {
        // A chapter that is not this witness's is skipped before its stream is drawn: its own
        // stream, so no other chapter moves (the companion's chapter, `docs/dev/companion.md`).
        if !witness.fits_chapter(&chapter.when) {
            continue;
        }
        let mut rng = stream(&chapter.id);
        let mut tier = Some(background.tiers.of(rng.below(1000)));
        let fits = |l: &&StoryLine| {
            witness.fits(l, &tags)
                && !gifts_of(l).any(|(id, choice)| {
                    witness.talents.holds(id, choice)
                        || given.iter().any(|(i, c)| i == id && c.as_deref() == choice)
                })
                && !breaks_a_talent(content, witness, &scores, l)
        };
        let mut pool: Vec<&StoryLine> = (chapter.lines.iter())
            .filter(|l| l.only)
            .filter(fits)
            .collect();
        while pool.is_empty() {
            let Some(t) = tier else {
                break;
            };
            pool = (chapter.lines.iter())
                .filter(|l| l.tier == t)
                .filter(fits)
                .collect();
            tier = t.below();
        }
        let Some(&line) = rng.weighted(&pool, |l| l.weight) else {
            continue;
        };
        for effect in &line.effects {
            story
                .effects
                .extend(roll(content, &mut rng, effect, witness));
        }
        scores = scored(scores, line);
        tags.extend(line.tags.iter().cloned());
        given.extend(gifts_of(line).map(|(id, c)| (id.to_string(), c.map(str::to_string))));
        story.told.push(Told {
            chapter: chapter.id.clone(),
            line: line.id.clone(),
        });
    }
    story
}

/// `scores` with `line`'s stat points given.
fn scored(mut scores: Stats, line: &StoryLine) -> Stats {
    for effect in &line.effects {
        if let StoryEffect::Stat(stat, by) = effect {
            scores.gift(*stat, *by);
        }
    }
    scores
}

/// Whether `line`'s stat points, given on `scores` (the story's so far), would leave a talent the
/// witness holds short of a score it needed as the story began (#3054): the creation picks are
/// taken before the story, which never breaks one.
fn breaks_a_talent(content: &Content, witness: &Witness, scores: &Stats, line: &StoryLine) -> bool {
    let after = scored(*scores, line);
    if after == *scores {
        return false;
    }
    let before = witness.candidate;
    let now = Candidate {
        stats: &after,
        ..before
    };
    let book = content.talents();
    (witness.talents.iter()).any(|t| {
        let Some(id) = book.id(&t.id) else {
            return false;
        };
        let (def, choice) = (book.get(id), t.choice.as_deref());
        let short = talent::unmet(content, &before, def, choice);
        (talent::unmet(content, &now, def, choice).iter()).any(|n| !short.contains(n))
    })
}

/// One effect with its dice rolled from `rng`.
fn roll(content: &Content, rng: &mut Rng, effect: &StoryEffect, witness: &Witness) -> Vec<Rolled> {
    match effect {
        StoryEffect::Stat(stat, by) => vec![Rolled::Stat(*stat, *by)],
        StoryEffect::Gold(dice) => vec![Rolled::Gold(dice.roll(rng))],
        StoryEffect::Skill(id, dice) => vec![Rolled::Skill(*id, dice.roll(rng))],
        StoryEffect::WeaponMarks(to, count) => vec![Rolled::WeaponMarks(*to, *count)],
        StoryEffect::Alignment(by) => vec![Rolled::Alignment(*by)],
        StoryEffect::Talent(id, choice) => vec![Rolled::Talent(id.clone(), choice.clone())],
        StoryEffect::Flaw(id) => vec![Rolled::Flaw(id.clone())],
        StoryEffect::Item(item) => {
            let picked = item.pick(content, rng, witness.trained);
            (item.one_of[picked].iter())
                .map(|stack| {
                    let stack = match item.magic {
                        Some(grade) => {
                            let (object, count) = (stack.object, stack.count);
                            let level = crate::kit::ITEM_LEVEL;
                            let spec = Spec::new(Origin::Kit, level).grade(grade);
                            let mut made =
                                loot::make(content, &spec, object, count, &Finder::NONE, rng);
                            made.identify();
                            made
                        }
                        None => stack.clone(),
                    };
                    Rolled::Item(stack, item.keep)
                })
                .collect()
        }
    }
}

/// The paragraphs of `character`'s story in a run of `campaign`, told again from the content
/// with the slots filled: empty without a story. A line the content no longer has is skipped
/// (its `set` with it), and the paragraph closes up. Each paragraph is its lines said as one
/// (`world.lines`), each a line of data in the language shown (#2062). The line of a chapter
/// marked `sky` is followed by the sky on the birth day (#3381,
/// [`crate::light::almanac::at_birth`]).
pub fn retold(content: &Content, campaign: &str, character: &Character) -> Vec<Msg> {
    let mut lines = lines(content, campaign, character);
    let sky_chapter = (content.background())
        .and_then(|b| b.chapters_for(campaign).find(|c| c.sky))
        .map(|c| c.id.as_str());
    let at = sky_chapter.and_then(|id| lines.iter().position(|(t, _, _)| t.chapter == id));
    if let (Some(at), Some(sky)) = (
        at,
        crate::light::almanac::at_birth(content, &character.born),
    ) {
        let (told, paragraph, _) = lines[at];
        lines.insert(at + 1, (told, paragraph, sky));
    }
    paragraphs(lines)
}

/// [`retold`] in English: the dumps' and the tests'.
pub fn retell(content: &Content, campaign: &str, character: &Character) -> Vec<String> {
    english(content, &retold(content, campaign, character))
}

/// The paragraphs of `character`'s epilogue, the lines `told` (`Ending::told`), as [`retold`]
/// tells the story: empty without one.
pub fn retold_epilogue(
    content: &Content,
    campaign: &str,
    character: &Character,
    told: &[Told],
) -> Vec<Msg> {
    paragraphs(epilogue_lines(content, campaign, character, told))
}

/// [`retold_epilogue`] in English: the dumps' and the tests'.
pub fn retell_epilogue(
    content: &Content,
    campaign: &str,
    character: &Character,
    told: &[Told],
) -> Vec<String> {
    english(
        content,
        &retold_epilogue(content, campaign, character, told),
    )
}

fn english(content: &Content, paragraphs: &[Msg]) -> Vec<String> {
    (paragraphs.iter())
        .map(|p| crate::messages::english_msg(content, p))
        .collect()
}

/// Lines by paragraph, each paragraph its lines said as one (`world.lines`).
fn paragraphs(lines: Vec<(&Told, u8, Msg)>) -> Vec<Msg> {
    let mut paragraphs: BTreeMap<u8, Vec<Arg>> = BTreeMap::new();
    for (_, paragraph, line) in lines {
        paragraphs.entry(paragraph).or_default().push(line.into());
    }
    (paragraphs.into_values())
        .map(|lines| Msg::new(crate::msg::world::LINES).role("lines", Arg::List(lines)))
        .collect()
}

/// Each line of `character`'s story the content (in a run of `campaign`) has, in order: its ids,
/// its paragraph, and the line, said by its key (`story:<scope>.<line>`) with the character
/// (`who`) and the slot words (`story_word:` lexicon ids: the chapters' defaults and what earlier
/// lines set; a slot nothing filled is empty).
pub fn lines<'c>(
    content: &Content,
    campaign: &str,
    character: &'c Character,
) -> Vec<(&'c Told, u8, Msg)> {
    let Some(background) = content.background() else {
        return Vec::new();
    };
    let mut words = Words::default();
    let chapters = background.chapters_for(campaign);
    words.say(chapters, &character.story, character)
}

/// Each line of `character`'s epilogue `told` the content has, as [`lines`] gives the story's:
/// the slot words are those the opening story left (its chapters' defaults and what its lines
/// set; the epilogue's own set none).
pub fn epilogue_lines<'t>(
    content: &Content,
    campaign: &str,
    character: &Character,
    told: &'t [Told],
) -> Vec<(&'t Told, u8, Msg)> {
    let Some(background) = content.background() else {
        return Vec::new();
    };
    let mut words = Words::default();
    words.say(
        background.chapters_for(campaign),
        &character.story,
        character,
    );
    words.say(background.epilogue_for(campaign), told, character)
}

/// The slot words so far, each by its lexicon id: the latest chapter's default, unless a line set
/// it.
#[derive(Default)]
struct Words {
    defaults: BTreeMap<String, String>,
    set: BTreeMap<String, String>,
}

impl Words {
    /// The lines `told` of `chapters` said in order, the words kept up as they go.
    fn say<'c, 't>(
        &mut self,
        chapters: impl Iterator<Item = &'c Chapter>,
        told: &'t [Told],
        character: &Character,
    ) -> Vec<(&'t Told, u8, Msg)> {
        let who = Phrase::literal(&character.name).gender(character.spec.gender.spoken());
        let mut out = Vec::new();
        for chapter in chapters {
            for slot in chapter.defaults.keys() {
                (self.defaults).insert(slot.clone(), chapter.word_id(None, slot));
            }
            let Some(told) = told.iter().find(|t| t.chapter == chapter.id) else {
                continue;
            };
            let Some(line) = chapter.line(&told.line) else {
                continue;
            };
            let mut said = Arg::said(chapter.line_key(&line.id)).with("who", who.clone());
            for slot in SET_SLOTS {
                said = said.with(
                    slot,
                    match self.set.get(slot).or(self.defaults.get(slot)) {
                        Some(id) => Phrase::id(id).into(),
                        None => Arg::empty(),
                    },
                );
            }
            out.push((told, chapter.paragraph, crate::lang::data_line(said)));
            for slot in line.set.keys() {
                (self.set).insert(slot.clone(), chapter.word_id(Some(&line.id), slot));
            }
        }
        out
    }
}

/// The talents and flaws `line` gives, by id and choice.
fn gifts_of(line: &StoryLine) -> impl Iterator<Item = (&str, Option<&str>)> {
    line.effects.iter().filter_map(|e| match e {
        StoryEffect::Talent(id, choice) => Some((id.as_str(), choice.as_deref())),
        StoryEffect::Flaw(id) => Some((id.as_str(), None)),
        _ => None,
    })
}

/// Whether `character`'s story (in a run of `campaign`) gave talent `id` for `choice`: the
/// Talents page's "(story)".
pub fn gave(
    content: &Content,
    campaign: &str,
    character: &Character,
    id: &str,
    choice: Option<&str>,
) -> bool {
    let Some(background) = content.background() else {
        return false;
    };
    (character.story.iter())
        .filter_map(|t| background.chapter(campaign, &t.chapter)?.line(&t.line))
        .any(|line| gifts_of(line).any(|(i, c)| i == id && c == choice))
}

/// The first line of `character`'s story the content (in a run of `campaign`) does not have, by
/// its id, if any: a saved state is refused for it (saves are pinned to the version that wrote
/// them).
pub fn unknown_line(content: &Content, campaign: &str, character: &Character) -> Option<String> {
    let known = |t: &Told| {
        (content.background())
            .and_then(|b| b.chapter(campaign, &t.chapter))
            .is_some_and(|c| c.line(&t.line).is_some())
    };
    (character.story.iter()).find(|t| !known(t)).map(Told::id)
}

/// The first line of an epilogue `told` (in a run of `campaign`) the content does not have, by
/// its id, if any: as [`unknown_line`].
pub fn unknown_epilogue_line(content: &Content, campaign: &str, told: &[Told]) -> Option<String> {
    let known = |t: &Told| {
        (content.background())
            .and_then(|b| b.epilogue_chapter(campaign, &t.chapter))
            .is_some_and(|c| c.line(&t.line).is_some())
    };
    told.iter().find(|t| !known(t)).map(Told::id)
}

/// The built-in content without background stories (tests of what a story would add to: the
/// kits, the heirlooms, the attacks of a kitted run).
#[cfg(test)]
pub(crate) fn storyless() -> Content {
    let mut files = crate::content::ContentFiles::builtin();
    files.remove("data/background.toml");
    Content::load(&files).expect("built-in content without stories")
}

#[cfg(test)]
#[path = "background_tests.rs"]
mod tests;
