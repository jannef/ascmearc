//! What a form is asked in: the case, the number, and the possessive suffix.

/// The fourteen cases of a Finnish nominal.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Case {
    /// `miekka`, `miekat`.
    Nominative,
    /// `miekan`, `miekkojen`.
    Genitive,
    /// `miekkaa`, `miekkoja`.
    Partitive,
    /// `miekassa`: in.
    Inessive,
    /// `miekasta`: out of.
    Elative,
    /// `miekkaan`: into.
    Illative,
    /// `miekalla`: on, at, with.
    Adessive,
    /// `miekalta`: off, from.
    Ablative,
    /// `miekalle`: onto, to.
    Allative,
    /// `miekkana`: as.
    Essive,
    /// `miekaksi`: into, becoming.
    Translative,
    /// `miekatta`: without.
    Abessive,
    /// Plural only (`miekkoine-`), said with a possessive suffix: `miekkoineen`, with its
    /// swords.
    Comitative,
    /// Plural only (`miekoin`), with no possessive suffix.
    Instructive,
}

impl Case {
    /// Every case, in the order of the usual declension tables.
    pub const ALL: [Case; 14] = [
        Case::Nominative,
        Case::Genitive,
        Case::Partitive,
        Case::Inessive,
        Case::Elative,
        Case::Illative,
        Case::Adessive,
        Case::Ablative,
        Case::Allative,
        Case::Essive,
        Case::Translative,
        Case::Abessive,
        Case::Comitative,
        Case::Instructive,
    ];

    /// The twelve cases with a singular: every case but the comitative and the instructive.
    pub const SINGULAR: [Case; 12] = [
        Case::Nominative,
        Case::Genitive,
        Case::Partitive,
        Case::Inessive,
        Case::Elative,
        Case::Illative,
        Case::Adessive,
        Case::Ablative,
        Case::Allative,
        Case::Essive,
        Case::Translative,
        Case::Abessive,
    ];

    /// Whether the case has only a plural (the comitative and the instructive): asked in the
    /// singular, it gives its plural.
    pub fn plural_only(self) -> bool {
        matches!(self, Case::Comitative | Case::Instructive)
    }
}

/// The grammatical number.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Number {
    /// One: `miekka`.
    Singular,
    /// Several: `miekat`.
    Plural,
}

impl Number {
    /// [`Number::Plural`] when `plural`, else [`Number::Singular`].
    pub fn of(plural: bool) -> Number {
        if plural {
            Number::Plural
        } else {
            Number::Singular
        }
    }

    pub(crate) fn is_plural(self) -> bool {
        self == Number::Plural
    }
}

/// The possessive suffixes: whose the thing is (`miekkani`, my sword).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Possessive {
    /// `-ni`: my.
    FirstSingular,
    /// `-si`: your (one of you).
    SecondSingular,
    /// `-nsA` or a lengthened vowel and `n`: his, her, its, their (`miekkansa`, `miekassaan`).
    Third,
    /// `-mme`: our.
    FirstPlural,
    /// `-nne`: your (several of you).
    SecondPlural,
}

impl Possessive {
    /// Every possessive suffix, first person singular first.
    pub const ALL: [Possessive; 5] = [
        Possessive::FirstSingular,
        Possessive::SecondSingular,
        Possessive::Third,
        Possessive::FirstPlural,
        Possessive::SecondPlural,
    ];
}
