//! The `story` layer: the player's background story, a paragraph a line, and the epilogue
//! once the run has ended by an ending.

use super::*;

/// The player's background story, a line an entry: `{chapter, line, text}`, the text with its
/// slots filled; empty without a story.
pub(super) fn story_json(world: &World) -> Vec<Value> {
    let view = world.perception();
    let Some(c) = view.character() else {
        return Vec::new();
    };
    told_json(
        world,
        crate::background::lines(world.content(), world.campaign(), c),
    )
}

/// The epilogue told as the run ended by an ending, as [`story_json`]: empty before one.
pub(super) fn epilogue_json(world: &World) -> Vec<Value> {
    let view = world.perception();
    let (Some(c), Some(e)) = (view.character(), view.ending()) else {
        return Vec::new();
    };
    let lines = crate::background::epilogue_lines(world.content(), world.campaign(), c, &e.told);
    told_json(world, lines)
}

fn told_json(
    world: &World,
    lines: Vec<(&crate::background::Told, u8, crate::lang::Msg)>,
) -> Vec<Value> {
    (lines.into_iter())
        .map(|(t, _, line)| {
            let text = crate::messages::english_msg(world.content(), &line);
            json!({ "chapter": t.chapter, "line": t.line, "text": text })
        })
        .collect()
}

/// The player's background story, a paragraph a line with a blank line between, as the story
/// screen tells it: `no story` without one ([`crate::perception::PerceptionView::story`]). Once
/// the run has ended by an ending with an epilogue, a blank line, `epilogue`, and its paragraphs
/// likewise ([`crate::perception::PerceptionView::epilogue`]).
pub(super) fn story_rows(world: &World) -> Vec<String> {
    let view = world.perception();
    let mut rows = paragraph_rows(world, view.story());
    if rows.is_empty() {
        rows.push("no story".into());
    }
    let epilogue = paragraph_rows(world, view.epilogue());
    if !epilogue.is_empty() {
        rows.extend([String::new(), "epilogue".into(), String::new()]);
        rows.extend(epilogue);
    }
    rows
}

/// Paragraphs in English, a blank line between.
fn paragraph_rows(world: &World, paragraphs: Vec<crate::lang::Msg>) -> Vec<String> {
    let mut rows = Vec::new();
    for (i, p) in paragraphs.into_iter().enumerate() {
        if i > 0 {
            rows.push(String::new());
        }
        rows.push(crate::messages::english_msg(world.content(), &p));
    }
    rows
}
