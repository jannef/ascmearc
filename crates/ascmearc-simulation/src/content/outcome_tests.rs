//! Outcome tables as data (`data/outcomes/`): what parses, and what is refused.

use super::*;
use crate::content::table::tests::read_table;
use crate::test_support::refused_by;

fn parse(text: &str) -> Result<OutcomeTables, ContentError> {
    read_table(text, |files, content| OutcomeTables::parse(files, content))
}

const HEAD: &str = "seconds = 60\nkinds = { boon = 35, nothing = 30, bane = 35 }\n\
                    spent = \"spent_altar\"\n";

const ONE_EACH: &str = "[[outcome]]\nkind = \"boon\"\ntier = \"minor\"\nid = \"a\"\nweight = 1\n\
                        message = \"A.\"\n\
                        [[outcome]]\nkind = \"nothing\"\ntier = \"minor\"\nid = \"b\"\nweight = 1\n\
                        message = \"B.\"\n\
                        [[outcome]]\nkind = \"bane\"\ntier = \"minor\"\nid = \"c\"\nweight = 1\n\
                        message = \"C.\"\n";

#[test]
fn a_small_table_parses_and_its_fields_default() {
    let tables = parse(&format!("{HEAD}{ONE_EACH}")).expect("valid");
    let table = tables.get("test").expect("named by its file");
    assert_eq!(table.exhaust, 50, "the owner's default");
    assert_eq!(table.outcomes.len(), 3);
    assert_eq!(table.outcomes[0].effect, OutcomeEffect::default());
}

#[test]
fn bad_tables_are_refused() {
    refused_by(
        parse,
        &[
            ("seconds = 60\nkinds = { }\nexhaust = 0\n", "not all 0"),
            ("seconds = 60\nkinds = { boon = 1 }\n", "needs `spent`"),
            (
                "seconds = 60\nkinds = { boon = 1 }\nexhaust = 0\n",
                "no outcome",
            ),
            // A draw sums the weights in a `u32`.
            (
                "seconds = 60\nkinds = { boon = 4294967295, bane = 1 }\nexhaust = 0\n",
                "add up to more",
            ),
        ],
    );
}

#[test]
fn bad_outcomes_are_refused() {
    let outcome = |extra: &str| {
        format!(
            "seconds = 60\nkinds = {{ boon = 1 }}\nexhaust = 0\n[[outcome]]\nkind = \"boon\"\n\
             tier = \"minor\"\nid = \"x\"\nweight = 1\n{extra}"
        )
    };
    refused_by(
        |extra| parse(&outcome(extra)),
        &[
            ("", "needs a `message`"),
            (
                "message = \"A.\"\neffect = { status = { id = \"nonesuch\" } }\n",
                "unknown status",
            ),
            (
                "message = \"A.\"\neffect = { status = { id = \"inspired\", degrees = 0 } }\n",
                "`degrees` is at least 1",
            ),
            (
                "message = \"A.\"\neffect = { heal = \"1d2-2\" }\n",
                "below 0",
            ),
            (
                "message = \"A.\"\neffect = { lose_coins = 120 }\n",
                "percents",
            ),
            (
                "message = \"A.\"\neffect = { becomes = \"nonesuch\" }\n",
                "unknown terrain",
            ),
            (
                "message = \"A.\"\neffect = { objects = [{ object = \"nonesuch\", count = \"1\" }] }\n",
                "unknown object",
            ),
            (
                "message = \"A.\"\neffect = { objects = [{ object = \"dagger\", count = \"1\", \
             weight = 0 }] }\n",
                "not all 0",
            ),
            (
                "message = \"A.\"\neffect = { objects = [{ object = \"dagger\", count = \"1\", \
             weight = 4294967295 }, { object = \"dagger\", count = \"1\" }] }\n",
                "add up to more",
            ),
        ],
    );
}
