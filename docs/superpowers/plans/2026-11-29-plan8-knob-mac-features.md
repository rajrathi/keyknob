# Plan 8: Knob on the Mac (Spaces, app switcher, ⌘ row, per-app rules) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** On macOS the knob can switch Spaces and step the ⌘+Tab switcher from any row (Normal, ⇧, ⌃, ⌥, and a new ⌘ row), and each app can override rows.

**Architecture:** Two new knob actions (`space:*`, `apps:*`). A platform-free `Switcher` state machine sits in `MacHub` ahead of `Runner`; its outputs go over the existing action channel and the macOS worker thread posts them and runs its timeouts. Rules gain an `app` match (bundle id) with optional cells and a 4-step per-cell lookup. The UI gets a ⌘ row and an app selector on macOS.

**Tech Stack:** Rust (keyknob-knob, keyknob-app/Tauri 2, objc2 0.6, CoreGraphics FFI), TypeScript + vitest (ui/).

**Spec:** `docs/superpowers/specs/2026-11-29-knob-mac-features-design.md`

## Global Constraints

- Linux behaviour unchanged: new actions are no-ops there and hidden in the UI; only `"*"` rules apply; Linux rows stay Normal/Shift/Ctrl/Alt.
- `knob.json` stays `format: 1`; files written by 0.1.x still load.
- Nothing is written to the keyboard.
- Never leave Keyknob's synthetic ⌘ held: every exit path posts ⌘ up exactly once.
- No blocking work in the event-tap callback (no process spawn, no NSWorkspace call); it reads caches only.
- Switcher timings: 0.8 s idle close (only when no modifier was held at the first step); 10 s hard cap.
- Space keys: kVK_LeftArrow `0x7b` / kVK_RightArrow `0x7c`, flags `FLAG_CONTROL | FLAG_FN (0x0080_0000) | FLAG_NUMPAD (0x0020_0000)`, no Control key events.
- Switcher keys: kVK_Command `0x37`, kVK_Tab `0x30`; Tab carries `FLAG_COMMAND` (+`FLAG_SHIFT` for previous).
- Mac labels: Normal, With ⇧ Shift, With ⌃ Control, With ⌥ Option, With ⌘ Command.
- Every Rust task ends green on: `cargo test -p keyknob-knob` and `CC_aarch64_apple_darwin=true AR_aarch64_apple_darwin=true cargo check -p keyknob-knob --target aarch64-apple-darwin`. UI tasks: `npm test` and `npm run build`.
- Commits end with `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.

## Review Focus

1. Config saved/replaced or knob actions switched off while the switcher is open → ⌘ released at once (test in Task 3 and Task 4).
2. User already holding ⌘ on the ⌘ row → Keyknob posts no ⌘ down/up; the user's release picks (Task 3).
3. A 0.1.x `knob.json` (all `"*"`, all cells filled) → loads and resolves exactly as before (Task 2).
4. App rule whose cell is blank while All apps has no row for that modifier → app Normal, then All apps Normal (Task 2).
5. Knob press while the switcher is open with the press set to something (e.g. `media:play`) → only closes the switcher, the press action is not run (Task 4).

---

### Task 1: Space and app-switcher actions

**Files:**
- Modify: `crates/knob/src/action.rs`
- Modify: `crates/knob/src/linux/output.rs` (no-op arms)
- Modify: `crates/knob/src/macos/output.rs` (Space posting; `Apps` arm is a no-op here, Task 5 wires the switcher)
- Modify: `crates/knob/src/mackeys.rs` (constants)
- Test: `crates/knob/tests/action.rs`

**Interfaces:**
- Produces: `KnobAction::Space { right: bool }`, `KnobAction::Apps { next: bool }`; specs `space:left|right`, `apps:prev|next`; describe texts `"Space left"`, `"Space right"`, `"Previous app"`, `"Next app"`.
- Produces in `mackeys`: `pub const FLAG_FN: u64 = 0x0080_0000; pub const FLAG_NUMPAD: u64 = 0x0020_0000; pub const KVK_LEFT: u16 = 0x7b; pub const KVK_RIGHT: u16 = 0x7c; pub const KVK_COMMAND: u16 = 0x37; pub const KVK_TAB: u16 = 0x30;`

- [ ] **Step 1: Write failing tests** in `tests/action.rs`:

```rust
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
```

- [ ] **Step 2:** `cargo test -p keyknob-knob --test action` → FAIL (no variant `Space`).
- [ ] **Step 3: Implement** the variants in `parse` / `to_spec` / `describe`; error text style like the others (`space must be left or right, got ...`, `apps must be next or prev, got ...`). Linux output: both arms do nothing. macOS output: `Space { right }` posts key down+up of `KVK_RIGHT`/`KVK_LEFT` with flags `FLAG_CONTROL | FLAG_FN | FLAG_NUMPAD` using the existing `key()` helper.
- [ ] **Step 4:** Run the two global Rust commands → PASS.
- [ ] **Step 5: Commit** `feat(knob): Space and app-switcher actions`.

---

### Task 2: Per-app rules with optional cells

**Files:**
- Modify: `crates/knob/src/rules.rs`
- Modify: `crates/knob/src/runner.rs` (pass the app through)
- Modify tests that build `Rule { .. }`: `crates/knob/tests/{rules,mac,runner,backend}.rs`
- Test: `crates/knob/tests/rules.rs`

**Interfaces:**
- Produces: `Rule { app: String, mods: Mods, left: Option<KnobAction>, right: Option<KnobAction>, press: Option<KnobAction> }`, each `Option` with `#[serde(default, skip_serializing_if = "Option::is_none")]`.
- Produces: `KnobConfig::resolve(&self, app: &str, mods: Mods, ev: KnobEvent) -> KnobAction`. `app == ""` means unknown (only `"*"` rules apply).
- Produces: `Runner::set_app(&mut self, app: &str)`; `Runner::action_for(&self, ev: KnobEvent) -> KnobAction` (resolved with current app/mods; `Native` when disabled). `Runner::handle` uses `action_for`.

- [ ] **Step 1: Write failing tests** (update the local `rule()` helpers to wrap cells in `Some`; add `app_rule(app, mods, l, r, p)` where `""` means `None`):

```rust
#[test]
fn per_app_lookup_order() {
    let c = KnobConfig { format: 1, enabled: true, rules: vec![
        rule(NONE, "native", "native", "mute"),
        rule(CTRL, "space:left", "space:right", "nothing"),
        app_rule("com.apple.Safari", NONE, "scroll:up", "scroll:down", ""),
        app_rule("com.apple.Safari", SHIFT, "zoom:out", "", ""),
    ]};
    let s = "com.apple.Safari";
    assert_eq!(c.resolve(s, NONE, KnobEvent::Left), KnobAction::Scroll { dx: 0, dy: 1 }); // 1
    assert_eq!(c.resolve(s, CTRL, KnobEvent::Right), KnobAction::Space { right: true });   // 2
    assert_eq!(c.resolve(s, SHIFT, KnobEvent::Left), KnobAction::Zoom(-1));                // 1
    assert_eq!(c.resolve(s, SHIFT, KnobEvent::Right), KnobAction::Scroll { dx: 0, dy: -1 }); // 3 (blank → Safari Normal)
    assert_eq!(c.resolve(s, NONE, KnobEvent::Press), KnobAction::Mute);                    // 4 (blank → All apps Normal)
    assert_eq!(c.resolve("com.other", NONE, KnobEvent::Left), KnobAction::Native);
    assert_eq!(c.resolve("", NONE, KnobEvent::Left), KnobAction::Native);
}

#[test]
fn old_files_still_load_and_blank_cells_are_omitted_when_saved() {
    // 0.1.3 shape: all "*" rules, all cells present
    let old = r#"{"format":1,"enabled":true,"rules":[{"app":"*","mods":{"shift":false,"ctrl":false,"alt":false,"win":false},"left":"scroll:up:1","right":"scroll:down:1","press":"media:play"}]}"#;
    let c: KnobConfig = serde_json::from_str(old).unwrap();
    assert_eq!(c.resolve("", NONE, KnobEvent::Left), KnobAction::Scroll { dx: 0, dy: 1 });
    let c2 = KnobConfig { rules: vec![app_rule("com.apple.Safari", NONE, "zoom:in", "", "")], ..c };
    let json = serde_json::to_string(&c2).unwrap();
    assert!(!json.contains("\"right\"") && !json.contains("\"press\""));
}
```

- [ ] **Step 2:** `cargo test -p keyknob-knob --test rules` → FAIL (resolve arity / `Option`).
- [ ] **Step 3: Implement.** Lookup, per cell, first hit wins (skip `app` steps when `app` is `""` or `"*"`):

```
for (a, m) in [(app, mods), ("*", mods), (app, NONE), ("*", NONE)]:
    if let Some(cell) = rule matching (a, m) and its cell for ev is Some: return it
return Native
```
Update `Rule::action` to return `Option<&KnobAction>`, `Default` config to `Some(Native)` cells, and every test helper.
- [ ] **Step 4:** Global Rust commands → PASS (all old tests still pass unchanged apart from helpers).
- [ ] **Step 5: Commit** `feat(knob): per-app rules with blank cells that follow All apps`.

---

### Task 3: Switcher state machine

**Files:**
- Create: `crates/knob/src/switcher.rs` (add `pub mod switcher;` to `lib.rs`)
- Test: `crates/knob/tests/switcher.rs`

**Interfaces:**
- Produces:

```rust
pub const IDLE_CLOSE: Duration = Duration::from_millis(800);
pub const MAX_OPEN: Duration = Duration::from_secs(10);
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SwitchOut { CmdDown, Tab { shift: bool }, CmdUp }
pub struct Switcher { /* closed | open { release_on: Mods, own_cmd: bool, opened: Instant, last: Instant } */ }
impl Switcher {
    pub fn new() -> Self;
    pub fn is_open(&self) -> bool;
    /// `held` = the user's modifiers now. First step: release_on = held, own_cmd = !held.win.
    pub fn step(&mut self, next: bool, held: Mods, now: Instant) -> Vec<SwitchOut>;
    /// Closes when release_on is non-empty and none of its keys are still held.
    /// While own_cmd, `held.win` is ignored (it is Keyknob's own ⌘).
    pub fn mods_changed(&mut self, held: Mods, now: Instant) -> Vec<SwitchOut>;
    /// Idle close (only when release_on is empty) and the MAX_OPEN cap.
    pub fn tick(&mut self, now: Instant) -> Vec<SwitchOut>;
    pub fn close(&mut self) -> Vec<SwitchOut>;
}
```
Closing emits `[CmdUp]` if `own_cmd`, else `[]`. Opening emits `[CmdDown, Tab{..}]` if `own_cmd`, else `[Tab{..}]`. Closed + `close/tick/mods_changed` → `[]`.

- [ ] **Step 1: Write failing tests** (`t0 = Instant::now()`, `ms(n) = t0 + Duration::from_millis(n)`):
  - `opens_with_own_cmd_and_steps`: `step(true, NONE, t0) == [CmdDown, Tab{shift:false}]`; `step(false, NONE, ms(100)) == [Tab{shift:true}]`.
  - `idle_close_only_without_held_mod`: open with NONE; `tick(ms(700)) == []`; `tick(ms(801)) == [CmdUp]`; `!is_open()`. Open with CTRL held; `tick(ms(5000)) == []`.
  - `releasing_held_mod_picks`: open with CTRL; `mods_changed(CTRL+WIN, …) == []` (own ⌘ ignored); `mods_changed(NONE, …) == [CmdUp]`.
  - `user_cmd_means_no_own_cmd`: `step(true, WIN, t0) == [Tab{shift:false}]`; `mods_changed(NONE, …) == []` and `!is_open()`.
  - `cap_closes_even_with_held_mod`: open with CTRL; `tick(t0 + MAX_OPEN + 1ms) == [CmdUp]`.
  - `close_is_idempotent`: open; `close() == [CmdUp]`; `close() == []`; `tick(..) == []`.
- [ ] **Step 2:** `cargo test -p keyknob-knob --test switcher` → FAIL.
- [ ] **Step 3: Implement** `switcher.rs` per the interface (no OS calls; `last` resets on every step).
- [ ] **Step 4:** Global Rust commands → PASS.
- [ ] **Step 5: Commit** `feat(knob): app-switcher state machine`.

---

### Task 4: MacHub drives the switcher and knows the app

**Files:**
- Modify: `crates/knob/src/machub.rs`
- Modify: `crates/knob/src/runner.rs` (channel job type)
- Test: `crates/knob/tests/mac.rs`

**Interfaces:**
- Consumes: Task 2 `Runner::set_app`, `Runner::action_for`; Task 3 `Switcher`, `SwitchOut`.
- Produces:
  - `MacEvent::Flags { flags: u64 }` (user's own flagsChanged).
  - `Output` trait gains `fn switch(&mut self, _o: SwitchOut) {}` (default no-op; Linux untouched).
  - `pub enum Job { Run(KnobAction, KnobEvent), Switch(SwitchOut) }`; `ChannelOutput(pub Sender<Job>)` sends both.
  - `MacHub::new(config, out, switcher: Arc<Mutex<Switcher>>)`; `MacHub::set_app(&mut self, app: &str)`; `MacHub::handle(&mut self, ev, flags, now: Instant) -> Verdict`.
  - `MacHub::set_config` closes the switcher (sends its outputs) when the config changes.
- Behaviour in `handle` (turn = volume aux down, not repeat):
  1. switcher open → `step(turn == Right, held, now)`, forward outputs, Drop (and swallow its repeats/release as today).
  2. else if `runner.action_for(turn)` is `Apps { next }` → `step(next, held, now)`, forward, Drop. (Note `Apps{next}` sets direction; turn direction is ignored for the first step.)
  3. else existing path.
  - F15 down while open → `close()`, forward, Drop, no press action. F15 otherwise as today.
  - `Flags` → if open, `mods_changed(held(flags), now)`, forward; always Pass.
  - Config disabled while open → closed by `set_config`.

- [ ] **Step 1: Write failing tests** in `tests/mac.rs` (extend `Rec` to record `SwitchOut`s; config: Normal = native, CTRL row = `apps:prev`/`apps:next`):
  - `ctrl_turn_opens_switcher_and_release_picks`: `handle(aux(SOUND_UP,..), FLAG_CONTROL, t0)` → Drop, outs `[CmdDown, Tab{false}]`; second turn with flags `FLAG_CONTROL|FLAG_COMMAND` → `[Tab{false}]` (not volume); `handle(Flags{flags:0}, 0, ..)` → Pass, `[CmdUp]`.
  - `press_while_open_only_closes`: Normal press = `media:play`; open switcher; F15 down → Drop, outs end with `CmdUp`, no `Media` action recorded.
  - `config_change_while_open_releases_cmd`: open; `set_config(other)` → `CmdUp` recorded.
  - `set_app_selects_app_rule`: rule for `com.apple.Safari` Normal left = `scroll:up`; `set_app("com.apple.Safari")`; SOUND_DOWN → Scroll recorded.
- [ ] **Step 2:** `cargo test -p keyknob-knob --test mac` → FAIL.
- [ ] **Step 3: Implement** per the behaviour list. Existing tests: add the `now` argument and switcher arg.
- [ ] **Step 4:** Global Rust commands → PASS (macOS check will fail until Task 5 adapts `macos/`; if so, make the minimal signature fixes in `macos/mod.rs` here so the check passes, leaving behaviour to Task 5).
- [ ] **Step 5: Commit** `feat(knob): MacHub drives the app switcher and per-app rules`.

---

### Task 5: macOS glue: flags events, frontmost app, switcher posting, safe exit

**Files:**
- Modify: `crates/knob/src/macos/mod.rs`, `crates/knob/src/macos/output.rs`, `crates/knob/src/macos/ffi.rs`
- Create: `crates/knob/src/macos/apps.rs` (frontmost + running apps via NSWorkspace)
- Modify: `crates/app/src/main.rs` (command + exit hook)

**Interfaces:**
- Consumes: Task 4 `Job`, `MacEvent::Flags`, `MacHub::{new,set_app,handle}`; Task 3 `Switcher`, `IDLE_CLOSE`.
- Produces:
  - `macos::apps::frontmost_bundle_id() -> Option<String>`; `#[derive(Serialize)] #[serde(rename_all = "camelCase")] pub struct RunningApp { pub bundle_id: String, pub name: String }`; `macos::apps::running_apps() -> Vec<RunningApp>` (activationPolicy Regular, sorted by name, no duplicates, skips apps without a bundle id).
  - `macos::release_keys()` — closes the shared switcher and posts its outputs synchronously; safe to call any time.
  - Tauri command `knob_running_apps() -> Vec<RunningApp>` (`vec![]` off macOS; on macOS the struct comes from `keyknob_knob::macos::apps`, define an identical serializable struct for other OSes or gate the command body).

- [ ] **Step 1:** ffi: add `kCGEventFlagsChanged: u32 = 12` and `CGEventGetFlags(event) -> u64`. Tap mask adds `1 << kCGEventFlagsChanged`; the callback's cheap exit lets flags-changed through; `to_mac_event` maps it to `MacEvent::Flags { flags: CGEventGetFlags(e) }` (own tagged events are already skipped).
- [ ] **Step 2:** One shared `Arc<Mutex<Switcher>>` (also kept in a `static OnceLock` for `release_keys`). App tracker thread: every 250 ms `frontmost_bundle_id()` into an `Arc<Mutex<String>>`; the callback `try_lock`s it and calls `hub.set_app` (skip when unchanged). Callback passes `Instant::now()`.
- [ ] **Step 3:** Worker loop: `rx.recv_timeout(Duration::from_millis(100))`; `Job::Run` → `MacOutput::run`; `Job::Switch(o)` → `MacOutput::switch(o)`; on timeout lock the switcher, `tick(now)`, post outputs. `MacOutput::switch`: `CmdDown` = key down `KVK_COMMAND` flags `FLAG_COMMAND`; `Tab{shift}` = `KVK_TAB` down+up flags `FLAG_COMMAND | (shift ? FLAG_SHIFT : 0)`; `CmdUp` = key up `KVK_COMMAND` flags 0.
- [ ] **Step 4:** App: register `knob_running_apps`; in the `RunEvent::Exit` (and the tray "quit" path before `app.exit(0)`) call `keyknob_knob::macos::release_keys()` under `#[cfg(target_os = "macos")]`. Disabling knob actions already closes via `set_config` (Task 4).
- [ ] **Step 5: Verify:** global Rust commands, plus `cargo test --workspace` and `cargo build -p keyknob-app` on Linux → PASS.
- [ ] **Step 6: Commit** `feat(macos): app switcher, Space keys and per-app knob rules in the event tap`.

---

### Task 6: Knob tab: ⌘ row, new actions, app selector

**Files:**
- Modify: `ui/src/lib/knobForm.ts`, `ui/src/knob.ts`, `ui/src/style.css` (only if the selector needs it)
- Test: `ui/src/lib/knobForm.test.ts`

**Interfaces:**
- Consumes: Task 2 rule shape (cells optional, omitted = blank); Task 5 command `knob_running_apps` → `{ bundleId: string; name: string }[]`.
- Produces in `knobForm.ts`:
  - `KnobRule.left/right/press` become optional strings.
  - `type ModRow = "none" | "shift" | "ctrl" | "alt" | "win"`; `rowsFor(platform: string): ModRow[]` (`win` only on `"macos"`).
  - `fromConfig(cfg, app: string, rows: ModRow[]): Row[]` — for `"*"` as today (Normal defaults to native); for an app, missing cells are `""`.
  - `toConfig(byApp: Map<string, Row[]>, enabled: boolean): KnobConfig` — `"*"` rows as today (blank modifier cells filled from Normal); app rows keep blanks (omit the key), rows with all three blank are dropped, apps with no rows disappear.
  - `appsIn(cfg): string[]` — bundle ids with rules, in file order.
  - `pairTurn(row: Row, field: "left" | "right")` — if the field is `space:*`/`apps:*`, set the other turn to the opposite direction.

- [ ] **Step 1: Write failing tests:**
  - `rowsFor("macos")` → `["none","shift","ctrl","alt","win"]`; `rowsFor("linux")` → four rows.
  - ⌘ row round-trip: config with `rule({win:true}, "apps:prev","apps:next","native")` survives `fromConfig`→`toConfig` (no longer dropped).
  - App rows keep blanks: Safari Normal `{left:"scroll:up:1", right:"", press:""}` → saved rule `{app:"com.apple.Safari", mods:none, left:"scroll:up:1"}` with no `right`/`press` keys; an all-blank Safari row is not saved.
  - `appsIn` lists Safari once for two Safari rules.
  - `pairTurn`: left = `space:left` → right becomes `space:right`; right = `apps:prev` → left becomes `apps:next`; left = `zoom:in` → right unchanged.
- [ ] **Step 2:** `npm test` → FAIL.
- [ ] **Step 3: Implement `knobForm.ts`**, then `knob.ts`:
  - Mac row labels per Global Constraints; intro text "Hold ⇧, ⌃, ⌥ or ⌘ while turning…".
  - Mac turn presets add, after Normal: `["space:left","Space left"]`, `["space:right","Space right"]`, `["apps:prev","Previous app (⌘Tab)"]`, `["apps:next","Next app (⌘Tab)"]`. Not in press presets; not on Linux. On change, call `pairTurn` and re-render the row's two selects.
  - Under the table on macOS: "Space left/right use the Mac's ⌃← / ⌃→ shortcuts (System Settings › Keyboard › Keyboard Shortcuts › Mission Control)."
  - macOS only: app selector above the table: `<select>` "All apps" + `appsIn(config)` (label = running-app name when known, else bundle id), "Add app…" opens a list from `knob_running_apps` excluding apps already present, and "Remove app" for a selected app. For an app the blank option reads "Same as All apps"; for `"*"` modifier rows it stays "Same as Normal". Save writes all apps via `toConfig`.
- [ ] **Step 4:** `npm test && npm run build` → PASS.
- [ ] **Step 5: Commit** `feat(ui): ⌘ row, Space and app-switcher actions, per-app knob rules`.

---

### Task 7: Version, docs, owner checks

**Files:**
- Modify: `Cargo.toml` (`version = "0.2.0"`), `crates/app/tauri.conf.json` (`"version": "0.2.0"`), `Cargo.lock` (via `cargo build`)
- Modify: `packaging/macos/README.md` (a "Knob: Spaces, app switcher, per-app" section with the spec's hardware checks), `NOTES-FOR-YOU.md` (Plan 8 row + checks)

- [ ] **Step 1:** Bump versions; `cargo build -p keyknob-app` updates the lockfile.
- [ ] **Step 2:** Docs: copy the spec's "Hardware checks for the owner" into both files as checkboxes; note ⌃←/⌃→ must be on in Mission Control shortcuts.
- [ ] **Step 3: Verify:** `cargo test --workspace && npm test && npm run build` → PASS.
- [ ] **Step 4: Commit** `chore: 0.2.0 (Mac knob features) and owner checks`. (Tag/release only after the owner agrees.)
