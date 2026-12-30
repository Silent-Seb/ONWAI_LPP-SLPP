//! What the parser produces: the types of the two specifications use only these constructs.

/// A bound of a constraint: a number or the name of an `INTEGER` value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Bound {
    Number(i64),
    Value(String),
}

/// `(lower..upper)`; a single value gives equal bounds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Range {
    pub min: Bound,
    pub max: Bound,
}

/// A component of a `SEQUENCE` or an alternative of a `CHOICE`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Member {
    pub name: String,
    pub ty: Type,
    pub optional: bool,
    /// The value after `DEFAULT`.
    pub default: Option<String>,
    /// The comment on the line where the member ends, e.g. `Need ON` or `Cond Segmentation`.
    pub comment: Option<String>,
}

/// An extension addition.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Addition {
    Single(Member),
    /// `[[ ... ]]`.
    Group {
        members: Vec<Member>,
        /// The comment on the line of the closing brackets.
        comment: Option<String>,
    },
}

/// Members of a `SEQUENCE` or `CHOICE`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Members {
    pub root: Vec<Member>,
    pub extensible: bool,
    pub additions: Vec<Addition>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Type {
    Boolean,
    Null,
    Integer(Option<Range>),
    Enumerated {
        root: Vec<String>,
        extensible: bool,
        additions: Vec<String>,
    },
    BitString {
        size: Option<Range>,
        /// Named bits: `(name, position)`.
        named: Vec<(String, i64)>,
    },
    OctetString(Option<Range>),
    VisibleString(Option<Range>),
    /// The useful type of X.680: encoded as an unconstrained `VisibleString` (X.691 10.6.5).
    UtcTime,
    Sequence(Members),
    Choice(Members),
    SequenceOf {
        size: Option<Range>,
        element: Box<Type>,
    },
    Reference(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Definition {
    Type(Type),
    /// An `INTEGER` value.
    Value(i64),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Module {
    pub name: String,
    /// `(imported name, module it comes from)`.
    pub imports: Vec<(String, String)>,
    /// In the order of the module.
    pub assignments: Vec<(String, Definition)>,
}
