//! Random valid encodings, written from the parsed ASN.1 and not from the generated code: the generated types must decode
//! them and encode them back unchanged. The same seed gives the same encoding.

use anyhow::{Context, Result, bail};
use uper::{Alphabet, BitString, Index, Size, Writer};

use crate::family::Family;
use crate::model::{Addition, Definition, Member, Members, Range, Type};

/// Constructed types nested deeper than this leave out what is optional.
const DEPTH: u32 = 5;

/// A small deterministic random generator (xorshift64*).
#[derive(Debug, Clone)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1)
    }

    /// A number below `n` (0 if `n` is 0).
    pub fn below(&mut self, n: u64) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_f491_4f6c_dd1d) % n.max(1)
    }

    fn chance(&mut self, percent: u64) -> bool {
        self.below(100) < percent
    }
}

/// What the sample may use.
#[derive(Debug, Clone, Copy)]
pub struct Options {
    /// Also send extension additions, values and alternatives that the specification does not define.
    pub unknown: bool,
}

struct Sampler<'a> {
    family: &'a Family,
    rng: Rng,
    options: Options,
}

/// A complete encoding of a random value of the type called `name`.
pub fn sample(family: &Family, name: &str, seed: u64, options: Options) -> Result<Vec<u8>> {
    let Some(Definition::Type(ty)) = family.get(name) else {
        bail!("{name} is not a type");
    };
    let mut s = Sampler {
        family,
        rng: Rng::new(seed),
        options,
    };
    let mut w = Writer::new();
    s.value(ty, 0, &mut w)
        .with_context(|| format!("sample of {name}"))?;
    Ok(w.finish())
}

fn failed(e: uper::Error) -> anyhow::Error {
    anyhow::Error::new(e)
}

impl Sampler<'_> {
    fn size(&mut self, r: Option<&Range>, depth: u32) -> Result<(Size, usize)> {
        let (size, min, max) = match r {
            None => (Size::ANY, 0, None),
            Some(r) => {
                let (min, max) = self.family.range(r)?;
                let (min, max) = (min as u64, max as u64);
                (Size::range(min, max), min, Some(max))
            }
        };
        let room = max.map_or(3, |m| m - min);
        let extra = if depth >= DEPTH {
            0
        } else if room <= 64 && self.rng.chance(5) {
            room
        } else {
            self.rng.below(room.min(2) + 1)
        };
        Ok((size, usize::try_from(min + extra)?))
    }

    fn value(&mut self, ty: &Type, depth: u32, w: &mut Writer) -> Result<()> {
        match ty {
            Type::Reference(_) => {
                let resolved = self.family.resolve(ty)?.clone();
                self.value(&resolved, depth, w)?;
            }
            Type::Boolean => w.bit(self.rng.chance(50)),
            Type::Null => {}
            Type::Integer(None) => {
                let v = self.rng.below(u64::MAX) as i64;
                w.unconstrained(v >> self.rng.below(64));
            }
            Type::Integer(Some(r)) => {
                let (min, max) = self.family.range(r)?;
                let v = match self.rng.below(4) {
                    0 => min,
                    1 => max,
                    _ => min + self.rng.below(min.abs_diff(max).saturating_add(1)) as i64,
                };
                w.constrained(v, min, max).map_err(failed)?;
            }
            Type::Enumerated {
                root,
                extensible,
                additions,
            } => {
                let index = if *extensible && self.options.unknown && self.rng.chance(10) {
                    Index::Extension(additions.len() as u64 + self.rng.below(70))
                } else if !additions.is_empty() && self.rng.chance(30) {
                    Index::Extension(self.rng.below(additions.len() as u64))
                } else {
                    Index::Root(self.rng.below(root.len() as u64))
                };
                w.index(index, root.len() as u64, *extensible)
                    .map_err(failed)?;
            }
            Type::BitString { size, .. } => {
                let (size, n) = self.size(size.as_ref(), depth)?;
                let bytes: Vec<u8> = (0..n.div_ceil(8))
                    .map(|_| self.rng.below(256) as u8)
                    .collect();
                let mut v = BitString::new(bytes, n).map_err(failed)?;
                if let Type::BitString { named, .. } = ty
                    && !named.is_empty()
                {
                    v = v.trimmed(usize::try_from(size.min)?);
                }
                w.bit_string(size, &v).map_err(failed)?;
            }
            Type::OctetString(size) => {
                let (size, n) = self.size(size.as_ref(), depth)?;
                let v: Vec<u8> = (0..n).map(|_| self.rng.below(256) as u8).collect();
                w.octet_string(size, &v).map_err(failed)?;
            }
            Type::UtcTime => {
                let v = format!(
                    "{:02}{:02}{:02}{:02}{:02}{:02}Z",
                    self.rng.below(50),
                    1 + self.rng.below(12),
                    1 + self.rng.below(28),
                    self.rng.below(24),
                    self.rng.below(60),
                    self.rng.below(60)
                );
                w.string(Size::ANY, Alphabet::VISIBLE, &v).map_err(failed)?;
            }
            Type::VisibleString(size) => {
                let (size, n) = self.size(size.as_ref(), depth)?;
                let v: String = (0..n)
                    .map(|_| char::from(b' ' + self.rng.below(95) as u8))
                    .collect();
                w.string(size, Alphabet::VISIBLE, &v).map_err(failed)?;
            }
            Type::SequenceOf { size, element } => {
                let (size, n) = self.size(size.as_ref(), depth)?;
                let mut failure = None;
                w.sized(size, n, |w, _| {
                    if let Err(e) = self.value(element, depth + 1, w) {
                        failure.get_or_insert(e);
                    }
                    Ok(())
                })
                .map_err(failed)?;
                if let Some(e) = failure {
                    return Err(e);
                }
            }
            Type::Sequence(m) => self.sequence(m, depth, w)?,
            Type::Choice(m) => self.choice(m, depth, w)?,
        }
        Ok(())
    }

    /// The octets of the open type of a value of `ty`.
    fn open(&mut self, ty: &Type, depth: u32) -> Result<Vec<u8>> {
        let mut inner = Writer::new();
        self.value(ty, depth, &mut inner)?;
        Ok(inner.finish())
    }

    /// The open type of an extension addition; `None` for a group without any component.
    fn addition(&mut self, addition: &Addition, depth: u32) -> Result<Option<Vec<u8>>> {
        Ok(match addition {
            Addition::Single(member) => Some(self.open(&member.ty, depth)?),
            Addition::Group { members, .. } => {
                let mut inner = Writer::new();
                let present = self.components(members, depth, &mut inner)?;
                present.then(|| inner.finish())
            }
        })
    }

    fn unknown_octets(&mut self) -> Vec<u8> {
        (0..1 + self.rng.below(3))
            .map(|_| self.rng.below(256) as u8)
            .collect()
    }

    fn present(&mut self, depth: u32) -> bool {
        depth < DEPTH && self.rng.chance(if depth < 3 { 50 } else { 20 })
    }

    /// The components of a sequence, without extension parts; returns whether any is there.
    fn components(&mut self, root: &[Member], depth: u32, w: &mut Writer) -> Result<bool> {
        let present: Vec<bool> = root
            .iter()
            .map(|m| {
                let optional = m.optional || m.default.is_some();
                !optional || self.present(depth)
            })
            .collect();
        for (m, &p) in root.iter().zip(&present) {
            if m.optional || m.default.is_some() {
                w.bit(p);
            }
        }
        for (m, _) in root.iter().zip(&present).filter(|(_, p)| **p) {
            match (&m.default, &m.ty) {
                // a value equal to the default is never sent (19.5): pick another one
                (
                    Some(default),
                    Type::Enumerated {
                        root, extensible, ..
                    },
                ) => {
                    let others: Vec<u64> = (0..root.len() as u64)
                        .filter(|&i| &root[i as usize] != default)
                        .collect();
                    let i = others[self.rng.below(others.len() as u64) as usize];
                    w.index(Index::Root(i), root.len() as u64, *extensible)
                        .map_err(failed)?;
                }
                _ => self.value(&m.ty, depth + 1, w)?,
            }
        }
        Ok(present.contains(&true))
    }

    fn sequence(&mut self, m: &Members, depth: u32, w: &mut Writer) -> Result<()> {
        // the additions are written first: a group that comes out empty is absent (19.9)
        let mut known = Vec::new();
        let mut octets = Vec::new();
        for addition in &m.additions {
            let value = if self.present(depth) {
                self.addition(addition, depth + 1)?
            } else {
                None
            };
            known.push(value.is_some());
            octets.extend(value);
        }
        // additions of a "later version" follow the known ones in the bit map
        let mut unknown = Vec::new();
        if m.extensible && self.options.unknown && self.rng.chance(10) {
            unknown = (0..=self.rng.below(3))
                .map(|_| self.rng.chance(60))
                .collect();
        }
        let extended = known.contains(&true) || unknown.contains(&true);
        if m.extensible {
            w.bit(extended);
        }
        self.components(&m.root, depth, w)?;
        if !extended {
            return Ok(());
        }
        let bitmap: Vec<bool> = known.iter().chain(&unknown).copied().collect();
        w.extension_bitmap(&bitmap).map_err(failed)?;
        for value in &octets {
            w.open_type_octets(value).map_err(failed)?;
        }
        for _ in unknown.iter().filter(|p| **p) {
            let octets = self.unknown_octets();
            w.open_type_octets(&octets).map_err(failed)?;
        }
        Ok(())
    }

    fn choice(&mut self, m: &Members, depth: u32, w: &mut Writer) -> Result<()> {
        let additions: Vec<&Member> = crate::family::members(m).skip(m.root.len()).collect();
        let roots = m.root.len() as u64;
        if m.extensible && self.options.unknown && self.rng.chance(5) {
            let index = Index::Extension(additions.len() as u64 + self.rng.below(3));
            w.index(index, roots, true).map_err(failed)?;
            let octets = self.unknown_octets();
            return w.open_type_octets(&octets).map_err(failed);
        }
        if !additions.is_empty() && self.rng.chance(30) {
            let i = self.rng.below(additions.len() as u64) as usize;
            w.index(Index::Extension(i as u64), roots, true)
                .map_err(failed)?;
            let octets = self.open(&additions[i].ty, depth + 1)?;
            return w.open_type_octets(&octets).map_err(failed);
        }
        let i = self.rng.below(roots) as usize;
        w.index(Index::Root(i as u64), roots, m.extensible)
            .map_err(failed)?;
        self.value(&m.root[i].ty, depth + 1, w)
    }
}
