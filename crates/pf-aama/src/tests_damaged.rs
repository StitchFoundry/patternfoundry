//! Damaged and hostile files: the reader takes what it can or refuses, with finite numbers only.

use super::*;

/// A one-piece style with a sew line, a T notch, a grain line and a drill hole.
fn small() -> Style {
    let ring = |a: f64, b: f64| vec![[a, a], [b, a], [b, b], [a, b]];
    Style {
        name: "Test".into(),
        pieces: vec![Piece {
            name: "Front".into(),
            quantity: (1, 0),
            boundary: ring(0.0, 120.0),
            sew_line: ring(10.0, 110.0),
            notches: vec![Notch { at: [60.0, 0.0], angle: 90.0, depth: 6.0, width: 3.0, shape: NotchShape::T }],
            grain: Some([[60.0, 20.0], [60.0, 100.0]]),
            drills: vec![Drill { at: [40.0, 40.0], diameter: 3.0 }],
            ..Piece::default()
        }],
        ..Style::default()
    }
}

/// Every number the reader hands on is finite, and every piece has an outline.
fn assert_usable(st: &Style, what: &str) {
    assert!(st.tolerance.is_finite(), "{what}: tolerance");
    assert!(!st.pieces.is_empty(), "{what}: no pieces");
    for p in &st.pieces {
        assert!(p.boundary.len() >= 3, "{what}: outline");
        let points = p.boundary.iter().chain(&p.sew_line).chain(p.internal.iter().flatten()).chain(p.grain.iter().flatten());
        let points = points.chain(p.mirror.iter().flatten()).chain(p.notches.iter().map(|n| &n.at)).chain(p.drills.iter().map(|d| &d.at));
        assert!(points.chain([&p.text_at]).flatten().all(|v| v.is_finite()), "{what}: point");
        assert!(p.notches.iter().all(|n| [n.angle, n.depth, n.width].iter().all(|v| v.is_finite())), "{what}: notch");
        assert!(p.drills.iter().all(|d| d.diameter.is_finite()), "{what}: drill");
    }
}

#[test]
fn a_file_cut_short_at_any_line_is_refused_or_read_as_usable_pieces() {
    let file = write(&small()).unwrap();
    let ends: Vec<usize> = file.match_indices('\n').map(|(i, _)| i + 1).collect();
    assert!(read(b"").is_err());
    let mut read_some = 0;
    for end in ends {
        if let Ok(st) = read(&file.as_bytes()[..end]) {
            assert_usable(&st, &format!("cut at byte {end}"));
            read_some += 1;
        }
    }
    assert!(read_some > 0, "the whole file reads");
}

#[test]
fn a_value_replaced_with_junk_anywhere_never_gives_a_number_that_is_not_finite() {
    let file = write(&small()).unwrap();
    let lines: Vec<&str> = file.lines().collect();
    // Values are every second line.
    for at in (1..lines.len()).step_by(2) {
        for junk in ["", "nan", "inf", "-inf", "1e999", "-1", "99999999999999999999", "x,y"] {
            let mut damaged = lines.clone();
            damaged[at] = junk;
            if let Ok(st) = read(damaged.join("\n").as_bytes()) {
                assert_usable(&st, &format!("line {} = {junk:?}", at + 1));
            }
        }
    }
}

#[test]
fn a_binary_file_with_numbers_that_are_not_finite_reads_them_as_zero() {
    let string = |b: &mut Vec<u8>, code: i16, v: &str| {
        b.extend(code.to_le_bytes());
        b.extend(v.as_bytes());
        b.push(0);
    };
    let real = |b: &mut Vec<u8>, code: i16, v: f64| {
        b.extend(code.to_le_bytes());
        b.extend(v.to_le_bytes());
    };
    let mut b = b"AutoCAD Binary DXF\r\n\x1a\0".to_vec();
    string(&mut b, 0, "SECTION");
    string(&mut b, 2, "BLOCKS");
    string(&mut b, 0, "BLOCK");
    string(&mut b, 2, "P");
    string(&mut b, 0, "LWPOLYLINE");
    string(&mut b, 8, "1");
    for (x, y) in [(f64::NAN, 0.0), (10.0, f64::INFINITY), (10.0, 10.0)] {
        real(&mut b, 10, x);
        real(&mut b, 20, y);
    }
    string(&mut b, 0, "ENDBLK");
    string(&mut b, 0, "ENDSEC");
    string(&mut b, 0, "EOF");
    let st = read(&b).unwrap();
    assert_usable(&st, "binary");
    assert_eq!(st.pieces[0].boundary, vec![[0.0, 0.0], [10.0, 0.0], [10.0, 10.0]]);
}

#[test]
fn an_outline_of_fewer_than_three_points_is_refused() {
    let mut text = String::from("0\nSECTION\n2\nBLOCKS\n0\nBLOCK\n2\nP\n0\nLWPOLYLINE\n8\n1\n10\n0\n20\n0\n10\n10\n");
    // One whole point (the second has no y), and the block and section are never closed.
    assert_eq!(read(text.as_bytes()), Err(AamaError::NoPieces));
    // Two whole points, properly closed.
    text.push_str("20\n0\n0\nENDBLK\n0\nENDSEC\n0\nEOF\n");
    assert_eq!(read(text.as_bytes()), Err(AamaError::NoPieces));
}
