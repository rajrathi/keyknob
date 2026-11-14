# Keyknob Plan 3: Knob helper (Linux first)

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Turning and pressing the knob runs actions the owner picks (volume, scroll, zoom, brightness, media, tab switching, any shortcut, a command), with different actions while Shift/Ctrl/Alt is held, configured in the app and running in the background from the tray.

**Architecture:** New crate `keyknob-knob`: a pure rules engine (`rules.rs`) and action model (`action.rs`), a `Runner` that turns knob events into "pass through / swallow + run action" decisions against `trait Output`, and a Linux backend (`linux/`) using the `evdev` crate: it grabs only the keyboard's *Consumer Control* nodes (media keys, which include the knob turns), re-emits everything it doesn't swallow through a uinput clone, and listens (without grabbing) to the keyboard nodes for F15 (knob press) and modifier state. The Tauri app runs the helper on a thread, adds a Knob tab, and gets a tray icon so it keeps running with the window closed.

**Tech Stack:** Rust, `evdev` 0.13 (Linux), Tauri 2 `tray-icon` feature, existing UI stack.

**Spec:** `docs/superpowers/specs/2026-11-14-keyknob-design.md` § The knob; facts in `2026-11-14-phase0-findings.md`.

## Global Constraints

- Knob press = layer 0 slot 84 set to **F15** (`00 00 00 6a`); "Plain knob" writes `07 00 00 1d` back. Written through `Session::set_key` only.
- Knob turns = Consumer Volume Down (left) / Volume Up (right), Linux `KEY_VOLUMEDOWN` / `KEY_VOLUMEUP` on the node named `"… Consumer Control"`.
- Devices handled: `258a:010c` (cable) and `3554:fa09` (2.4G receiver); Bluetooth `3554:fa08` too if present. The helper never grabs a node that reports `KEY_A`.
- A rule whose action for a turn is the native one (`volume:+` for right, `volume:-` for left, `mute` for press when slot 84 is plain) **passes the original event through** (keeps the OS volume pop-up).
- If the helper stops or crashes, grabs are released by the kernel and the knob behaves exactly as before. The helper must never leave the consumer node grabbed without the uinput clone running.
- Fn+F11/F12 send the same codes as the turns. **Ruling (spec left it to Plan 3):** treat them as knob turns; with the default rules they behave as before. Cost if wrong: someone who maps turns to scroll gets scroll on Fn+F11/F12 too; fixable later by remapping them on the board.
- Per-app rules are **out of scope here** (Plan 3b: COSMIC/Wayland, X11, Windows, macOS focus detection). Rules carry an `app` field now (`"*"` only) so configs stay compatible.
- Config file: `<config_dir>/keyknob/knob.json`, versioned (`"format": 1`). Missing/corrupt file → defaults (all native) and a warning in the UI; never crash.
- udev (owner installs once): add `SUBSYSTEM=="input", ATTRS{idVendor}=="258a", ATTRS{idProduct}=="010c", TAG+="uaccess"` and the same for `3554:fa09`/`fa08` to `packaging/linux/70-keyknob.rules`. `/dev/uinput` already grants the owner rw.

## Review Focus

1. **Fast spinning** (25+ detents/s) → every detent runs its action once, in order; no dropped or doubled scrolls. Test in Task 3 (`runner_handles_bursts`).
2. **Knob turned while a modifier is held, released mid-burst** → each detent uses the modifier state at that moment. Test in Task 3.
3. **Cable pulled / receiver unplugged while running** → backend drops that device, keeps the others, re-scans every 2 s, re-attaches. Test in Task 4 (`backend_reattaches_after_unplug`, with a fake device source).
4. **Corrupt or hand-edited `knob.json`** (unknown action, wrong format number, empty file) → defaults + a readable warning naming the problem. Test in Task 2.
5. **Other media keys on the grabbed node** (Play/Pause, Next, Fn+F10 Mute) → passed through unchanged. Test in Task 3.

---

## File structure

```
crates/knob/Cargo.toml              package keyknob-knob
crates/knob/src/lib.rs
crates/knob/src/action.rs           KnobAction + parse/describe
crates/knob/src/rules.rs            KnobConfig, Rule, Mods, resolve(); load/save
crates/knob/src/runner.rs           KnobEvent, Decision, trait Output, Runner
crates/knob/src/linux/mod.rs        LinuxBackend: discovery, grab, uinput clone, event loop
crates/knob/src/linux/output.rs     UinputOutput: Output impl (scroll, keys, media, brightness, spawn)
crates/knob/tests/{action,rules,runner,backend}.rs
crates/core/src/api.rs              + knob_press_setup / knob_press_plain
crates/app/src/main.rs              + helper thread, knob commands, tray
ui/src/knob.ts, ui/src/lib/knobForm.ts(+test)   Knob tab
packaging/linux/70-keyknob.rules    + input nodes
```

### Task 1: Knob actions

**Interfaces:**
- `pub enum KnobAction { Native, Volume(i8), Mute, Scroll { dx: i32, dy: i32 }, Zoom(i8), Brightness(i8), Media(MediaKey), Keys(String /* Action::parse key spec, e.g. "key:ctrl+tab" */), Text(String), Run(String), Nothing }`, `pub enum MediaKey { PlayPause, Next, Previous, Stop }`.
- `KnobAction::parse(&str) -> Result<KnobAction, String>` grammar: `native` | `volume:+N` / `volume:-N` (N 1–10) | `mute` | `scroll:up|down|left|right[:N]` (N lines, default 1; up = dy +N) | `zoom:in|out` | `brightness:+N|-N` | `media:play|next|prev|stop` | `keys:<core key spec without "key:">` (validated with `keyknob_core::action::Action::parse`) | `text:<anything>` | `run:<command line>` | `nothing`. `to_spec()` round-trips; `describe()` gives UI text ("Scroll down", "Volume +2", "Ctrl+Tab").
- [ ] Tests (`tests/action.rs`): every grammar form parses and round-trips; `volume:+0`, `volume:+11`, `scroll:sideways`, `keys:nope`, `` (empty) are errors with a message; describe texts above.
- [ ] Implement, run `cargo test -p keyknob-knob --test action`, commit `feat(knob): knob action model`.

### Task 2: Rules and config file

**Interfaces:**
- `pub struct Mods { pub shift: bool, pub ctrl: bool, pub alt: bool, pub win: bool }` (serde, default all false).
- `pub struct Rule { pub app: String /* "*" */, pub mods: Mods, pub left: KnobAction, pub right: KnobAction, pub press: KnobAction }` serialized with actions as spec strings.
- `pub struct KnobConfig { pub format: u32 /* 1 */, pub enabled: bool, pub rules: Vec<Rule> }`; `KnobConfig::default()` = enabled, one rule `* / no mods / native, native, native`.
- `KnobConfig::resolve(&self, mods: Mods, ev: KnobEvent) -> KnobAction`: first rule with `app == "*"` whose `mods` equal the held mods exactly; if none, the no-mods rule; if none, `Native`.
- `pub fn load(path) -> (KnobConfig, Option<String /* warning */>)`, `pub fn save(&self, path) -> Result<(), String>` (write to `.tmp` then rename).
- [ ] Tests: resolve exact-mods match, fallback to no-mods rule, empty rules → Native; load of missing file → default, no warning; of `""`, `{"format":2}`, unknown action → default + warning containing the reason; save/load round-trip.
- [ ] Implement, run, commit `feat(knob): rules and config file`.

### Task 3: Runner

**Interfaces:**
- `pub enum KnobEvent { Left, Right, Press }`; `pub enum InputEvent { Knob(KnobEvent), Mod { which: ModKey, down: bool }, OtherConsumer }` (ModKey = Shift/Ctrl/Alt/Win, left or right both map to the same flag).
- `pub enum Decision { PassThrough, Swallow }`.
- `pub trait Output { fn run(&mut self, a: &KnobAction, ev: KnobEvent); }`.
- `pub struct Runner { config: KnobConfig, mods: ModState }`, `Runner::new(KnobConfig)`, `set_config`, `fn handle(&mut self, ev: InputEvent, out: &mut dyn Output) -> Decision`:
  - `Mod` → update state, `PassThrough`.
  - `OtherConsumer` → `PassThrough`.
  - `Knob(e)` → `a = resolve(mods, e)`; if `!config.enabled` or `a` is `Native` → `PassThrough`; `Volume(+n)` on Right / `Volume(-n)` on Left with n == 1 → `PassThrough` (native); else `out.run(&a, e)` and `Swallow`. `Press` arrives as F15 from the keyboard node, so its `PassThrough` just means "do nothing".
- [ ] Tests with a recording `Output`: defaults pass everything through; scroll rule swallows and runs once per detent; `runner_handles_bursts` (50 Right events → 50 runs in order); Shift held → shift rule, released mid-burst → back to base rule; `OtherConsumer` passes; disabled config passes.
- [ ] Implement, run, commit `feat(knob): runner`.

### Task 4: Linux backend

**Interfaces:**
- `pub struct LinuxBackend`, `LinuxBackend::spawn(config: Arc<RwLock<KnobConfig>>) -> BackendHandle` (thread); `BackendHandle { fn status(&self) -> BackendStatus; fn stop(self) }`, `BackendStatus { attached: Vec<String /* device names */>, error: Option<String> }`.
- Discovery (`evdev::enumerate()`): nodes with vendor/product in the list. Consumer node = supports `KEY_VOLUMEUP` and not `KEY_A` → **grab** + create a uinput clone with the same key capabilities (`evdev::uinput::VirtualDeviceBuilder`, name `"Keyknob passthrough"`); events the runner passes are re-emitted on the clone, including `SYN_REPORT`s. Keyboard nodes (support `KEY_A`) → read only, map `KEY_F15` down → `Knob(Press)` and modifiers → `Mod`.
- Output: `UinputOutput` (separate virtual device `"Keyknob actions"` with REL_WHEEL/REL_HWHEEL(+ hi-res), all keys needed): Volume(n) → n × KEY_VOLUMEUP/DOWN, Mute → KEY_MUTE, Scroll → wheel events, Zoom → Ctrl+Equal / Ctrl+Minus, Brightness(n) → n × KEY_BRIGHTNESSUP/DOWN, Media → KEY_PLAYPAUSE/NEXTSONG/PREVIOUSSONG/STOPCD, Keys(spec) → press mods, key, release in reverse, Text → per-char key presses (ASCII; others skipped), Run → `sh -c` detached (no shell injection concern: it's the owner's own config), Nothing → nothing.
- Device loss: read error → drop that device (ungrab implicit), keep others; rescan every 2 s.
- Testability: discovery and the event loop are written against `trait DeviceSource { fn scan(&mut self) -> Vec<DevInfo>; fn open(&mut self, path) -> Result<Box<dyn EventDevice>, String> }`; the evdev implementation is thin. Tests use fakes.
- [ ] Tests (`tests/backend.rs`, fakes): picks consumer node to grab and keyboard nodes to listen; never grabs a node with KEY_A; swallowed events aren't re-emitted, passed ones are (with SYN); `backend_reattaches_after_unplug`.
- [ ] Implement, run, commit `feat(knob): Linux evdev/uinput backend`.

### Task 5: App integration (helper thread, knob commands, tray) and Knob tab

**Interfaces:**
- core `api`: `knob_press_setup(s) -> Result<SlotDto, String>` (slot 84 → F15), `knob_press_plain(s)` (→ `raw:0700001d`), `knob_press_state(s) -> Option<&'static str>` (`"f15" | "plain" | "other"`).
- app commands: `knob_get_config() -> { config, warning }`, `knob_set_config(config)` (validates, saves, swaps the `Arc<RwLock>`), `knob_status() -> BackendStatus`, `knob_press_setup`, `knob_press_plain`.
- Tray: icon + menu "Open Keyknob", "Knob actions: on/off", "Quit". Closing the window hides it; Quit exits.
- UI Knob tab (third tab next to Base/Fn): banner if the press isn't set up ("Let Keyknob handle the knob press" button) or the helper can't read the device (shows the udev command); a table with rows *Normal*, *Shift*, *Ctrl*, *Alt* × columns *Turn left*, *Turn right*, *Press*, each a dropdown of presets (Volume −/+ [native], Mute, Scroll up/down/left/right, Zoom in/out, Brightness −/+, Next/Previous track, Play/Pause, Previous/Next tab (`keys:ctrl+shift+tab` / `keys:ctrl+tab`), Undo/Redo, Nothing, Custom shortcut…, Run command…); Save button; on/off switch.
- `knobForm.ts`: `toConfig(rows) -> KnobConfig` and `fromConfig(cfg) -> rows` pure + Vitest (round-trip, empty rows dropped, Normal row always present).
- [ ] Tests: core api knob_press_* with the mock (writes slot 84, verified); Vitest for knobForm.
- [ ] Implement, `cargo test --workspace`, `npm test`, build, commit `feat(app): knob helper, tray and Knob tab`.

### Task 6: On the owner's machine (manual)

- [ ] Owner installs the updated udev rule and replugs.
- [ ] In the app: Knob tab → set up press; Normal: left = Scroll up, right = Scroll down, press = Play/Pause; Shift: Volume −/+. Verify in a browser page: turning scrolls, Shift+turn changes volume with the OS pop-up, press toggles media.
- [ ] Quit the app → knob is back to plain volume for turns (press stays F15 until "Plain knob").
- [ ] Unplug/replug with the app running → knob actions resume within ~2 s.
