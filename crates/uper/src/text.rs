//! The textual form of values, through `serde`: octet strings are hex, bit strings are strings of `0` and `1`, and an
//! octet string that carries a type is that type's value when it encodes to exactly those octets.
//!
//! Generated types name these functions in their `serde` attributes.

use std::fmt;
use std::marker::PhantomData;

use serde::de::{self, Deserialize, Deserializer, MapAccess, Visitor};
use serde::ser::{Serialize, Serializer};

use crate::{BitString, Codec};

fn to_hex(octets: &[u8]) -> String {
    octets.iter().map(|o| format!("{o:02x}")).collect()
}

fn from_hex<E: de::Error>(text: &str) -> Result<Vec<u8>, E> {
    let digits: Option<Vec<u32>> = text.chars().map(|c| c.to_digit(16)).collect();
    match digits {
        Some(d) if d.len() % 2 == 0 => Ok(d.chunks(2).map(|p| (p[0] << 4 | p[1]) as u8).collect()),
        _ => Err(E::custom("expected an even number of hex digits")),
    }
}

impl Serialize for BitString {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let bits: String = (0..self.len())
            .map(|i| {
                if self.as_bytes()[i / 8] & (0x80 >> (i % 8)) == 0 {
                    '0'
                } else {
                    '1'
                }
            })
            .collect();
        s.serialize_str(&bits)
    }
}

impl<'de> Deserialize<'de> for BitString {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let text = String::deserialize(d)?;
        let mut bytes = vec![0; text.len().div_ceil(8)];
        for (i, c) in text.bytes().enumerate() {
            match c {
                b'0' => {}
                b'1' => bytes[i / 8] |= 0x80 >> (i % 8),
                _ => return Err(de::Error::custom("expected a string of 0 and 1")),
            }
        }
        BitString::new(bytes, text.len()).map_err(de::Error::custom)
    }
}

/// An `OCTET STRING`.
pub mod octets {
    use super::*;

    pub fn serialize<S: Serializer>(v: &[u8], s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&to_hex(v))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<u8>, D::Error> {
        from_hex(&String::deserialize(d)?)
    }
}

/// An `OPTIONAL` `OCTET STRING`.
pub mod optional_octets {
    use super::*;

    pub fn serialize<S: Serializer>(v: &Option<Vec<u8>>, s: S) -> Result<S::Ok, S::Error> {
        match v {
            Some(v) => octets::serialize(v, s),
            None => s.serialize_none(),
        }
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Vec<u8>>, D::Error> {
        octets::deserialize(d).map(Some)
    }
}

/// An `OPTIONAL` `NULL`, present as `null`.
pub mod optional_null {
    use super::*;

    pub fn serialize<S: Serializer>(_: &Option<()>, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_unit()
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Option<()>, D::Error> {
        <()>::deserialize(d).map(Some)
    }
}

/// An `OCTET STRING` that carries a `T`.
pub mod contained {
    use super::*;

    pub fn serialize<T, S>(v: &[u8], s: S) -> Result<S::Ok, S::Error>
    where
        T: Codec + Serialize,
        S: Serializer,
    {
        match T::from_uper(v) {
            Ok(value) if value.to_uper().as_deref() == Ok(v) => value.serialize(s),
            _ => octets::serialize(v, s),
        }
    }

    struct Content<T>(PhantomData<T>);

    impl<'de, T: Codec + Deserialize<'de>> Visitor<'de> for Content<T> {
        type Value = Vec<u8>;

        fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("an object or a hex string")
        }

        fn visit_str<E: de::Error>(self, text: &str) -> Result<Vec<u8>, E> {
            from_hex(text)
        }

        fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<Vec<u8>, A::Error> {
            T::deserialize(de::value::MapAccessDeserializer::new(map))?
                .to_uper()
                .map_err(de::Error::custom)
        }
    }

    pub fn deserialize<'de, T, D>(d: D) -> Result<Vec<u8>, D::Error>
    where
        T: Codec + Deserialize<'de>,
        D: Deserializer<'de>,
    {
        d.deserialize_any(Content::<T>(PhantomData))
    }
}

/// An `OPTIONAL` `OCTET STRING` that carries a `T`.
pub mod optional_contained {
    use super::*;

    pub fn serialize<T, S>(v: &Option<Vec<u8>>, s: S) -> Result<S::Ok, S::Error>
    where
        T: Codec + Serialize,
        S: Serializer,
    {
        match v {
            Some(v) => contained::serialize::<T, S>(v, s),
            None => s.serialize_none(),
        }
    }

    pub fn deserialize<'de, T, D>(d: D) -> Result<Option<Vec<u8>>, D::Error>
    where
        T: Codec + Deserialize<'de>,
        D: Deserializer<'de>,
    {
        contained::deserialize::<T, D>(d).map(Some)
    }
}
