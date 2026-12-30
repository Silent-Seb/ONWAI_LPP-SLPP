use crate::{Alphabet, BitString, Error, Index, K16, K64, Result, Segment, Size, width};

/// Reads an encoding bit by bit.
#[derive(Debug, Clone)]
pub struct Reader<'a> {
    data: &'a [u8],
    pos: usize,
    pub(crate) path: Vec<Segment>,
    pub(crate) unknown: Vec<Vec<Segment>>,
}

impl<'a> Reader<'a> {
    /// Read `data` from its first bit.
    pub fn new(data: &'a [u8]) -> Self {
        Self {
            data,
            pos: 0,
            path: Vec::new(),
            unknown: Vec::new(),
        }
    }

    /// Bits not yet read.
    pub fn remaining(&self) -> usize {
        self.data.len() * 8 - self.pos
    }

    /// Check that only the padding of a complete encoding is left (11.1.3.1): fewer than 8 zero bits, or the single zero
    /// octet of an empty value.
    pub fn finish(mut self) -> Result<()> {
        let empty_value = self.pos == 0 && self.data.len() == 1;
        if self.remaining() >= 8 && !empty_value {
            return Err(Error::TrailingBits);
        }
        while self.remaining() > 0 {
            if self.bit()? {
                return Err(Error::TrailingBits);
            }
        }
        Ok(())
    }

    /// One bit; also a `BOOLEAN` (clause 12).
    pub fn bit(&mut self) -> Result<bool> {
        let byte = self.data.get(self.pos / 8).ok_or(Error::UnexpectedEnd)?;
        let b = byte & (0x80 >> (self.pos % 8)) != 0;
        self.pos += 1;
        Ok(b)
    }

    /// `n` bits (at most 64), most significant first.
    pub fn bits(&mut self, n: u32) -> Result<u64> {
        if n > 64 {
            return Err(Error::Overflow);
        }
        (0..n).try_fold(0, |v, _| Ok(v << 1 | u64::from(self.bit()?)))
    }

    /// `n` whole octets.
    pub fn octets(&mut self, n: usize) -> Result<Vec<u8>> {
        if n > self.remaining() / 8 {
            return Err(Error::UnexpectedEnd);
        }
        (0..n).map(|_| Ok(self.bits(8)? as u8)).collect()
    }

    /// A constrained whole number (11.5).
    pub fn constrained(&mut self, lb: i64, ub: i64) -> Result<i64> {
        if ub < lb {
            return Err(Error::OutOfRange);
        }
        let span = ub.wrapping_sub(lb) as u64;
        let offset = self.bits(width(span))?;
        if offset > span {
            return Err(Error::OutOfRange);
        }
        Ok(lb.wrapping_add(offset as i64))
    }

    /// An `INTEGER (lb..ub, ...)` (13.1).
    pub fn extensible_integer(&mut self, lb: i64, ub: i64) -> Result<i64> {
        if self.bit()? {
            self.unconstrained()
        } else {
            self.constrained(lb, ub)
        }
    }

    /// A semi-constrained whole number with its length (11.7).
    pub fn semi_constrained(&mut self, lb: i64) -> Result<i64> {
        let offset = self.non_negative()?;
        lb.checked_add_unsigned(offset).ok_or(Error::Overflow)
    }

    /// An unconstrained whole number with its length (11.8).
    pub fn unconstrained(&mut self) -> Result<i64> {
        let data = self.short_octets()?;
        let sign = if data[0] >= 0x80 { -1 } else { 0 };
        Ok(data.iter().fold(sign, |v, &b| v << 8 | i64::from(b)))
    }

    fn non_negative(&mut self) -> Result<u64> {
        let data = self.short_octets()?;
        Ok(data.iter().fold(0, |v, &b| v << 8 | u64::from(b)))
    }

    /// 1 to 8 octets after their length determinant.
    fn short_octets(&mut self) -> Result<Vec<u8>> {
        match self.bits(8)? {
            0 => Err(Error::BadLength),
            n @ 1..=8 => self.octets(n as usize),
            _ => Err(Error::Overflow),
        }
    }

    /// A normally small non-negative whole number (11.6).
    pub fn normally_small(&mut self) -> Result<u64> {
        if self.bit()? {
            self.non_negative()
        } else {
            self.bits(6)
        }
    }

    /// The general length determinant and its items, with reassembly of fragments (11.9.3.5 to 11.9.3.8). `item` reads one
    /// item; returns how many there were.
    pub fn counted(&mut self, mut item: impl FnMut(&mut Self) -> Result<()>) -> Result<usize> {
        let mut total = 0usize;
        loop {
            let first = self.bits(8)? as usize;
            let (chunk, last) = if first < 0x80 {
                (first, true)
            } else if first < 0xc0 {
                ((first & 0x3f) << 8 | self.bits(8)? as usize, true)
            } else {
                match first & 0x3f {
                    m @ 1..=4 => (m * K16, false),
                    _ => return Err(Error::BadLength),
                }
            };
            total = total.checked_add(chunk).ok_or(Error::Overflow)?;
            for _ in 0..chunk {
                item(self)?;
            }
            if last {
                return Ok(total);
            }
        }
    }

    /// The items of a size-constrained list or string (clause 20). Returns how many there were.
    pub fn sized(
        &mut self,
        size: Size,
        mut item: impl FnMut(&mut Self) -> Result<()>,
    ) -> Result<usize> {
        if size.extensible && self.bit()? {
            return self.counted(item);
        }
        let n = match size.max {
            Some(max) if max < K64 => self.constrained(size.min as i64, max as i64)? as usize,
            _ => {
                let n = self.counted(item)?;
                return if size.contains(n as u64) {
                    Ok(n)
                } else {
                    Err(Error::Size)
                };
            }
        };
        for _ in 0..n {
            item(self)?;
        }
        Ok(n)
    }

    /// An `OCTET STRING` (clause 17).
    pub fn octet_string(&mut self, size: Size) -> Result<Vec<u8>> {
        let mut out = Vec::new();
        self.sized(size, |r| {
            out.push(r.bits(8)? as u8);
            Ok(())
        })?;
        Ok(out)
    }

    /// A `BIT STRING` (clause 16).
    pub fn bit_string(&mut self, size: Size) -> Result<BitString> {
        let mut bytes = Vec::new();
        let mut len = 0usize;
        self.sized(size, |r| {
            if len.is_multiple_of(8) {
                bytes.push(0);
            }
            if r.bit()?
                && let Some(last) = bytes.last_mut()
            {
                *last |= 0x80 >> (len % 8);
            }
            len += 1;
            Ok(())
        })?;
        BitString::new(bytes, len)
    }

    /// A known-multiplier character string (30.5).
    pub fn string(&mut self, size: Size, alphabet: Alphabet<'_>) -> Result<String> {
        let mut out = String::new();
        // an alphabet of one character takes no bits: the size alone must not decide how much is allocated
        let mut limit = self.remaining().max(K64 as usize);
        self.sized(size, |r| {
            limit = limit.checked_sub(1).ok_or(Error::Overflow)?;
            let v = r.bits(alphabet.bits())?;
            out.push(char::from(alphabet.character(v)?));
            Ok(())
        })?;
        Ok(out)
    }

    /// The index of a `CHOICE` alternative or `ENUMERATED` value (clauses 14 and 23).
    pub fn index(&mut self, root_count: u64, extensible: bool) -> Result<Index> {
        if extensible && self.bit()? {
            return Ok(Index::Extension(self.normally_small()?));
        }
        let span = root_count.checked_sub(1).ok_or(Error::OutOfRange)?;
        let i = self.bits(width(span))?;
        if i > span {
            return Err(Error::OutOfRange);
        }
        Ok(Index::Root(i))
    }

    /// The presence bit map of the extension additions of a `SEQUENCE` (19.7, 19.8). It may be longer than the number of
    /// additions this version knows.
    pub fn extension_bitmap(&mut self) -> Result<Vec<bool>> {
        let mut present = Vec::new();
        if self.bit()? {
            self.counted(|r| {
                present.push(r.bit()?);
                Ok(())
            })?;
        } else {
            for _ in 0..=self.bits(6)? {
                present.push(self.bit()?);
            }
        }
        Ok(present)
    }

    /// The octets of an open type (11.2), to keep or to decode with [`Reader::open_type`].
    pub fn open_type_octets(&mut self) -> Result<Vec<u8>> {
        let data = self.octet_string(Size::ANY)?;
        if data.is_empty() {
            return Err(Error::BadLength);
        }
        Ok(data)
    }

    /// Decode an open type: `value` must consume all of it but the padding.
    pub fn open_type<T>(&mut self, value: impl FnOnce(&mut Reader<'_>) -> Result<T>) -> Result<T> {
        let data = self.open_type_octets()?;
        let mut inner = Reader::new(&data);
        inner.path = std::mem::take(&mut self.path);
        inner.unknown = std::mem::take(&mut self.unknown);
        let result = value(&mut inner);
        self.path = std::mem::take(&mut inner.path);
        self.unknown = std::mem::take(&mut inner.unknown);
        let v = result?;
        inner.finish()?;
        Ok(v)
    }
}
