use keyknob_core::macros::*;

fn step(kind: StepKind, code: u8, down: bool, delay_ms: u32) -> MacroStep {
    MacroStep { kind, code, down, delay_ms }
}

#[test]
fn bank_layout_is_byte_exact() {
    let a = Macro { name: "A".into(), steps: vec![step(StepKind::Key, 0x04, true, 10), step(StepKind::Key, 0x04, false, 0)] };
    let b = Macro { name: "Hi".into(), steps: vec![step(StepKind::Modifier, 0xe1, true, 0x12345)] };
    let bank = encode_bank(&[a, b]).unwrap();
    // table: 2 entries × 4 bytes; record A at 8, len 1+2+8 = 11; record B at 19, len 1+4+4 = 9
    assert_eq!(&bank[..8], &[8, 0, 11, 0, 19, 0, 9, 0]);
    assert_eq!(&bank[8..19], &[2, b'A', 0, 0x80, 0, 10, 0x04, 0x00, 0, 0, 0x04]);
    assert_eq!(&bank[19..28], &[4, b'H', 0, b'i', 0, 0x80 | 0x10 | 0x01, 0x23, 0x45, 0xe1]);
    assert_eq!(bank.len(), 28);
}

#[test]
fn round_trip() {
    let ms = vec![
        Macro::from_text("greet", "Hi!", 15),
        Macro { name: "click".into(), steps: vec![step(StepKind::Mouse, 1, true, 30), step(StepKind::Mouse, 1, false, 0)] },
    ];
    let back = parse_bank(&encode_bank(&ms).unwrap());
    assert_eq!(back, ms);
}

#[test]
fn empty_bank_is_four_zero_bytes_and_parses_empty() {
    assert_eq!(encode_bank(&[]).unwrap(), vec![0, 0, 0, 0]);
    assert!(parse_bank(&[0; 2048]).is_empty());
}

#[test]
fn bank_too_large_is_refused() {
    let long = Macro { name: "x".into(), steps: vec![step(StepKind::Key, 4, true, 0); 3000] };
    let e = encode_bank(&[long]).unwrap_err().to_string();
    assert!(e.contains("10240"), "{e}");
}

#[test]
fn names_are_trimmed_without_splitting_surrogates() {
    let m = Macro { name: "😀".repeat(20), steps: vec![] };
    let back = parse_bank(&encode_bank(&[m]).unwrap());
    assert_eq!(back[0].name, "😀".repeat(15)); // 30 UTF-16 units
    let m = Macro { name: format!("{}😀", "a".repeat(29)), steps: vec![] };
    assert_eq!(parse_bank(&encode_bank(&[m]).unwrap())[0].name, "a".repeat(29));
    let m = Macro { name: String::new(), steps: vec![step(StepKind::Key, 4, true, 0)] };
    assert_eq!(parse_bank(&encode_bank(&[m]).unwrap())[0].name, "");
}

#[test]
fn garbled_bank_parses_as_far_as_valid() {
    let ok = encode_bank(&[Macro::from_text("a", "a", 0)]).unwrap();
    let mut bad = vec![0u8; 64];
    bad[..4].copy_from_slice(&[200, 0, 50, 0]); // points past the end
    assert!(parse_bank(&bad).is_empty());
    let mut tail_garbage = ok.clone();
    tail_garbage.extend([0xff; 32]);
    assert_eq!(parse_bank(&tail_garbage).len(), 1);
}

#[test]
fn text_becomes_key_steps_with_shift() {
    let m = Macro::from_text("t", "aB", 5);
    let codes: Vec<(StepKind, u8, bool)> = m.steps.iter().map(|s| (s.kind, s.code, s.down)).collect();
    assert_eq!(
        codes,
        vec![
            (StepKind::Key, 0x04, true),
            (StepKind::Key, 0x04, false),
            (StepKind::Modifier, 0xe1, true),
            (StepKind::Key, 0x05, true),
            (StepKind::Key, 0x05, false),
            (StepKind::Modifier, 0xe1, false),
        ]
    );
    assert!(m.steps.iter().all(|s| s.delay_ms == 5));
    assert_eq!(m.byte_len(), 1 + 2 + 6 * 4);
}
