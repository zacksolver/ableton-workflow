use soundcraft_midi::scale::{Scale, ScaleKind, parse_root, root_name};

/// A typo in the interval table would highlight the wrong keys in the piano roll.
#[test]
fn every_kind_starts_at_the_root_and_ascends_inside_an_octave() {
    for kind in ScaleKind::all() {
        let iv = kind.intervals();
        assert_eq!(iv.first(), Some(&0), "{}", kind.id());
        assert!(iv.windows(2).all(|w| w[0] < w[1]), "{}", kind.id());
        assert!(iv.iter().all(|&i| i < 12), "{}", kind.id());
        assert_eq!(ScaleKind::parse(kind.id()), Some(kind), "ids are unique and parse back");
    }
}

#[test]
fn e_minor_holds_its_seven_notes_and_nothing_else() {
    let em = Scale::new(parse_root("E").unwrap(), ScaleKind::parse("natural minor").unwrap());
    let names: Vec<&str> = (60..72).filter(|&p| em.contains(p)).map(root_name).collect();
    assert_eq!(names, ["C", "D", "E", "F♯", "G", "A", "B"]);
    assert!(!em.contains(65), "F is outside E minor");
    assert!(em.is_root(40) && em.is_root(76));
    assert_eq!(em.snap(65), 64, "F snaps down to E on a tie");
}

#[test]
fn roots_parse_in_sharp_flat_and_number_forms() {
    assert_eq!(parse_root("Eb"), parse_root("d#"));
    assert_eq!(parse_root("E♭"), Some(3));
    assert_eq!(parse_root("Cb"), Some(11));
    assert_eq!(parse_root("7"), Some(7));
    assert_eq!(parse_root("H"), None);
    assert_eq!(parse_root("12"), None);
}
