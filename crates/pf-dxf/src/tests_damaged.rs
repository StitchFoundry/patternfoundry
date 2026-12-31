//! Untrusted input: the group-code limit, files cut short and the code page of binary files.

use super::*;

fn sample() -> Vec<Tag> {
    vec![
        Tag::s(0, "SECTION"),
        Tag::s(2, "ENTITIES"),
        Tag::s(1, "Piece é"),
        Tag::f(10, -12.5),
        Tag::i(70, -3),
        Tag::i(90, 100_000),
        Tag::i(160, 1 << 40),
        Tag::new(290, Value::Bool(true)),
        Tag::new(310, Value::Hex("00FF7A".into())),
        Tag::s(0, "ENDSEC"),
        Tag::s(0, "EOF"),
    ]
}

#[test]
fn the_group_code_limit_is_exact() {
    let tags = sample();
    let n = tags.len();
    for file in [write_ascii(&tags).into_bytes(), write_binary(&tags, true)] {
        assert_eq!(parse_with_limit(&file, n).ok().map(|t| t.len()), Some(n));
        assert!(matches!(parse_with_limit(&file, n - 1), Err(DxfError::TooLarge { limit, .. }) if limit == n - 1));
    }
}

#[test]
fn every_kind_of_value_survives_both_forms() {
    let tags = sample();
    assert_eq!(parse(write_ascii(&tags).as_bytes()).unwrap(), tags);
    assert_eq!(parse(&write_binary(&tags, true)).unwrap(), tags);
    assert_eq!(parse(&write_binary(&tags, false)).unwrap(), tags);
}

#[test]
fn a_binary_file_cut_at_any_byte_is_refused_or_read_up_to_a_whole_tag() {
    let tags = sample();
    let file = write_binary(&tags, true);
    for end in 0..file.len() {
        if let Ok(read) = parse(&file[..end]) {
            // Too short for the binary sentinel, a file is read as text and can't succeed.
            assert!(end > BINARY_SENTINEL.len(), "cut at {end}");
            assert!(read.len() < tags.len(), "cut at {end}");
            assert_eq!(read[..], tags[..read.len()], "cut at {end}");
        }
    }
}

#[test]
fn an_ascii_file_cut_at_any_byte_does_not_panic() {
    let tags = sample();
    let file = write_ascii_as(&tags, true);
    for end in 0..file.len() {
        // Cutting inside `é` leaves invalid UTF-8, which is read in the fallback code page.
        if let Ok(read) = parse(&file.as_bytes()[..end]) {
            assert!(read.len() <= tags.len(), "cut at {end}");
        }
    }
}

#[test]
fn a_binary_file_header_picks_the_encoding_of_its_strings() {
    let file = |version: &str| {
        let mut b = BINARY_SENTINEL.to_vec();
        let mut push = |code: i16, s: &[u8]| {
            b.extend_from_slice(&code.to_le_bytes());
            b.extend_from_slice(s);
            b.push(0);
        };
        push(9, b"$ACADVER");
        push(1, version.as_bytes());
        push(9, b"$DWGCODEPAGE");
        push(3, b"ANSI_1251");
        push(1, "Ж".as_bytes());
        push(1, b"\xC6");
        parse(&b).unwrap()
    };
    // Before R2007 strings are in the code page: the UTF-8 bytes D0 96 are two letters.
    let old = file("AC1015");
    assert_eq!((old[4].str().as_str(), old[5].str().as_str()), ("Р–", "Ж"));
    // From R2007 they are UTF-8, and bytes that aren't fall back to Windows-1252.
    let new = file("AC1021");
    assert_eq!((new[4].str().as_str(), new[5].str().as_str()), ("Ж", "Æ"));
}
