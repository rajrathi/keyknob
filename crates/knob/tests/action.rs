use keyknob_knob::action::{KnobAction, MediaKey};

#[test]
fn grammar_forms_parse_and_round_trip() {
    let cases = [
        ("native", KnobAction::Native),
        ("volume:+2", KnobAction::Volume(2)),
        ("volume:-1", KnobAction::Volume(-1)),
        ("mute", KnobAction::Mute),
        ("scroll:down", KnobAction::Scroll { dx: 0, dy: -1 }),
        ("scroll:up:3", KnobAction::Scroll { dx: 0, dy: 3 }),
        ("scroll:left", KnobAction::Scroll { dx: -1, dy: 0 }),
        ("scroll:right:2", KnobAction::Scroll { dx: 2, dy: 0 }),
        ("zoom:in", KnobAction::Zoom(1)),
        ("zoom:out", KnobAction::Zoom(-1)),
        ("brightness:+5", KnobAction::Brightness(5)),
        ("brightness:-1", KnobAction::Brightness(-1)),
        ("media:play", KnobAction::Media(MediaKey::PlayPause)),
        ("media:next", KnobAction::Media(MediaKey::Next)),
        ("media:prev", KnobAction::Media(MediaKey::Previous)),
        ("media:stop", KnobAction::Media(MediaKey::Stop)),
        ("keys:ctrl+tab", KnobAction::Keys("ctrl+tab".into())),
        ("text:hello world", KnobAction::Text("hello world".into())),
        ("run:notify-send hi", KnobAction::Run("notify-send hi".into())),
        ("nothing", KnobAction::Nothing),
    ];
    for (spec, want) in cases {
        let got = KnobAction::parse(spec).unwrap_or_else(|e| panic!("{spec}: {e}"));
        assert_eq!(got, want, "{spec}");
        assert_eq!(KnobAction::parse(&got.to_spec()).unwrap(), got, "round trip {spec}");
    }
}

#[test]
fn bad_specs_have_messages() {
    for bad in ["volume:+0", "volume:+11", "scroll:sideways", "keys:nope", "", "zoom:big", "media:louder", "text:", "run:", "beep"] {
        let e = KnobAction::parse(bad).unwrap_err();
        assert!(!e.is_empty(), "{bad}");
    }
}

#[test]
fn describe_reads_well() {
    assert_eq!(KnobAction::parse("scroll:down").unwrap().describe(), "Scroll down");
    assert_eq!(KnobAction::parse("volume:+2").unwrap().describe(), "Volume +2");
    assert_eq!(KnobAction::parse("keys:ctrl+tab").unwrap().describe(), "Ctrl+Tab");
    assert_eq!(KnobAction::Native.describe(), "Normal (volume / mute)");
}

#[test]
fn space_and_apps_round_trip() {
    for (spec, a, d) in [
        ("space:left", KnobAction::Space { right: false }, "Space left"),
        ("space:right", KnobAction::Space { right: true }, "Space right"),
        ("apps:prev", KnobAction::Apps { next: false }, "Previous app"),
        ("apps:next", KnobAction::Apps { next: true }, "Next app"),
    ] {
        assert_eq!(KnobAction::parse(spec).unwrap(), a);
        assert_eq!(a.to_spec(), spec);
        assert_eq!(a.describe(), d);
    }
    assert!(KnobAction::parse("space:up").is_err());
    assert!(KnobAction::parse("apps:").is_err());
}
