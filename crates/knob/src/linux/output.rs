//! Runs knob actions through two virtual devices: a keyboard (keys, media,
//! volume, brightness) and a wheel-only mouse (scrolling).

use crate::action::{KnobAction, MediaKey};
use crate::hub::{EV_KEY, EV_REL, KEY_MUTE, KEY_VOLUMEDOWN, KEY_VOLUMEUP};
use crate::keys::{char_key, combo, KEY_LEFTCTRL, KEY_LEFTSHIFT};
use crate::rules::KnobEvent;
use crate::runner::Output;
use crate::system::{current_desktop, system_command, Desktop, SysAction};
use evdev::uinput::VirtualDevice;
use evdev::{AttributeSet, InputEvent, KeyCode, RelativeAxisCode};
use std::io;

const KEY_EQUAL: u16 = 13;
const KEY_MINUS: u16 = 12;
const KEY_BRIGHTNESSDOWN: u16 = 224;
const KEY_BRIGHTNESSUP: u16 = 225;
const KEY_NEXTSONG: u16 = 163;
const KEY_PLAYPAUSE: u16 = 164;
const KEY_PREVIOUSSONG: u16 = 165;
const KEY_STOPCD: u16 = 166;
const BTN_LEFT: u16 = 0x110;
const BTN_RIGHT: u16 = 0x111;

pub struct UinputOutput {
    keys: VirtualDevice,
    wheel: VirtualDevice,
    desktop: Desktop,
}

impl UinputOutput {
    pub fn new() -> io::Result<Self> {
        let mut k = AttributeSet::<KeyCode>::new();
        for c in 1..=255u16 {
            k.insert(KeyCode(c));
        }
        let keys = VirtualDevice::builder()?.name("Keyknob actions").with_keys(&k)?.build()?;

        let mut b = AttributeSet::<KeyCode>::new();
        b.insert(KeyCode(BTN_LEFT));
        b.insert(KeyCode(BTN_RIGHT));
        let mut r = AttributeSet::<RelativeAxisCode>::new();
        for a in [
            RelativeAxisCode::REL_X,
            RelativeAxisCode::REL_Y,
            RelativeAxisCode::REL_WHEEL,
            RelativeAxisCode::REL_HWHEEL,
            RelativeAxisCode::REL_WHEEL_HI_RES,
            RelativeAxisCode::REL_HWHEEL_HI_RES,
        ] {
            r.insert(a);
        }
        let wheel = VirtualDevice::builder()?.name("Keyknob actions wheel").with_keys(&b)?.with_relative_axes(&r)?.build()?;
        Ok(UinputOutput { keys, wheel, desktop: current_desktop() })
    }

    fn key(&mut self, code: u16, value: i32) {
        let _ = self.keys.emit(&[InputEvent::new(EV_KEY, code, value)]);
    }

    fn tap(&mut self, code: u16, times: u32) {
        for _ in 0..times {
            self.key(code, 1);
            self.key(code, 0);
        }
    }

    fn chord(&mut self, codes: &[u16]) {
        for &c in codes {
            self.key(c, 1);
        }
        for &c in codes.iter().rev() {
            self.key(c, 0);
        }
    }

    /// Asks the desktop to do `a` (works with modifiers held); falls back to the key.
    fn system(&mut self, a: SysAction, key: u16, times: u32) {
        for _ in 0..times {
            let ok = system_command(self.desktop, a)
                .and_then(|cmd| std::process::Command::new(&cmd[0]).args(&cmd[1..]).status().ok())
                .is_some_and(|s| s.success());
            if !ok {
                self.tap(key, 1);
            }
        }
    }

    fn scroll(&mut self, dx: i32, dy: i32) {
        let mut ev = Vec::new();
        if dy != 0 {
            ev.push(InputEvent::new(EV_REL, RelativeAxisCode::REL_WHEEL.0, dy));
            ev.push(InputEvent::new(EV_REL, RelativeAxisCode::REL_WHEEL_HI_RES.0, dy * 120));
        }
        if dx != 0 {
            ev.push(InputEvent::new(EV_REL, RelativeAxisCode::REL_HWHEEL.0, dx));
            ev.push(InputEvent::new(EV_REL, RelativeAxisCode::REL_HWHEEL_HI_RES.0, dx * 120));
        }
        let _ = self.wheel.emit(&ev);
    }
}

impl Output for UinputOutput {
    fn run(&mut self, a: &KnobAction, _ev: KnobEvent) {
        match a {
            // Spaces and the app switcher are macOS-only for now
            KnobAction::Native | KnobAction::Nothing | KnobAction::Space { .. } | KnobAction::Apps { .. } => {}
            KnobAction::Volume(n) => {
                let (a, k) = if *n > 0 { (SysAction::VolumeUp, KEY_VOLUMEUP) } else { (SysAction::VolumeDown, KEY_VOLUMEDOWN) };
                self.system(a, k, n.unsigned_abs() as u32)
            }
            KnobAction::Mute => self.system(SysAction::Mute, KEY_MUTE, 1),
            KnobAction::Brightness(n) => {
                let (a, k) =
                    if *n > 0 { (SysAction::BrightnessUp, KEY_BRIGHTNESSUP) } else { (SysAction::BrightnessDown, KEY_BRIGHTNESSDOWN) };
                self.system(a, k, n.unsigned_abs() as u32)
            }
            KnobAction::Media(m) => self.tap(
                match m {
                    MediaKey::PlayPause => KEY_PLAYPAUSE,
                    MediaKey::Next => KEY_NEXTSONG,
                    MediaKey::Previous => KEY_PREVIOUSSONG,
                    MediaKey::Stop => KEY_STOPCD,
                },
                1,
            ),
            KnobAction::Zoom(n) => self.chord(&[KEY_LEFTCTRL, if *n > 0 { KEY_EQUAL } else { KEY_MINUS }]),
            KnobAction::Scroll { dx, dy } => self.scroll(*dx, *dy),
            KnobAction::Keys(spec) => {
                if let Ok(codes) = combo(spec) {
                    self.chord(&codes);
                }
            }
            KnobAction::Text(t) => {
                for c in t.chars() {
                    if let Some((code, shift)) = char_key(c) {
                        if shift {
                            self.chord(&[KEY_LEFTSHIFT, code]);
                        } else {
                            self.tap(code, 1);
                        }
                    }
                }
            }
            KnobAction::Run(cmd) => {
                let _ = std::process::Command::new("sh").arg("-c").arg(cmd).spawn();
            }
        }
    }
}
