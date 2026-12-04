//! Plural categories: which of CLDR's six, `zero`, `one`, `two`, `few`, `many`, and `other`, a
//! count takes in a language, chosen by that language's [`PluralRules`].
//!
//! A template's `by = "<role>.number"` variants are keyed by these names, and a `generic`
//! language can give its head word a form per category ([`crate::GenericSpec::plural_forms`]).
//! English and Finnish use `one` and `other`; Polish `one`, `few`, and `many`; Arabic all six.
//!
//! The rules are data: a language writes them in CLDR's own syntax (Unicode TR35, "Language
//! Plural Rules"), one condition per category, and `other` is what no condition matches:
//!
//! ```
//! use ascmearc_lang::plural::{Category, PluralRules};
//!
//! // Polish for whole counts: 1; then 2–4 after the tens but not 12–14; then every other.
//! let polish = PluralRules::empty()
//!     .with(Category::One, "n = 1").unwrap()
//!     .with(Category::Few, "n mod 10 in 2..4 and n mod 100 not in 12..14").unwrap()
//!     .with(Category::Many, "n != 1").unwrap();
//! assert_eq!(polish.category(1), Category::One);
//! assert_eq!(polish.category(22), Category::Few);
//! assert_eq!(polish.category(12), Category::Many);
//! ```
//!
//! The counts the crate says are whole numbers (a phrase's count, an [`crate::Arg::Number`], a
//! list's length), so of CLDR's operands `n` and `i` are the count's absolute value and the
//! fraction and exponent operands (`v`, `w`, `f`, `t`, `c`, `e`) are 0. A rule written with
//! samples (`@integer 3, 4, 5`) reads: everything from the `@` on is ignored.
//! Without rules of its own a language has [`PluralRules::default`]: `one` for 1, `other` for
//! every other count, as English and Finnish say it.

use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::string::ToString;
use alloc::vec::Vec;
use core::fmt;

/// A plural category: the names CLDR gives the forms a count can take.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Category {
    /// `zero`.
    Zero,
    /// `one`: 1 in English, and whatever counts a language says as one.
    One,
    /// `two`.
    Two,
    /// `few`.
    Few,
    /// `many`.
    Many,
    /// `other`: every count no rule of the language matches.
    Other,
}

impl Category {
    /// Every category, in CLDR's order: the order the rules are tried in.
    pub const ALL: [Category; 6] = [
        Category::Zero,
        Category::One,
        Category::Two,
        Category::Few,
        Category::Many,
        Category::Other,
    ];

    /// The category's name: a template variant's key, a rule table's key.
    pub fn name(self) -> &'static str {
        match self {
            Category::Zero => "zero",
            Category::One => "one",
            Category::Two => "two",
            Category::Few => "few",
            Category::Many => "many",
            Category::Other => "other",
        }
    }

    /// The category of a name, if it is one.
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|c| c.name() == name)
    }
}

impl fmt::Display for Category {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// Why a plural rule is refused: the rule as written and the reason.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PluralRuleError {
    rule: String,
    reason: String,
}

impl PluralRuleError {
    fn new(rule: &str, reason: impl Into<String>) -> Self {
        Self {
            rule: rule.to_string(),
            reason: reason.into(),
        }
    }

    /// The rule as written (`few = "…"`).
    pub fn rule(&self) -> &str {
        &self.rule
    }

    /// Why it is refused.
    pub fn reason(&self) -> &str {
        &self.reason
    }
}

impl fmt::Display for PluralRuleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "plural rule `{}`: {}", self.rule, self.reason)
    }
}

impl core::error::Error for PluralRuleError {}

/// A language's plural rules: a condition per category but `other`, tried in CLDR's order; the
/// first that holds names the count's category, and a count none holds is `other`.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Deserialize),
    serde(try_from = "BTreeMap<String, String>")
)]
pub struct PluralRules {
    /// In CLDR's order, `other` never among them.
    rules: Vec<(Category, Condition)>,
}

/// `one` for 1, `other` for every other count: English's and Finnish's rule for whole numbers.
impl Default for PluralRules {
    fn default() -> Self {
        Self::empty()
            .with(Category::One, "n = 1")
            .expect("the built-in rule parses")
    }
}

impl PluralRules {
    /// No rule: every count is `other` (a language with one form for every count, such as
    /// Japanese).
    pub fn empty() -> Self {
        Self { rules: Vec::new() }
    }

    /// These rules and `category`'s `condition` (CLDR syntax), replacing any it had. `other`
    /// takes no condition: it is what none matches, so only samples (`@integer …`) or nothing
    /// may be written for it.
    pub fn with(mut self, category: Category, condition: &str) -> Result<Self, PluralRuleError> {
        let parsed = Condition::parse(condition)?;
        if category == Category::Other {
            return match parsed {
                None => Ok(self),
                Some(_) => Err(PluralRuleError::new(
                    condition,
                    "`other` is what no rule matches: it takes no condition",
                )),
            };
        }
        let Some(parsed) = parsed else {
            return Err(PluralRuleError::new(
                condition,
                format!("`{category}` needs a condition"),
            ));
        };
        self.rules.retain(|(c, _)| *c != category);
        self.rules.push((category, parsed));
        self.rules.sort_by_key(|(c, _)| *c);
        Ok(self)
    }

    /// The category of a count `n`.
    pub fn category(&self, n: i64) -> Category {
        let n = n.unsigned_abs();
        self.rules
            .iter()
            .find(|(_, condition)| condition.holds(n))
            .map_or(Category::Other, |(category, _)| *category)
    }

    /// The categories this language uses, in CLDR's order: those with a rule, and `other`.
    pub fn categories(&self) -> Vec<Category> {
        let mut out: Vec<Category> = self.rules.iter().map(|(c, _)| *c).collect();
        out.push(Category::Other);
        out
    }
}

/// A `[plurals]` table: category name to condition. The table is the whole rule: a category it
/// does not name has none.
impl TryFrom<BTreeMap<String, String>> for PluralRules {
    type Error = PluralRuleError;

    fn try_from(table: BTreeMap<String, String>) -> Result<Self, Self::Error> {
        let mut rules = Self::empty();
        for (name, condition) in &table {
            let Some(category) = Category::from_name(name) else {
                return Err(PluralRuleError::new(
                    &format!("{name} = \"{condition}\""),
                    "no such category (zero, one, two, few, many, other)",
                ));
            };
            rules = rules.with(category, condition)?;
        }
        Ok(rules)
    }
}

/// A condition: relations joined by `and`, those joined by `or` (`and` binds tighter).
#[derive(Clone, Debug, PartialEq, Eq)]
struct Condition {
    any: Vec<Vec<Relation>>,
}

/// `<operand> [% <modulus>] (= | !=) <ranges>`, and CLDR's word forms of it (`is`, `is not`,
/// `in`, `not in`, `within`, `not within`).
#[derive(Clone, Debug, PartialEq, Eq)]
struct Relation {
    /// Whether the operand is the count (`n`, `i`) rather than a fraction or exponent operand,
    /// which is 0 for a whole number.
    count: bool,
    modulus: Option<u64>,
    negated: bool,
    ranges: Vec<(u64, u64)>,
}

impl Relation {
    fn holds(&self, n: u64) -> bool {
        let value = if self.count { n } else { 0 };
        let value = self.modulus.map_or(value, |m| value % m);
        let within = self
            .ranges
            .iter()
            .any(|(low, high)| (*low..=*high).contains(&value));
        within != self.negated
    }
}

impl Condition {
    fn holds(&self, n: u64) -> bool {
        self.any.iter().any(|all| all.iter().all(|r| r.holds(n)))
    }

    /// The condition of `text`, without its samples: none for an empty one (`other`'s).
    fn parse(text: &str) -> Result<Option<Self>, PluralRuleError> {
        let rule = text.split('@').next().unwrap_or_default();
        let tokens = tokens(rule).map_err(|reason| PluralRuleError::new(text, reason))?;
        if tokens.is_empty() {
            return Ok(None);
        }
        let mut parser = Parser { tokens, at: 0 };
        let condition = parser
            .condition()
            .map_err(|reason| PluralRuleError::new(text, reason))?;
        match parser.tokens.get(parser.at) {
            None => Ok(Some(condition)),
            Some(token) => Err(PluralRuleError::new(
                text,
                format!("unexpected {token} after the condition"),
            )),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Token {
    Word(String),
    Number(u64),
    Mod,
    Equals,
    NotEquals,
    Range,
    Comma,
}

impl fmt::Display for Token {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Token::Word(word) => write!(f, "`{word}`"),
            Token::Number(n) => write!(f, "`{n}`"),
            Token::Mod => f.write_str("`%`"),
            Token::Equals => f.write_str("`=`"),
            Token::NotEquals => f.write_str("`!=`"),
            Token::Range => f.write_str("`..`"),
            Token::Comma => f.write_str("`,`"),
        }
    }
}

fn tokens(text: &str) -> Result<Vec<Token>, String> {
    let mut out = Vec::new();
    let mut chars = text.char_indices().peekable();
    while let Some((at, c)) = chars.next() {
        match c {
            c if c.is_whitespace() => {}
            '%' => out.push(Token::Mod),
            '=' => out.push(Token::Equals),
            ',' => out.push(Token::Comma),
            '!' if chars.next_if(|(_, c)| *c == '=').is_some() => out.push(Token::NotEquals),
            '.' if chars.next_if(|(_, c)| *c == '.').is_some() => out.push(Token::Range),
            c if c.is_ascii_digit() => {
                let mut end = at + 1;
                while let Some((i, _)) = chars.next_if(|(_, c)| c.is_ascii_digit()) {
                    end = i + 1;
                }
                let number = text[at..end]
                    .parse()
                    .map_err(|_| format!("`{}` is too large", &text[at..end]))?;
                out.push(Token::Number(number));
            }
            c if c.is_ascii_alphabetic() => {
                let mut end = at + 1;
                while let Some((i, _)) = chars.next_if(|(_, c)| c.is_ascii_alphabetic()) {
                    end = i + 1;
                }
                out.push(Token::Word(text[at..end].to_string()));
            }
            other => return Err(format!("unexpected `{other}`")),
        }
    }
    Ok(out)
}

struct Parser {
    tokens: Vec<Token>,
    at: usize,
}

impl Parser {
    fn next(&mut self) -> Option<Token> {
        let token = self.tokens.get(self.at).cloned();
        self.at += 1;
        token
    }

    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.at)
    }

    fn word(&mut self, word: &str) -> bool {
        let found = matches!(self.peek(), Some(Token::Word(w)) if w == word);
        if found {
            self.at += 1;
        }
        found
    }

    fn condition(&mut self) -> Result<Condition, String> {
        let mut any = vec![self.and_condition()?];
        while self.word("or") {
            any.push(self.and_condition()?);
        }
        Ok(Condition { any })
    }

    fn and_condition(&mut self) -> Result<Vec<Relation>, String> {
        let mut all = vec![self.relation()?];
        while self.word("and") {
            all.push(self.relation()?);
        }
        Ok(all)
    }

    fn relation(&mut self) -> Result<Relation, String> {
        let count = match self.next() {
            Some(Token::Word(operand)) => match operand.as_str() {
                "n" | "i" => true,
                "v" | "w" | "f" | "t" | "c" | "e" => false,
                _ => {
                    return Err(format!(
                        "`{operand}` is no operand (n, i, v, w, f, t, c, e)"
                    ));
                }
            },
            Some(token) => return Err(format!("expected an operand, found {token}")),
            None => return Err("expected an operand, found the end".to_string()),
        };
        let modulus = if self.peek() == Some(&Token::Mod) || self.word("mod") {
            if self.peek() == Some(&Token::Mod) {
                self.at += 1;
            }
            match self.next() {
                Some(Token::Number(0)) => return Err("a modulus of 0".to_string()),
                Some(Token::Number(m)) => Some(m),
                _ => return Err("`%` takes a number".to_string()),
            }
        } else {
            None
        };
        let (negated, single) = match self.next() {
            Some(Token::Equals) => (false, false),
            Some(Token::NotEquals) => (true, false),
            Some(Token::Word(word)) if word == "is" => (self.word("not"), true),
            Some(Token::Word(word)) if word == "in" || word == "within" => (false, false),
            Some(Token::Word(word)) if word == "not" => {
                if self.word("in") || self.word("within") {
                    (true, false)
                } else {
                    return Err("`not` takes `in` or `within`".to_string());
                }
            }
            Some(token) => return Err(format!("expected `=` or `!=`, found {token}")),
            None => return Err("expected `=` or `!=`, found the end".to_string()),
        };
        let ranges = if single {
            match self.next() {
                Some(Token::Number(n)) => vec![(n, n)],
                _ => return Err("`is` takes a number".to_string()),
            }
        } else {
            self.ranges()?
        };
        Ok(Relation {
            count,
            modulus,
            negated,
            ranges,
        })
    }

    /// `2..4, 22, 32..34`.
    fn ranges(&mut self) -> Result<Vec<(u64, u64)>, String> {
        let mut out = Vec::new();
        loop {
            let Some(Token::Number(low)) = self.next() else {
                return Err("expected a number or a range".to_string());
            };
            let high = if self.peek() == Some(&Token::Range) {
                self.at += 1;
                match self.next() {
                    Some(Token::Number(high)) if high >= low => high,
                    Some(Token::Number(high)) => {
                        return Err(format!("the range {low}..{high} is empty"));
                    }
                    _ => return Err("`..` takes a number".to_string()),
                }
            } else {
                low
            };
            out.push((low, high));
            if self.peek() != Some(&Token::Comma) {
                return Ok(out);
            }
            self.at += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Category::*;

    fn rules(table: &[(Category, &str)]) -> PluralRules {
        table
            .iter()
            .fold(PluralRules::empty(), |rules, (category, condition)| {
                rules
                    .with(*category, condition)
                    .unwrap_or_else(|e| panic!("{e}"))
            })
    }

    /// The category of each count, as one line: `0:other 1:one 2:other`.
    fn say(rules: &PluralRules, counts: impl IntoIterator<Item = i64>) -> String {
        counts
            .into_iter()
            .map(|n| format!("{n}:{}", rules.category(n)))
            .collect::<Vec<_>>()
            .join(" ")
    }

    /// Polish's three forms for whole counts, written for this test: `few` is 2 to 4 after the
    /// tens but not 12 to 14, `many` every other count but 1 (tried after `few`).
    fn polish() -> PluralRules {
        rules(&[
            (One, "n = 1 @integer 1"),
            (Few, "i % 10 = 2..4 and i % 100 != 12..14 @integer 3, 4, 23"),
            (Many, "n != 1"),
        ])
    }

    /// Arabic's six for whole counts, written for this test: 0, 1, 2; 3 to 10 after the
    /// hundreds; 11 to 99 after them (tried after `few`, so "not 0 to 10"); the rest `other`.
    fn arabic() -> PluralRules {
        rules(&[
            (Zero, "n = 0"),
            (One, "n = 1"),
            (Two, "n = 2"),
            (Few, "n % 100 within 3..10"),
            (Many, "n % 100 != 0..10"),
        ])
    }

    #[test]
    fn english_and_finnish_say_one_and_other() {
        let rules = PluralRules::default();
        assert_eq!(
            say(&rules, [0, 1, 2, 5, 11, 21, 101, -1]),
            "0:other 1:one 2:other 5:other 11:other 21:other 101:other -1:one"
        );
        assert_eq!(rules.categories(), [One, Other]);
    }

    #[test]
    fn polish_says_one_few_and_many() {
        let rules = polish();
        assert_eq!(
            say(
                &rules,
                [0, 1, 2, 4, 5, 11, 12, 14, 21, 22, 24, 25, 102, 112, 122]
            ),
            "0:many 1:one 2:few 4:few 5:many 11:many 12:many 14:many 21:many 22:few 24:few \
             25:many 102:few 112:many 122:few"
        );
        assert_eq!(rules.categories(), [One, Few, Many, Other]);
    }

    #[test]
    fn arabic_says_all_six() {
        let rules = arabic();
        assert_eq!(
            say(&rules, [0, 1, 2, 3, 10, 11, 99, 100, 102, 103, 111, 1000]),
            "0:zero 1:one 2:two 3:few 10:few 11:many 99:many 100:other 102:other 103:few \
             111:many 1000:other"
        );
        assert_eq!(rules.categories(), Category::ALL);
    }

    #[test]
    fn the_word_forms_and_the_fraction_and_exponent_operands_read() {
        // Russian's forms for whole counts, written for this test in the word forms.
        let russian = rules(&[
            (One, "n mod 100 is not 11 and n mod 10 is 1"),
            (Few, "n mod 100 not in 12..14 and n mod 10 in 2..4"),
            (Many, "n mod 100 in 11..14 or n mod 10 within 0, 5..9"),
        ]);
        assert_eq!(
            say(&russian, [1, 2, 5, 11, 21, 22, 111, 112]),
            "1:one 2:few 5:many 11:many 21:one 22:few 111:many 112:many"
        );
        // A made-up rule over the fraction and exponent operands, which are 0 for a whole count:
        // `w = 0` always holds, `t != 0` and `e = 1..9` never.
        let millions = rules(&[
            (One, "n = 0, 1"),
            (
                Many,
                "w = 0 and n % 1000000 = 0 and n is not 0 or t != 0 or e = 1..9",
            ),
        ]);
        assert_eq!(
            say(&millions, [0, 1, 2, 1_000_000, 2_000_000, 1_000_001]),
            "0:one 1:one 2:other 1000000:many 2000000:many 1000001:other"
        );
    }

    #[test]
    fn a_table_reads_and_replaces_the_default() {
        let table: BTreeMap<String, String> = [
            ("one", "n = 1"),
            ("two", "n = 2"),
            ("other", " @integer 0, 3, 4"),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
        let rules = PluralRules::try_from(table).expect("reads");
        assert_eq!(rules.categories(), [One, Two, Other]);
        assert_eq!(say(&rules, [1, 2, 3]), "1:one 2:two 3:other");
        assert_eq!(PluralRules::empty().category(1), Other);
        assert_eq!(
            PluralRules::default()
                .with(One, "n = 0")
                .expect("ok")
                .category(1),
            Other,
            "a category given again replaces its rule"
        );
    }

    #[test]
    fn a_malformed_rule_says_why() {
        let refused = |category: Category, condition: &str| {
            PluralRules::empty()
                .with(category, condition)
                .expect_err(condition)
                .reason()
                .to_string()
        };
        assert!(refused(One, "x = 1").contains("no operand"));
        assert!(refused(One, "n % 0 = 1").contains("modulus of 0"));
        assert!(refused(One, "n = 4..2").contains("empty"));
        assert!(refused(One, "n = 1 and").contains("the end"));
        assert!(refused(One, "n 1").contains("expected `=`"));
        assert!(refused(One, "n = 1 1").contains("unexpected"));
        assert!(refused(One, "n = 1 # x").contains("unexpected `#`"));
        assert!(refused(One, "n = 99999999999999999999").contains("too large"));
        assert!(refused(One, "@integer 1").contains("needs a condition"));
        assert!(refused(Other, "n = 1").contains("no condition"));
        assert!(refused(Few, "n not 2").contains("`not` takes"));
        let table: BTreeMap<String, String> = [("several".to_string(), "n = 2".to_string())]
            .into_iter()
            .collect();
        let error = PluralRules::try_from(table).expect_err("unknown");
        assert!(error.to_string().contains("no such category"), "{error}");
    }
}
