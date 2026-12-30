//! Encodings worked by hand from the clauses of Rec. ITU-T X.691 (02/2021), boundaries, and hostile input.

use uper::{Alphabet, BitString, Error, Index, Reader, Result, Size, Writer};

fn unconstrained(v: i64) -> String {
    bits(|w| {
        w.unconstrained(v);
        Ok(())
    })
}

fn normally_small(v: u64) -> String {
    bits(|w| {
        w.normally_small(v);
        Ok(())
    })
}

/// The bits written by `f`, as a string of `0` and `1`.
fn bits(f: impl FnOnce(&mut Writer) -> Result<()>) -> String {
    let mut w = Writer::new();
    f(&mut w).unwrap();
    let n = w.bit_len();
    let out = w.finish();
    (0..n)
        .map(|i| {
            if out[i / 8] & (0x80 >> (i % 8)) != 0 {
                '1'
            } else {
                '0'
            }
        })
        .collect()
}

#[test]
fn constrained_numbers_take_the_bits_of_their_range() {
    // 11.5.4, 11.5.6
    assert_eq!(bits(|w| w.constrained(5, 5, 5)), "");
    assert_eq!(bits(|w| w.constrained(1, 0, 1)), "1");
    assert_eq!(bits(|w| w.constrained(2, 0, 4)), "010");
    assert_eq!(bits(|w| w.constrained(-90, -90, 90)), "00000000");
    assert_eq!(bits(|w| w.constrained(256, 0, 256)), "100000000");
}

#[test]
fn whole_numbers_of_any_size() -> Result<()> {
    assert_eq!(unconstrained(0), "0000000100000000");
    assert_eq!(unconstrained(-1), "0000000111111111");
    assert_eq!(unconstrained(128), "000000100000000010000000");
    assert_eq!(unconstrained(-129), "000000101111111101111111");
    assert_eq!(bits(|w| w.semi_constrained(128, 0)), "0000000110000000");
    for v in [i64::MIN, -32769, -256, -128, 0, 127, 255, 65536, i64::MAX] {
        let mut w = Writer::new();
        w.unconstrained(v);
        w.semi_constrained(v, i64::MIN)?;
        w.constrained(v, i64::MIN, i64::MAX)?;
        let out = w.finish();
        let mut r = Reader::new(&out);
        assert_eq!(r.unconstrained()?, v);
        assert_eq!(r.semi_constrained(i64::MIN)?, v);
        assert_eq!(r.constrained(i64::MIN, i64::MAX)?, v);
        r.finish()?;
    }
    Ok(())
}

#[test]
fn normally_small_numbers() -> Result<()> {
    assert_eq!(normally_small(63), "0111111");
    assert_eq!(
        normally_small(64),
        "1\
        00000001\
        01000000"
    );
    for v in [0, 63, 64, 255, 256, u64::MAX] {
        let mut w = Writer::new();
        w.normally_small(v);
        let out = w.finish();
        assert_eq!(Reader::new(&out).normally_small()?, v);
    }
    Ok(())
}

#[test]
fn length_determinants_and_fragments() -> Result<()> {
    // 11.9.3.6 to 11.9.3.8: the octets before the contents, and after the last full fragment
    for (n, head, tail_at, tail) in [
        (0, &[0x00][..], 1, &[][..]),
        (127, &[0x7f], 128, &[]),
        (128, &[0x80, 0x80], 130, &[]),
        (16383, &[0xbf, 0xff], 16385, &[]),
        (16384, &[0xc1], 16385, &[0x00]),
        (65536, &[0xc4], 65537, &[0x00]),
        (65536 + 16384 + 1, &[0xc4], 65537, &[0xc1]),
        (5 * 16384 + 200, &[0xc4], 65537, &[0xc1]),
    ] {
        let data: Vec<u8> = (0..n).map(|i| i as u8).collect();
        let mut w = Writer::new();
        w.octet_string(Size::ANY, &data)?;
        let out = w.finish();
        assert_eq!(&out[..head.len()], head, "{n}");
        assert_eq!(&out[tail_at..tail_at + tail.len()], tail, "{n}");
        let mut r = Reader::new(&out);
        assert_eq!(r.octet_string(Size::ANY)?, data, "{n}");
        r.finish()?;
    }
    Ok(())
}

#[test]
fn sizes() -> Result<()> {
    // fixed: no length (17.6, 17.7); range: a constrained number; 64K or more: the general form (20.2)
    assert_eq!(
        bits(|w| w.octet_string(Size::fixed(1), &[0xa5])),
        "10100101"
    );
    assert_eq!(bits(|w| w.octet_string(Size::range(0, 3), &[])), "00");
    assert_eq!(
        bits(|w| w.octet_string(Size::range(0, 65536), &[1])),
        "0000000100000001"
    );
    // outside the root of an extensible constraint: extension bit and general length (17.3)
    assert_eq!(
        bits(|w| w.octet_string(Size::fixed(2).extensible(), &[1])),
        "10000000100000001"
    );
    let mut w = Writer::new();
    assert_eq!(w.octet_string(Size::fixed(2), &[1]), Err(Error::Size));
    Ok(())
}

#[test]
fn bit_strings_keep_their_length() -> Result<()> {
    let v = BitString::new([0b1010_0111, 0xff], 11)?;
    assert_eq!(v.as_bytes(), [0b1010_0111, 0b1110_0000]);
    for size in [Size::fixed(11), Size::range(1, 16), Size::ANY] {
        let mut w = Writer::new();
        w.bit_string(size, &v)?;
        let out = w.finish();
        assert_eq!(Reader::new(&out).bit_string(size)?, v);
    }
    let named = BitString::new([0b0100_0000], 8)?;
    assert_eq!(named.trimmed(0), BitString::new([0b0100_0000], 2)?);
    assert_eq!(named.trimmed(12), BitString::new([0b0100_0000, 0], 12)?);
    Ok(())
}

#[test]
fn choice_and_enumeration_indexes() -> Result<()> {
    assert_eq!(bits(|w| w.index(Index::Root(0), 1, false)), "");
    assert_eq!(bits(|w| w.index(Index::Root(0), 1, true)), "0");
    assert_eq!(bits(|w| w.index(Index::Root(2), 3, true)), "010");
    assert_eq!(bits(|w| w.index(Index::Extension(2), 3, true)), "10000010");
    // an index the root does not have
    assert_eq!(Reader::new(&[0xc0]).index(3, false), Err(Error::OutOfRange));
    Ok(())
}

#[test]
fn complete_encodings() {
    // 11.1.3.1: an empty value is one zero octet
    assert_eq!(Writer::new().finish(), [0]);
    assert_eq!(Reader::new(&[0]).finish(), Ok(()));
    assert_eq!(Reader::new(&[1]).finish(), Err(Error::TrailingBits));
    assert_eq!(Reader::new(&[0, 0]).finish(), Err(Error::TrailingBits));
}

#[test]
fn open_types_that_are_not_decoded_are_kept() -> Result<()> {
    let mut w = Writer::new();
    w.bit(true);
    w.open_type(|w| {
        w.bits(5, 3);
        Ok(())
    })?;
    let out = w.finish();

    let mut r = Reader::new(&out);
    assert!(r.bit()?);
    let kept = r.open_type_octets()?;
    let mut again = Writer::new();
    again.bit(true);
    again.open_type_octets(&kept)?;
    assert_eq!(again.finish(), out);
    Ok(())
}

#[test]
fn hostile_input_is_an_error() {
    let err = |data: &[u8]| Reader::new(data).octet_string(Size::ANY).unwrap_err();
    assert_eq!(err(&[]), Error::UnexpectedEnd);
    assert_eq!(err(&[5, 1]), Error::UnexpectedEnd);
    assert_eq!(err(&[0xc0]), Error::BadLength);
    assert_eq!(err(&[0xc5]), Error::BadLength);
    assert_eq!(err(&[0xc4, 0]), Error::UnexpectedEnd);
    assert_eq!(Reader::new(&[0]).unconstrained(), Err(Error::BadLength));
    assert_eq!(Reader::new(&[9]).unconstrained(), Err(Error::Overflow));
    assert_eq!(Reader::new(&[0]).open_type_octets(), Err(Error::BadLength));
    assert_eq!(
        Reader::new(&[0xff]).constrained(0, 4),
        Err(Error::OutOfRange)
    );
    assert_eq!(
        Reader::new(&[0xff]).string(Size::fixed(1), Alphabet::VISIBLE),
        Err(Error::Character)
    );
    // characters that take no bits, in a length that never ends
    let one = Alphabet::new(b"a").unwrap();
    let endless = [0xc4; 1000];
    assert_eq!(
        Reader::new(&endless).string(Size::ANY, one),
        Err(Error::Overflow)
    );
}

#[test]
fn no_input_makes_the_reader_panic() {
    let mut seed = 1u32;
    for round in 0..20_000 {
        let data: Vec<u8> = (0..round % 24)
            .map(|_| {
                seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
                (seed >> 16) as u8
            })
            .collect();
        let r = Reader::new(&data);
        let _ = r.clone().unconstrained();
        let _ = r.clone().semi_constrained(i64::MAX);
        let _ = r.clone().normally_small();
        let _ = r.clone().bit_string(Size::range(1, 100).extensible());
        let _ = r.clone().octet_string(Size::ANY);
        let _ = r.clone().extension_bitmap();
        let _ = r.clone().index(300, true);
        let _ = r.clone().string(Size::ANY, Alphabet::VISIBLE);
        let _ = r.clone().open_type(|r| r.bits(9));
        let _ = r.finish();
    }
}
