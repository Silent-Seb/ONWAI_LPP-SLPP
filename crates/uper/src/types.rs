use std::fmt;

/// Why encoding or decoding failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    /// The input ends before the value does.
    UnexpectedEnd,
    /// A number is outside the range its type allows.
    OutOfRange,
    /// A size is outside the size constraint of its type.
    Size,
    /// A number does not fit in 64 bits, or a length does not fit in memory.
    Overflow,
    /// A length determinant that X.691 does not allow.
    BadLength,
    /// A character outside the permitted alphabet.
    Character,
    /// Bits are left after the value: more than the padding of the last octet, or padding that is not zero.
    TrailingBits,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::UnexpectedEnd => "unexpected end of input",
            Self::OutOfRange => "number outside its range",
            Self::Size => "size outside its constraint",
            Self::Overflow => "number too large",
            Self::BadLength => "invalid length determinant",
            Self::Character => "character outside the permitted alphabet",
            Self::TrailingBits => "bits left after the value",
        })
    }
}

impl std::error::Error for Error {}

/// Result of this crate.
pub type Result<T> = std::result::Result<T, Error>;

/// A PER-visible size constraint (10.3): of a `SEQUENCE OF`, a string of any kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Size {
    /// Lower bound; 0 if unconstrained.
    pub min: u64,
    /// Upper bound, if there is one.
    pub max: Option<u64>,
    /// The constraint has an extension marker.
    pub extensible: bool,
}

impl Size {
    /// No constraint.
    pub const ANY: Self = Self {
        min: 0,
        max: None,
        extensible: false,
    };

    /// `SIZE (n)`.
    pub const fn fixed(n: u64) -> Self {
        Self::range(n, n)
    }

    /// `SIZE (min..max)`.
    pub const fn range(min: u64, max: u64) -> Self {
        Self {
            min,
            max: Some(max),
            extensible: false,
        }
    }

    /// The same constraint with `...`.
    pub const fn extensible(self) -> Self {
        Self {
            extensible: true,
            ..self
        }
    }

    /// Whether `n` is in the extension root.
    pub fn contains(&self, n: u64) -> bool {
        n >= self.min && self.max.is_none_or(|max| n <= max)
    }
}

/// The alternative of a `CHOICE` or the value of an `ENUMERATED`, as its index (14.1, 23.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Index {
    /// Index in the extension root.
    Root(u64),
    /// Index among the extension additions.
    Extension(u64),
}

/// A `BIT STRING` value: `len` bits, the first one in the most significant bit of the first octet.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct BitString {
    bytes: Vec<u8>,
    len: usize,
}

impl BitString {
    /// The first `len` bits of `bytes`. Unused bits are cleared, so equal values compare equal.
    pub fn new(bytes: impl Into<Vec<u8>>, len: usize) -> Result<Self> {
        let mut bytes = bytes.into();
        if len.div_ceil(8) > bytes.len() {
            return Err(Error::Size);
        }
        bytes.truncate(len.div_ceil(8));
        if let (Some(last), 1..) = (bytes.last_mut(), len % 8) {
            *last &= 0xff << (8 - len % 8);
        }
        Ok(Self { bytes, len })
    }

    /// Number of bits.
    pub fn len(&self) -> usize {
        self.len
    }

    /// Whether there are no bits.
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// The octets; unused bits of the last one are zero.
    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// Bit `i`; false beyond the end.
    pub fn get(&self, i: usize) -> bool {
        i < self.len && self.bytes[i / 8] & (0x80 >> (i % 8)) != 0
    }

    /// The form a sender uses for a type with a named bit list (16.2, 16.3): trailing zero bits removed, or added, to get the
    /// shortest string of at least `min` bits. Decoding does not apply this, so a received value is re-encoded as it was.
    pub fn trimmed(&self, min: usize) -> Self {
        let used = (0..self.len)
            .rev()
            .find(|&i| self.get(i))
            .map_or(0, |i| i + 1);
        let len = used.max(min);
        let mut bytes = self.bytes.clone();
        bytes.resize(len.div_ceil(8), 0);
        bytes.truncate(len.div_ceil(8));
        Self { bytes, len }
    }
}

/// The effective permitted alphabet of a known-multiplier character string type (30.5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Alphabet<'a> {
    /// The characters in canonical (ascending) order; `None` is all of `VisibleString`.
    chars: Option<&'a [u8]>,
}

impl<'a> Alphabet<'a> {
    /// `VisibleString` without a permitted-alphabet constraint: space to `~`.
    pub const VISIBLE: Self = Self { chars: None };

    /// A permitted alphabet; `chars` must be in ascending order without repetitions, and not empty.
    pub fn new(chars: &'a [u8]) -> Result<Self> {
        if chars.is_empty() || chars.windows(2).any(|w| w[0] >= w[1]) {
            return Err(Error::Character);
        }
        Ok(Self { chars: Some(chars) })
    }

    /// Bits per character (30.5.2), and whether characters are sent as their index rather than their code (30.5.4).
    fn form(&self) -> (u32, bool) {
        match self.chars {
            None => (7, false),
            Some(c) => {
                let bits = crate::width(c.len() as u64 - 1);
                let largest = c.last().copied().unwrap_or(0);
                (bits, u32::from(largest) > (1u32 << bits) - 1)
            }
        }
    }

    pub(crate) fn bits(&self) -> u32 {
        self.form().0
    }

    pub(crate) fn value(&self, c: u8) -> Result<u64> {
        match self.chars {
            None if (b' '..=b'~').contains(&c) => Ok(c.into()),
            None => Err(Error::Character),
            Some(chars) => {
                let i = chars.binary_search(&c).map_err(|_| Error::Character)?;
                Ok(if self.form().1 { i as u64 } else { c.into() })
            }
        }
    }

    pub(crate) fn character(&self, v: u64) -> Result<u8> {
        let c = match self.chars {
            Some(chars) if self.form().1 => {
                usize::try_from(v).ok().and_then(|i| chars.get(i).copied())
            }
            _ => u8::try_from(v).ok(),
        };
        let c = c.ok_or(Error::Character)?;
        self.value(c)?;
        Ok(c)
    }
}
