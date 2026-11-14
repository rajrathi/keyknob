use keyknob_core::layer::{Layer, END_MARKER};
use keyknob_core::led::LedBlock;
use keyknob_core::report::format_probe;

fn layer(i: u8, slots: &[(usize, [u8; 4])]) -> Layer {
    let mut b = vec![0u8; 512];
    b[0..4].copy_from_slice(&[0, 0, 0, 0x29]);
    for (s, v) in slots {
        b[s * 4..s * 4 + 4].copy_from_slice(v);
    }
    b[508..512].copy_from_slice(&END_MARKER);
    Layer::parse(i, &b).unwrap()
}

#[test]
fn probe_report_lists_slots_knob_and_modifiers() {
    let l0 = layer(0, &[(120, [2, 0, 0, 0xe9]), (121, [2, 0, 0, 0xea]), (30, [0, 0, 0, 0xe2]), (31, [0, 0x08, 0, 0])]);
    let l1 = layer(1, &[(122, [2, 0, 0, 0xe2]), (9, [0x42, 1, 2, 3])]);
    let mut led = [0u8; 128];
    led[126] = 0x5a;
    led[127] = 0xa5;
    led[0x0a] = 3;
    led[0x18] = 2;
    let led = LedBlock::parse(&led).unwrap();
    let r = format_probe(&[Some(l0), Some(l1), None, None], Some(&led));

    assert!(r.contains("L0 slot 0: 00000029 Esc"), "{r}");
    assert!(r.contains("L0 slot 120: 020000e9 Volume Up"));
    assert!(!r.contains("L0 slot 5:"), "disabled slots are omitted");
    assert!(r.contains("Layer 2: could not be read"));
    // knob candidates across layers
    let knob = r.split("Knob candidates").nth(1).unwrap();
    assert!(knob.contains("L0 slot 120 Volume Up"));
    assert!(knob.contains("L0 slot 121 Volume Down"));
    assert!(knob.contains("L1 slot 122 Mute"));
    // modifier encodings on layer 0
    let mods = r.split("Modifier keys").nth(1).unwrap();
    assert!(mods.contains("L0 slot 30: 000000e2 Left Alt"));
    assert!(mods.contains("L0 slot 31: 00080000 Win"));
    assert!(r.contains("Unknown codes"));
    assert!(r.contains("L1 slot 9: 42010203"));
    assert!(r.contains("effect 3, sleep code 2, firmware-mode flag 0"));
}
