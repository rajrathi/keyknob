use keyknob_knob::keys::{char_key, combo, hid_to_linux};
use keyknob_knob::system::{desktop_from, system_command, Desktop, SysAction};

#[test]
fn hid_usages_map_to_linux_codes() {
    assert_eq!(hid_to_linux(0x04), Some(30)); // a
    assert_eq!(hid_to_linux(0x2b), Some(15)); // tab
    assert_eq!(hid_to_linux(0x44), Some(87)); // F11
    assert_eq!(hid_to_linux(0x68), Some(183)); // F13
    assert_eq!(hid_to_linux(0x52), Some(103)); // up
    assert_eq!(hid_to_linux(0xe3), Some(125)); // left meta
    assert_eq!(hid_to_linux(0x01), None);
}

#[test]
fn combos_press_modifiers_first() {
    assert_eq!(combo("ctrl+tab").unwrap(), vec![29, 15]);
    assert_eq!(combo("ctrl+shift+tab").unwrap(), vec![29, 42, 15]);
    assert_eq!(combo("win+e").unwrap(), vec![125, 18]);
    assert_eq!(combo("f15").unwrap(), vec![185]);
    assert!(combo("nope").is_err());
}

#[test]
fn text_characters_map_with_shift() {
    assert_eq!(char_key('a'), Some((30, false)));
    assert_eq!(char_key('A'), Some((30, true)));
    assert_eq!(char_key('1'), Some((2, false)));
    assert_eq!(char_key('!'), Some((2, true)));
    assert_eq!(char_key(' '), Some((57, false)));
    assert_eq!(char_key('\n'), Some((28, false)));
    assert_eq!(char_key('é'), None);
}

#[test]
fn desktop_detection() {
    assert_eq!(desktop_from(Some("COSMIC")), Desktop::Cosmic);
    assert_eq!(desktop_from(Some("pop:COSMIC")), Desktop::Cosmic);
    assert_eq!(desktop_from(Some("GNOME")), Desktop::Other);
    assert_eq!(desktop_from(None), Desktop::Other);
}

#[test]
fn system_commands_per_desktop() {
    let cosmic_up = system_command(Desktop::Cosmic, SysAction::VolumeUp).unwrap();
    assert_eq!(cosmic_up[0], "busctl");
    assert!(cosmic_up.contains(&"VolumeUp".to_string()));
    assert!(system_command(Desktop::Cosmic, SysAction::BrightnessDown).unwrap().contains(&"DecreaseDisplayBrightness".to_string()));
    assert_eq!(
        system_command(Desktop::Other, SysAction::VolumeDown).unwrap(),
        ["wpctl", "set-volume", "@DEFAULT_AUDIO_SINK@", "5%-"]
    );
    assert_eq!(system_command(Desktop::Other, SysAction::Mute).unwrap(), ["wpctl", "set-mute", "@DEFAULT_AUDIO_SINK@", "toggle"]);
    assert_eq!(system_command(Desktop::Cosmic, SysAction::Mute).unwrap(), ["wpctl", "set-mute", "@DEFAULT_AUDIO_SINK@", "toggle"]);
    assert!(system_command(Desktop::Other, SysAction::BrightnessUp).is_none(), "no portable brightness command: use the key");
}
