//! The worked examples of Rec. ITU-T X.691 (02/2021) Annex A, UNALIGNED variant. The record types are written out by hand:
//! encoding must give the octets of the Recommendation, and decoding them must give the values back.

use uper::{Alphabet, Index, Reader, Result, Size, Writer};

fn hex(s: &str) -> Vec<u8> {
    let s: Vec<u8> = s.bytes().filter(u8::is_ascii_hexdigit).collect();
    s.chunks(2)
        .map(|c| u8::from_str_radix(std::str::from_utf8(c).unwrap(), 16).unwrap())
        .collect()
}

/// givenName, initial, familyName, title, dateOfHire of the personnel record.
type Name = [&'static str; 3];
const JOHN: Name = ["John", "P", "Smith"];
const MARY: Name = ["Mary", "T", "Smith"];
const RALPH: Name = ["Ralph", "T", "Smith"];
const SUSAN: Name = ["Susan", "B", "Jones"];
const CHILDREN: [(Name, &str); 2] = [(RALPH, "19571111"), (SUSAN, "19590717")];

/// How the three versions of the record constrain it.
struct Types<'a> {
    name: [Size; 3],
    letters: Alphabet<'a>,
    date: Size,
    digits: Alphabet<'a>,
}

impl Types<'_> {
    fn write_name(&self, w: &mut Writer, n: Name) -> Result<()> {
        (0..3).try_for_each(|i| w.string(self.name[i], self.letters, n[i]))
    }

    fn read_name(&self, r: &mut Reader<'_>, n: Name) -> Result<()> {
        for i in 0..3 {
            assert_eq!(r.string(self.name[i], self.letters)?, n[i]);
        }
        Ok(())
    }
}

/// A.1 and A.2: a `SET`, encoded in tag order as name, number, title, dateOfHire, nameOfSpouse, children.
fn record(t: &Types<'_>, expected: &str) -> Result<()> {
    let mut w = Writer::new();
    w.bit(true); // children present
    t.write_name(&mut w, JOHN)?;
    w.unconstrained(51);
    w.string(Size::ANY, Alphabet::VISIBLE, "Director")?;
    w.string(t.date, t.digits, "19710917")?;
    t.write_name(&mut w, MARY)?;
    w.sized(Size::ANY, 2, |w, i| {
        t.write_name(w, CHILDREN[i].0)?;
        w.string(t.date, t.digits, CHILDREN[i].1)
    })?;
    let out = w.finish();
    assert_eq!(out, hex(expected));

    let mut r = Reader::new(&out);
    assert!(r.bit()?);
    t.read_name(&mut r, JOHN)?;
    assert_eq!(r.unconstrained()?, 51);
    assert_eq!(r.string(Size::ANY, Alphabet::VISIBLE)?, "Director");
    assert_eq!(r.string(t.date, t.digits)?, "19710917");
    t.read_name(&mut r, MARY)?;
    let mut i = 0;
    let n = r.sized(Size::ANY, |r| {
        t.read_name(r, CHILDREN[i].0)?;
        assert_eq!(r.string(t.date, t.digits)?, CHILDREN[i].1);
        i += 1;
        Ok(())
    })?;
    assert_eq!(n, 2);
    r.finish()
}

#[test]
fn a_1_without_constraints() -> Result<()> {
    let t = Types {
        name: [Size::ANY; 3],
        letters: Alphabet::VISIBLE,
        date: Size::ANY,
        digits: Alphabet::VISIBLE,
    };
    record(
        &t,
        "824ADFA3 700D005A 7B74F4D0 02661113 4F2CB8FA 6FE410C5 CB762C1C B16E0937 0F2F2035 0169EDD3 D340102D 2C3B3868
         01A80B4F 6E9E9A02 18B96ADD 8B162C41 69F5E787 700C2059 5BF765E6 10C5CB57 2C1BB16E",
    )
}

const LETTERS: &[u8] = b"-.ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";
const DIGITS: &[u8] = b"0123456789";

#[test]
fn a_2_with_subtype_constraints() -> Result<()> {
    let t = Types {
        name: [Size::range(1, 64), Size::fixed(1), Size::range(1, 64)],
        letters: Alphabet::new(LETTERS)?,
        date: Size::fixed(8),
        digits: Alphabet::new(DIGITS)?,
    };
    record(
        &t,
        "865D51D2 888A5125 F1809984 44D3CB2E 3E9BF90C B8848B86 7396E8A8 8A5125F1 81089B93 D71AA229 4497C632 AE222222
         985CE521 885D54C1 70CAC838 B8",
    )
}

#[test]
fn a_3_with_extension_markers() -> Result<()> {
    let long = Size::range(1, 64).extensible();
    let t = Types {
        name: [long, Size::fixed(1), long],
        letters: Alphabet::new(LETTERS)?,
        date: Size::fixed(8).extensible(),
        digits: Alphabet::new(DIGITS)?,
    };
    let children = Size::fixed(2).extensible();

    let mut w = Writer::new();
    w.bit(false); // no extension additions in the record
    w.bit(true); // children present
    w.bit(false); // name: no extension additions
    t.write_name(&mut w, JOHN)?;
    w.extensible_integer(51, 0, 9999)?;
    w.string(Size::ANY, Alphabet::VISIBLE, "Director")?;
    w.string(t.date, t.digits, "19710917")?;
    w.bit(false);
    t.write_name(&mut w, MARY)?;
    w.sized(children, 2, |w, i| {
        let has_sex = i == 1;
        w.bit(has_sex); // extension additions present
        w.bit(false);
        t.write_name(w, CHILDREN[i].0)?;
        w.string(t.date, t.digits, CHILDREN[i].1)?;
        if has_sex {
            w.extension_bitmap(&[true])?;
            // female: the second of three root values
            w.open_type(|w| w.index(Index::Root(1), 3, false))?;
        }
        Ok(())
    })?;
    let out = w.finish();
    assert_eq!(
        out,
        hex(
            "40CBAA3A 5108A512 5F180330 889A7965 C7D37F20 CB8848B8 19CE5BA2 A114A24B E3011372 7AE35422 94497C61 95711118
             22985CE5 21842EAA 60B832B2 0E2E0202 80"
        )
    );

    let mut r = Reader::new(&out);
    assert!(!r.bit()?);
    assert!(r.bit()?);
    assert!(!r.bit()?);
    t.read_name(&mut r, JOHN)?;
    assert_eq!(r.extensible_integer(0, 9999)?, 51);
    assert_eq!(r.string(Size::ANY, Alphabet::VISIBLE)?, "Director");
    assert_eq!(r.string(t.date, t.digits)?, "19710917");
    assert!(!r.bit()?);
    t.read_name(&mut r, MARY)?;
    let mut i = 0;
    r.sized(children, |r| {
        let extended = r.bit()?;
        assert_eq!(extended, i == 1);
        assert!(!r.bit()?);
        t.read_name(r, CHILDREN[i].0)?;
        assert_eq!(r.string(t.date, t.digits)?, CHILDREN[i].1);
        if extended {
            assert_eq!(r.extension_bitmap()?, [true]);
            assert_eq!(r.open_type(|r| r.index(3, false))?, Index::Root(1));
        }
        i += 1;
        Ok(())
    })?;
    r.finish()
}

#[test]
fn a_4_with_extension_addition_groups() -> Result<()> {
    let numeric = Alphabet::new(b" 0123456789")?;

    let mut w = Writer::new();
    w.bit(true); // extension additions present
    w.bits(0, 2); // i and j absent
    w.constrained(253, 250, 253)?;
    w.bit(true); // b
    w.index(Index::Extension(0), 1, true)?; // c is e
    w.open_type(|w| {
        w.bit(true);
        Ok(())
    })?;
    w.extension_bitmap(&[true])?;
    w.open_type(|w| {
        w.bit(true); // h present
        w.string(Size::fixed(3), numeric, "123")?;
        w.bit(true);
        Ok(())
    })?;
    let out = w.finish();
    assert_eq!(out, hex("9E000600 040A4690"));

    let mut r = Reader::new(&out);
    assert!(r.bit()?);
    assert_eq!(r.bits(2)?, 0);
    assert_eq!(r.constrained(250, 253)?, 253);
    assert!(r.bit()?);
    assert_eq!(r.index(1, true)?, Index::Extension(0));
    assert!(r.open_type(|r| r.bit())?);
    assert_eq!(r.extension_bitmap()?, [true]);
    r.open_type(|r| {
        assert!(r.bit()?);
        assert_eq!(r.string(Size::fixed(3), numeric)?, "123");
        assert!(r.bit()?);
        Ok(())
    })?;
    r.finish()
}
