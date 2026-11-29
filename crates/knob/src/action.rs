//! What one knob detent or press does.

use keyknob_core::action::Action as KeyAction;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MediaKey {
    PlayPause,
    Next,
    Previous,
    Stop,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum KnobAction {
    /// Let the keyboard's own event through (volume / mute).
    Native,
    Volume(i8),
    Mute,
    /// Lines; +dy = up, +dx = right.
    Scroll { dx: i32, dy: i32 },
    /// +1 in, -1 out.
    Zoom(i8),
    Brightness(i8),
    Media(MediaKey),
    /// A core key spec without the `key:` prefix, e.g. `ctrl+tab`.
    Keys(String),
    Text(String),
    Run(String),
    Nothing,
    /// One Space left / right (macOS ⌃← / ⌃→).
    Space { right: bool },
    /// One step in the app switcher (macOS ⌘Tab / ⌘⇧Tab).
    Apps { next: bool },
}

fn signed_step(s: &str, what: &str) -> Result<i8, String> {
    let bad = || format!("{what} needs +N or -N with N from 1 to 10, got `{s}`");
    let (sign, n) = match s.as_bytes().first() {
        Some(b'+') => (1, &s[1..]),
        Some(b'-') => (-1, &s[1..]),
        _ => return Err(bad()),
    };
    let n: i8 = n.parse().map_err(|_| bad())?;
    if !(1..=10).contains(&n) {
        return Err(bad());
    }
    Ok(sign * n)
}

impl KnobAction {
    pub fn parse(spec: &str) -> Result<KnobAction, String> {
        let s = spec.trim();
        let (kind, arg) = s.split_once(':').unwrap_or((s, ""));
        let kind = kind.to_ascii_lowercase();
        let need_arg = |what: &str| -> Result<String, String> {
            if arg.trim().is_empty() {
                Err(format!("`{what}:` needs something after the colon"))
            } else {
                Ok(arg.to_string())
            }
        };
        Ok(match kind.as_str() {
            "native" => KnobAction::Native,
            "mute" => KnobAction::Mute,
            "nothing" => KnobAction::Nothing,
            "volume" => KnobAction::Volume(signed_step(arg, "volume")?),
            "brightness" => KnobAction::Brightness(signed_step(arg, "brightness")?),
            "scroll" => {
                let (dir, n) = arg.split_once(':').unwrap_or((arg, "1"));
                let n: i32 = n
                    .parse()
                    .ok()
                    .filter(|n| (1..=20).contains(n))
                    .ok_or_else(|| format!("scroll amount must be 1 to 20 lines, got `{n}`"))?;
                match dir {
                    "up" => KnobAction::Scroll { dx: 0, dy: n },
                    "down" => KnobAction::Scroll { dx: 0, dy: -n },
                    "left" => KnobAction::Scroll { dx: -n, dy: 0 },
                    "right" => KnobAction::Scroll { dx: n, dy: 0 },
                    d => return Err(format!("scroll direction must be up, down, left or right, got `{d}`")),
                }
            }
            "zoom" => match arg {
                "in" => KnobAction::Zoom(1),
                "out" => KnobAction::Zoom(-1),
                a => return Err(format!("zoom must be in or out, got `{a}`")),
            },
            "media" => KnobAction::Media(match arg {
                "play" => MediaKey::PlayPause,
                "next" => MediaKey::Next,
                "prev" => MediaKey::Previous,
                "stop" => MediaKey::Stop,
                a => return Err(format!("media must be play, next, prev or stop, got `{a}`")),
            }),
            "keys" => {
                let k = need_arg("keys")?;
                KeyAction::parse(&format!("key:{k}")).map_err(|e| e.to_string())?;
                KnobAction::Keys(k)
            }
            "space" => match arg {
                "left" => KnobAction::Space { right: false },
                "right" => KnobAction::Space { right: true },
                a => return Err(format!("space must be left or right, got `{a}`")),
            },
            "apps" => match arg {
                "next" => KnobAction::Apps { next: true },
                "prev" => KnobAction::Apps { next: false },
                a => return Err(format!("apps must be next or prev, got `{a}`")),
            },
            "text" => KnobAction::Text(need_arg("text")?),
            "run" => KnobAction::Run(need_arg("run")?),
            "" => return Err("empty knob action".into()),
            k => return Err(format!("unknown knob action `{k}`")),
        })
    }

    pub fn to_spec(&self) -> String {
        let step = |n: i8| if n > 0 { format!("+{n}") } else { n.to_string() };
        match self {
            KnobAction::Native => "native".into(),
            KnobAction::Volume(n) => format!("volume:{}", step(*n)),
            KnobAction::Mute => "mute".into(),
            KnobAction::Scroll { dx, dy } => match (*dx, *dy) {
                (0, y) if y > 0 => format!("scroll:up:{y}"),
                (0, y) => format!("scroll:down:{}", -y),
                (x, _) if x > 0 => format!("scroll:right:{x}"),
                (x, _) => format!("scroll:left:{}", -x),
            },
            KnobAction::Zoom(n) => if *n > 0 { "zoom:in" } else { "zoom:out" }.into(),
            KnobAction::Brightness(n) => format!("brightness:{}", step(*n)),
            KnobAction::Media(m) => format!(
                "media:{}",
                match m {
                    MediaKey::PlayPause => "play",
                    MediaKey::Next => "next",
                    MediaKey::Previous => "prev",
                    MediaKey::Stop => "stop",
                }
            ),
            KnobAction::Keys(k) => format!("keys:{k}"),
            KnobAction::Text(t) => format!("text:{t}"),
            KnobAction::Run(c) => format!("run:{c}"),
            KnobAction::Nothing => "nothing".into(),
            KnobAction::Space { right } => if *right { "space:right" } else { "space:left" }.into(),
            KnobAction::Apps { next } => if *next { "apps:next" } else { "apps:prev" }.into(),
        }
    }

    pub fn describe(&self) -> String {
        let step = |n: i8| if n > 0 { format!("+{n}") } else { n.to_string() };
        let lines = |n: i32| if n.abs() == 1 { String::new() } else { format!(" ×{}", n.abs()) };
        match self {
            KnobAction::Native => "Normal (volume / mute)".into(),
            KnobAction::Volume(n) => format!("Volume {}", step(*n)),
            KnobAction::Mute => "Mute".into(),
            KnobAction::Scroll { dx, dy } => match (*dx, *dy) {
                (0, y) if y > 0 => format!("Scroll up{}", lines(y)),
                (0, y) => format!("Scroll down{}", lines(y)),
                (x, _) if x > 0 => format!("Scroll right{}", lines(x)),
                (x, _) => format!("Scroll left{}", lines(x)),
            },
            KnobAction::Zoom(n) => if *n > 0 { "Zoom in" } else { "Zoom out" }.into(),
            KnobAction::Brightness(n) => format!("Brightness {}", step(*n)),
            KnobAction::Media(m) => match m {
                MediaKey::PlayPause => "Play/Pause",
                MediaKey::Next => "Next track",
                MediaKey::Previous => "Previous track",
                MediaKey::Stop => "Stop",
            }
            .into(),
            KnobAction::Keys(k) => KeyAction::parse(&format!("key:{k}"))
                .map(|a| a.describe())
                .unwrap_or_else(|_| k.clone()),
            KnobAction::Text(t) => format!("Type “{t}”"),
            KnobAction::Run(c) => format!("Run `{c}`"),
            KnobAction::Nothing => "Nothing".into(),
            KnobAction::Space { right } => if *right { "Space right" } else { "Space left" }.into(),
            KnobAction::Apps { next } => if *next { "Next app" } else { "Previous app" }.into(),
        }
    }
}

impl serde::Serialize for KnobAction {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.to_spec())
    }
}

impl<'de> serde::Deserialize<'de> for KnobAction {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        KnobAction::parse(&s).map_err(serde::de::Error::custom)
    }
}
