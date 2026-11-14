//! Volume/brightness by asking the desktop directly. Needed while a modifier
//! is held: desktops bind the bare volume keys only (COSMIC: `modifiers: []`),
//! so Shift+VolumeUp does nothing.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Desktop {
    Cosmic,
    Other,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SysAction {
    VolumeUp,
    VolumeDown,
    Mute,
    BrightnessUp,
    BrightnessDown,
}

/// From `XDG_CURRENT_DESKTOP` (may be a `:`-separated list).
pub fn desktop_from(xdg_current_desktop: Option<&str>) -> Desktop {
    match xdg_current_desktop {
        Some(d) if d.split(':').any(|p| p.eq_ignore_ascii_case("cosmic")) => Desktop::Cosmic,
        _ => Desktop::Other,
    }
}

pub fn current_desktop() -> Desktop {
    desktop_from(std::env::var("XDG_CURRENT_DESKTOP").ok().as_deref())
}

fn cosmic_daemon(method: &str) -> Vec<String> {
    [
        "busctl",
        "--user",
        "call",
        "com.system76.CosmicSettingsDaemon",
        "/com/system76/CosmicSettingsDaemon",
        "com.system76.CosmicSettingsDaemon",
        method,
    ]
    .map(String::from)
    .to_vec()
}

fn words(w: &[&str]) -> Vec<String> {
    w.iter().map(|s| s.to_string()).collect()
}

/// The command that does `a`, or `None` when the key itself is the best we have.
pub fn system_command(d: Desktop, a: SysAction) -> Option<Vec<String>> {
    Some(match (d, a) {
        // the same commands COSMIC's own shortcuts run (shows its pop-up)
        (Desktop::Cosmic, SysAction::VolumeUp) => cosmic_daemon("VolumeUp"),
        (Desktop::Cosmic, SysAction::VolumeDown) => cosmic_daemon("VolumeDown"),
        (Desktop::Cosmic, SysAction::BrightnessUp) => cosmic_daemon("IncreaseDisplayBrightness"),
        (Desktop::Cosmic, SysAction::BrightnessDown) => cosmic_daemon("DecreaseDisplayBrightness"),
        (_, SysAction::Mute) => words(&["wpctl", "set-mute", "@DEFAULT_AUDIO_SINK@", "toggle"]),
        (Desktop::Other, SysAction::VolumeUp) => words(&["wpctl", "set-volume", "-l", "1.0", "@DEFAULT_AUDIO_SINK@", "5%+"]),
        (Desktop::Other, SysAction::VolumeDown) => words(&["wpctl", "set-volume", "@DEFAULT_AUDIO_SINK@", "5%-"]),
        (Desktop::Other, SysAction::BrightnessUp | SysAction::BrightnessDown) => return None,
    })
}
