//! Properties that hold for any input: nothing panics, and what decodes has one encoding.

use onwai_lpp_slpp::{lpp, slpp};

/// A small deterministic generator (xorshift64*).
struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
}

/// The `name` messages of the committed vectors.
fn vectors(protocol: &str, name: &str) -> Vec<Vec<u8>> {
    include_str!("../../../testdata/vectors.txt")
        .lines()
        .filter_map(|line| {
            let mut words = line.split(' ');
            if (words.next()?, words.next()?) != (protocol, name) {
                return None;
            }
            let hex = words.next()?;
            (0..hex.len() / 2)
                .map(|i| u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).ok())
                .collect()
        })
        .collect()
}

/// Random octets, and vectors with octets changed, cut or added.
fn inputs(seeds: &[Vec<u8>]) -> impl Iterator<Item = Vec<u8>> + '_ {
    let mut random = Random(0x1234_5678_9abc_def0);
    (0..20_000).map(move |n| {
        let mut data = if n % 4 == 0 {
            (0..random.below(48)).map(|_| random.next() as u8).collect()
        } else {
            seeds[random.below(seeds.len())].clone()
        };
        for _ in 0..=random.below(3) {
            let len = data.len();
            match random.below(4) {
                0 if len > 0 => data[random.below(len)] ^= 1 << random.below(8),
                1 => data.truncate(random.below(len + 1)),
                2 => data.insert(random.below(len + 1), random.next() as u8),
                _ => {}
            }
        }
        data
    })
}

macro_rules! holds {
    ($protocol:ident, $data:expr) => {
        match $protocol::decode($data) {
            Ok(message) => {
                let octets = $protocol::encode(&message).expect("what decodes encodes");
                // the input may be a form a sender does not use (X.691 16.3, 19.5); its re-encoding may not
                let again = $protocol::decode(&octets).expect("and decodes");
                assert_eq!(
                    $protocol::encode(&again).as_ref(),
                    Ok(&octets),
                    "{:02x?}",
                    $data
                );
                $protocol::check(&message).expect("and can be checked");
                assert_eq!($protocol::error_reply($data), None);
            }
            Err(_) => {
                if let Some(reply) = $protocol::error_reply($data) {
                    let octets = $protocol::encode(&reply).expect("a reply encodes");
                    assert_eq!($protocol::decode(&octets), Ok(reply), "{:02x?}", $data);
                }
            }
        }
    };
}

#[test]
fn any_lpp_input() {
    let seeds = vectors("lpp", "LPP-Message");
    for data in inputs(&seeds) {
        holds!(lpp, &data);
    }
}

#[test]
fn any_slpp_input() {
    let seeds = vectors("slpp", "SLPP-Message");
    for data in inputs(&seeds) {
        holds!(slpp, &data);
    }
}

/// The transaction of this message has an extension bit followed by a bit map with nothing in it, which a sender does not
/// produce; the reply that echoes it must not differ from what it is decoded as.
#[test]
fn an_empty_extension_bit_map_leaves_no_trace() {
    let reply = lpp::error_reply(&[0xea, 0x40, 0x00]).expect("a reply");
    let octets = lpp::encode(&reply).expect("encodes");
    assert_eq!(lpp::decode(&octets), Ok(reply));
}
