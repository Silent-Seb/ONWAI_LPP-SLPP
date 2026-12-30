//! What generated types share: the [`Codec`] trait, the path to a field that failed, and unknown extension additions.

use std::fmt;

use crate::{Error, Reader, Result, Writer};

/// A step on the way to a value inside a message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Segment {
    /// A component or alternative, by its ASN.1 name.
    Field(&'static str),
    /// An element of a `SEQUENCE OF`.
    Item(usize),
}

/// Why a message could not be encoded or decoded, and where.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fault {
    pub error: Error,
    /// From the outermost value to the one that failed.
    pub path: Vec<Segment>,
}

impl fmt::Display for Fault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.error)?;
        if !self.path.is_empty() {
            f.write_str(" at ")?;
        }
        write_path(f, &self.path)
    }
}

/// `a.b[0]`.
pub(crate) fn write_path(f: &mut fmt::Formatter<'_>, path: &[Segment]) -> fmt::Result {
    for (i, segment) in path.iter().enumerate() {
        match segment {
            Segment::Field(name) if i == 0 => f.write_str(name)?,
            Segment::Field(name) => write!(f, ".{name}")?,
            Segment::Item(n) => write!(f, "[{n}]")?,
        }
    }
    Ok(())
}

impl std::error::Error for Fault {}

/// The extension additions of a received `SEQUENCE` that this version of the specification does not have. They are written
/// back as they were. Leave it at its default in a value you build.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Extensions {
    /// Length of the received presence bit map; 0 for "as many as this version defines".
    pub bitmap_len: usize,
    /// `(position in the bit map, octets of the open type)`, in ascending order of position.
    pub unknown: Vec<(usize, Vec<u8>)>,
}

impl Extensions {
    /// Whether this is the value of one that was built, with nothing received.
    pub fn is_default(&self) -> bool {
        self.bitmap_len == 0 && self.unknown.is_empty()
    }
}

/// A type with an unaligned PER encoding.
pub trait Codec: Sized {
    /// Append the encoding of the value.
    fn encode(&self, w: &mut Writer) -> Result<()>;

    /// Read one value.
    fn decode(r: &mut Reader<'_>) -> Result<Self>;

    /// The complete encoding of an outermost value (11.1).
    fn to_uper(&self) -> std::result::Result<Vec<u8>, Fault> {
        let mut w = Writer::new();
        match self.encode(&mut w) {
            Ok(()) => Ok(w.finish()),
            Err(error) => Err(Fault {
                error,
                path: w.path,
            }),
        }
    }

    /// Decode a complete encoding; only its padding may follow the value.
    fn from_uper(data: &[u8]) -> std::result::Result<Self, Fault> {
        Self::from_uper_noting(data).map(|(v, _)| v)
    }

    /// As [`Codec::from_uper`], also giving the places where something of a later version was received: an extension
    /// addition, `CHOICE` alternative or `ENUMERATED` value that this version does not define.
    fn from_uper_noting(data: &[u8]) -> std::result::Result<(Self, Vec<Vec<Segment>>), Fault> {
        let mut r = Reader::new(data);
        match Self::decode(&mut r) {
            Ok(v) => match r.clone().finish() {
                Ok(()) => Ok((v, r.unknown)),
                Err(error) => Err(Fault {
                    error,
                    path: Vec::new(),
                }),
            },
            Err(error) => Err(Fault {
                error,
                path: r.path,
            }),
        }
    }
}

impl Writer {
    /// Note that the following bits belong to `segment`, until [`Writer::leave`]. After an error the path stays as it was.
    pub fn enter(&mut self, segment: Segment) {
        self.path.push(segment);
    }

    /// Leave the innermost segment.
    pub fn leave(&mut self) {
        self.path.pop();
    }

    /// The presence bit map of a `SEQUENCE` with extension additions: `known[i]` says whether addition `i` of this version is
    /// sent; `extensions` holds the others. The open types follow: the known ones, then [`Writer::unknown_extensions`].
    pub fn extension_presence(&mut self, known: &[bool], extensions: &Extensions) -> Result<()> {
        let mut highest = known.iter().rposition(|&p| p).map_or(0, |i| i + 1);
        let mut next = known.len();
        for &(i, _) in &extensions.unknown {
            // a bit map larger than this did not come from a decoder
            if i < next || i >= 1 << 20 {
                return Err(Error::OutOfRange);
            }
            next = i + 1;
            highest = next;
        }
        let len = match extensions.bitmap_len {
            0 => known.len().max(highest),
            n if n < 1 << 20 => n.max(highest),
            _ => return Err(Error::OutOfRange),
        };
        let mut present = vec![false; len];
        for (slot, &p) in present.iter_mut().zip(known) {
            *slot = p;
        }
        for &(i, _) in &extensions.unknown {
            present[i] = true;
        }
        self.extension_bitmap(&present)
    }

    /// The open types of the unknown additions.
    pub fn unknown_extensions(&mut self, extensions: &Extensions) -> Result<()> {
        extensions
            .unknown
            .iter()
            .try_for_each(|(_, octets)| self.open_type_octets(octets))
    }
}

impl<'a> Reader<'a> {
    /// Note that the following bits belong to `segment`, until [`Reader::leave`]. After an error the path stays as it was.
    pub fn enter(&mut self, segment: Segment) {
        self.path.push(segment);
    }

    /// Leave the innermost segment.
    pub fn leave(&mut self) {
        self.path.pop();
    }

    /// Record that what is at the current path is not defined in this version.
    pub fn note_unknown(&mut self) {
        // hostile input can repeat this without end; the first ones are enough
        if self.unknown.len() < 256 {
            self.unknown.push(self.path.clone());
        }
    }

    /// The path to what is being read.
    pub fn path(&self) -> &[Segment] {
        &self.path
    }

    /// The open types of the additions this version does not have: those from position `known` of the bit map `present`.
    /// Call it after the known ones are read.
    pub fn unknown_extensions(&mut self, present: &[bool], known: usize) -> Result<Extensions> {
        let mut unknown = Vec::new();
        for (i, _) in present.iter().enumerate().skip(known).filter(|(_, p)| **p) {
            unknown.push((i, self.open_type_octets()?));
        }
        if !unknown.is_empty() {
            self.note_unknown();
        }
        // a bit map with nothing in it is not sent (19.1), so its length is not kept
        let bitmap_len = if present.contains(&true) {
            present.len()
        } else {
            0
        };
        Ok(Extensions {
            bitmap_len,
            unknown,
        })
    }
}
