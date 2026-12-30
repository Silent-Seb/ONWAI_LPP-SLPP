use crate::{Alphabet, BitString, Error, Index, K16, K64, Result, Segment, Size, width};

/// Builds an encoding, bit by bit, without padding (11.1.3).
///
/// After an error the contents are unspecified: discard the writer.
#[derive(Debug, Default, Clone)]
pub struct Writer {
    bytes: Vec<u8>,
    bits: usize,
    pub(crate) path: Vec<Segment>,
    pub(crate) inspection: Option<crate::inspect::Inspection>,
}

impl Writer {
    /// An empty encoding.
    pub fn new() -> Self {
        Self::default()
    }

    /// Number of bits written.
    pub fn bit_len(&self) -> usize {
        self.bits
    }

    /// The complete encoding of an outermost value: padded to octets, at least one of them (11.1.3.1).
    pub fn finish(mut self) -> Vec<u8> {
        if self.bytes.is_empty() {
            self.bytes.push(0);
        }
        self.bytes
    }

    /// One bit; also a `BOOLEAN` (clause 12).
    pub fn bit(&mut self, b: bool) {
        if self.bits.is_multiple_of(8) {
            self.bytes.push(0);
        }
        if b && let Some(last) = self.bytes.last_mut() {
            *last |= 0x80 >> (self.bits % 8);
        }
        self.bits += 1;
    }

    /// The low `n` bits of `v` (at most 64), most significant first.
    pub fn bits(&mut self, v: u64, n: u32) {
        for i in (0..n.min(64)).rev() {
            self.bit(v >> i & 1 != 0);
        }
    }

    /// Whole octets, at whatever bit position the encoding is.
    pub fn octets(&mut self, data: &[u8]) {
        if self.bits.is_multiple_of(8) {
            self.bytes.extend_from_slice(data);
            self.bits += 8 * data.len();
        } else {
            for &b in data {
                self.bits(b.into(), 8);
            }
        }
    }

    /// A constrained whole number (11.5), also an `INTEGER (lb..ub)` without extension marker (13.2.2).
    pub fn constrained(&mut self, v: i64, lb: i64, ub: i64) -> Result<()> {
        if v < lb || v > ub {
            return Err(Error::OutOfRange);
        }
        self.bits(v.wrapping_sub(lb) as u64, width(ub.wrapping_sub(lb) as u64));
        Ok(())
    }

    /// An `INTEGER (lb..ub, ...)` (13.1).
    pub fn extensible_integer(&mut self, v: i64, lb: i64, ub: i64) -> Result<()> {
        let outside = v < lb || v > ub;
        self.bit(outside);
        if outside {
            self.unconstrained(v);
            Ok(())
        } else {
            self.constrained(v, lb, ub)
        }
    }

    /// A semi-constrained whole number with its length (11.7, 13.2.6).
    pub fn semi_constrained(&mut self, v: i64, lb: i64) -> Result<()> {
        if v < lb {
            return Err(Error::OutOfRange);
        }
        self.non_negative(v.wrapping_sub(lb) as u64);
        Ok(())
    }

    /// An unconstrained whole number with its length (11.8): minimum octets, two's complement.
    pub fn unconstrained(&mut self, v: i64) {
        let all = v.to_be_bytes();
        // drop leading octets that only repeat the sign (11.4.6)
        let skip = all
            .windows(2)
            .take_while(|w| (w[0] == 0 && w[1] < 0x80) || (w[0] == 0xff && w[1] >= 0x80))
            .count();
        self.short_octets(&all[skip..]);
    }

    fn non_negative(&mut self, v: u64) {
        let all = v.to_be_bytes();
        let skip = all[..7].iter().take_while(|&&b| b == 0).count();
        self.short_octets(&all[skip..]);
    }

    /// At most 8 octets after their one-octet length determinant.
    fn short_octets(&mut self, data: &[u8]) {
        self.bits(data.len() as u64, 8);
        self.octets(data);
    }

    /// A normally small non-negative whole number (11.6).
    pub fn normally_small(&mut self, v: u64) {
        self.bit(v > 63);
        if v > 63 {
            self.non_negative(v);
        } else {
            self.bits(v, 6);
        }
    }

    /// The general length determinant followed by `n` items, fragmented if `n` is 16K or more (11.9.3.5 to 11.9.3.8).
    /// `item` writes item `i`.
    pub fn counted(
        &mut self,
        n: usize,
        mut item: impl FnMut(&mut Self, usize) -> Result<()>,
    ) -> Result<()> {
        let mut done = 0;
        loop {
            let left = n - done;
            let (chunk, last) = if left < 128 {
                self.bits(left as u64, 8);
                (left, true)
            } else if left < K16 {
                self.bits(0x8000 | left as u64, 16);
                (left, true)
            } else {
                let m = (left / K16).min(4);
                self.bits(0xc0 | m as u64, 8);
                (m * K16, false)
            };
            for i in done..done + chunk {
                item(self, i)?;
            }
            done += chunk;
            if last {
                return Ok(());
            }
        }
    }

    /// `n` items under a size constraint: the body of a `SEQUENCE OF` (clause 20), and of the string types.
    pub fn sized(
        &mut self,
        size: Size,
        n: usize,
        mut item: impl FnMut(&mut Self, usize) -> Result<()>,
    ) -> Result<()> {
        let count = n as u64;
        let root = size.contains(count);
        if size.extensible {
            self.bit(!root);
            if !root {
                return self.counted(n, item);
            }
        } else if !root {
            return Err(Error::Size);
        }
        match size.max {
            Some(max) if max < K64 => {
                self.constrained(count as i64, size.min as i64, max as i64)?;
                (0..n).try_for_each(|i| item(self, i))
            }
            _ => self.counted(n, item),
        }
    }

    /// An `OCTET STRING` (clause 17).
    pub fn octet_string(&mut self, size: Size, data: &[u8]) -> Result<()> {
        self.sized(size, data.len(), |w, i| {
            w.bits(data[i].into(), 8);
            Ok(())
        })
    }

    /// A `BIT STRING` (clause 16). The bits are written as they are; see [`BitString::trimmed`] for named bit lists.
    pub fn bit_string(&mut self, size: Size, v: &BitString) -> Result<()> {
        self.sized(size, v.len(), |w, i| {
            w.bit(v.get(i));
            Ok(())
        })
    }

    /// A known-multiplier character string (30.5).
    pub fn string(&mut self, size: Size, alphabet: Alphabet<'_>, v: &str) -> Result<()> {
        let data = v.as_bytes();
        self.sized(size, data.len(), |w, i| {
            w.bits(alphabet.value(data[i])?, alphabet.bits());
            Ok(())
        })
    }

    /// The index of a `CHOICE` alternative or `ENUMERATED` value among `root_count` root ones (14.2, 14.3, 23.4 to 23.8).
    pub fn index(&mut self, index: Index, root_count: u64, extensible: bool) -> Result<()> {
        match index {
            Index::Root(i) => {
                if i >= root_count {
                    return Err(Error::OutOfRange);
                }
                if extensible {
                    self.bit(false);
                }
                self.bits(i, width(root_count - 1));
            }
            Index::Extension(i) => {
                if !extensible {
                    return Err(Error::OutOfRange);
                }
                self.bit(true);
                self.normally_small(i);
            }
        }
        Ok(())
    }

    /// The presence bit map of the extension additions of a `SEQUENCE`, after its length as a normally small length
    /// (19.7, 19.8, 11.9.3.4). It cannot be empty.
    pub fn extension_bitmap(&mut self, present: &[bool]) -> Result<()> {
        let n = present.len();
        if n == 0 {
            return Err(Error::Size);
        }
        let bit = |w: &mut Self, i: usize| {
            w.bit(present[i]);
            Ok(())
        };
        self.bit(n > 64);
        if n > 64 {
            self.counted(n, bit)
        } else {
            self.bits(n as u64 - 1, 6);
            present.iter().for_each(|&b| self.bit(b));
            Ok(())
        }
    }

    /// An open type whose complete encoding is already known, such as an extension addition that was not decoded (11.2).
    pub fn open_type_octets(&mut self, encoding: &[u8]) -> Result<()> {
        if encoding.is_empty() {
            return Err(Error::Size);
        }
        self.octet_string(Size::ANY, encoding)
    }

    /// An open type: `value` is encoded on its own, padded to octets and preceded by its length (11.2).
    pub fn open_type(&mut self, value: impl FnOnce(&mut Self) -> Result<()>) -> Result<()> {
        let mut inner = Self::new();
        // the path continues inside, and is kept if the value fails
        inner.path = std::mem::take(&mut self.path);
        inner.inspection = self.inspection.take();
        let result = value(&mut inner);
        self.path = std::mem::take(&mut inner.path);
        self.inspection = inner.inspection.take();
        result?;
        self.open_type_octets(&inner.finish())
    }
}
