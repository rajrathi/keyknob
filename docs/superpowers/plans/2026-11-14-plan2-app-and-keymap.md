# Keyknob Plan 2: Desktop app + visual keymap editor

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A Tauri 2 desktop app that shows the F75 Pro's keyboard, lets you click any key on the Base or Fn layer, pick a new function from a searchable list and save it to the board (verified), with backup/restore and clear connection errors.

**Architecture:** All keyboard logic stays in `keyknob-core`. This plan adds three pure, tested core modules (`layout`, `catalog`, `session`) and moves auto-backup into core. A new `crates/app` Tauri crate exposes thin commands over a `Session` held in app state. The UI is plain TypeScript + Vite (no framework) in `ui/`; its pure helpers are unit-tested with Vitest, the rest is checked on the real board.

**Tech Stack:** Rust (Tauri `2`, `serde`), TypeScript 5, Vite 6, Vitest 3, `@tauri-apps/api` 2, `@tauri-apps/cli` 2.

**Spec:** `docs/superpowers/specs/2026-11-14-keyknob-design.md` (+ `2026-11-14-phase0-findings.md`)

## Global Constraints

- Everything from Plan 1's Global Constraints still holds (MIT, no code from `trenbolone1122/aula-f75-linux`, wired-only writes, read-before/after-write).
- Read requests carry the wanted length (Phase 0): layer 512, LED 128.
- Every write path goes through `Keyboard::write_layer_verified`. The UI never builds packets.
- An automatic backup must exist in `<data_dir>/keyknob/` before the first write in any session (CLI or app).
- Layer 0 = "Base", layer 1 = "Fn". Layers 2–3 are not shown in the UI.
- Knob press = layer 0 slot 84; shown as a round "Knob" key. Its turns are not slots and are not editable here (Plan 3).
- Error texts shown to the user are the core `Error` Display strings, unchanged.
- Linux build deps (owner installs once): `libwebkit2gtk-4.1-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev libxdo-dev pkg-config`.

## Review Focus

1. **Keyboard unplugged or switched to 2.4G while the app is open** → the next action shows the "Connect the USB-C cable…" text and a Reconnect button; nothing crashes; replugging and pressing Reconnect works. Test in Task 3 (`session_reports_disconnect_and_reconnects`).
2. **Two quick edits before the first finishes** (double-click, impatient user) → edits are serialized; neither is lost or interleaved. Test in Task 4 (`set_key_calls_are_serialized`).
3. **Removing the only Fn key from the UI** → the UI shows the `WouldRemoveLastFn` text and offers "Do it anyway" (force), never silently forces. Test in Task 3.
4. **Board layout differs from the table** (another F75 revision): a layout key whose slot reads `Disabled` is shown greyed with its slot number instead of hiding it. Test in Task 5 (`keyView marks empty slots`).
5. **Picker search with odd input** (`""`, `"  "`, `"VOL"`, `"f1"` must not match only `f10..f19`) → case-insensitive, trimmed, exact-label matches first. Test in Task 5.

---

## File structure

```
crates/core/src/layout.rs      F75 Pro physical layout table (slot, label, x, y, w in key units)
crates/core/src/catalog.rs     picker groups: label + action spec
crates/core/src/session.rs     Session<T,S>: connect, cached layers, set_key, backup, restore
crates/core/tests/fixtures/f75pro-layer0.hex, f75pro-layer1.hex   factory layers from Phase 0
crates/core/tests/{layout,catalog,session}.rs
crates/app/                    Tauri 2 crate (package `keyknob-app`)
  Cargo.toml, build.rs, tauri.conf.json, capabilities/default.json, icons/
  src/main.rs                  builder + state
  src/commands.rs              #[tauri::command] wrappers + testable `do_*` fns
ui/                            Vite + TS front end (package.json at repo root workspace)
  index.html, src/main.ts, src/api.ts, src/keyboard.ts, src/picker.ts, src/style.css
  src/lib/{layoutView.ts,search.ts}  pure helpers + *.test.ts
package.json                   scripts: dev, build, test (vitest), tauri
```

---

### Task 1: F75 Pro layout table

**Files:** Create `crates/core/src/layout.rs`, `crates/core/tests/layout.rs`, `crates/core/tests/fixtures/f75pro-layer0.hex`, `…-layer1.hex` (hex of layers 0 and 1 from `~/.local/share/keyknob/backup-2026-11-14T16-20-55Z.keyknob.json`; factory keymap, safe to commit).

**Interfaces:**
- Produces: `pub struct KeyPos { pub slot: usize, pub label: &'static str, pub x: f32, pub y: f32, pub w: f32 }`, `pub const KNOB_SLOT: usize = 84;`, `pub const WIDTH_UNITS: f32 = 16.0;`, `pub fn keys() -> &'static [KeyPos]`.
- Table (x in key units, w defaults to 1; slot = column × 6 + row, per Phase 0):

| y | keys as `label:slot@x(w)` |
|---|---|
| 0 | Esc:0@0, F1:12@1.25, F2:18@2.25, F3:24@3.25, F4:30@4.25, F5:36@5.5, F6:42@6.5, F7:48@7.5, F8:54@8.5, F9:60@9.75, F10:66@10.75, F11:72@11.75, F12:78@12.75, Knob:84@15 |
| 1.25 | \`:1@0, 1:7@1, 2:13@2, 3:19@3, 4:25@4, 5:31@5, 6:37@6, 7:43@7, 8:49@8, 9:55@9, 0:61@10, -:67@11, =:73@12, Backspace:79@13(2), Del:85@15 |
| 2.25 | Tab:2@0(1.5), Q:8@1.5, W:14@2.5, E:20@3.5, R:26@4.5, T:32@5.5, Y:38@6.5, U:44@7.5, I:50@8.5, O:56@9.5, P:62@10.5, [:68@11.5, ]:74@12.5, \\:80@13.5(1.5), PgUp:86@15 |
| 3.25 | Caps:3@0(1.75), A:9@1.75, S:15@2.75, D:21@3.75, F:27@4.75, G:33@5.75, H:39@6.75, J:45@7.75, K:51@8.75, L:57@9.75, ;:63@10.75, ':69@11.75, Enter:81@12.75(2.25), PgDn:87@15 |
| 4.25 | Shift:4@0(2.25), Z:10@2.25, X:16@3.25, C:22@4.25, V:28@5.25, B:34@6.25, N:40@7.25, M:46@8.25, ,:52@9.25, .:58@10.25, /:64@11.25, Shift:70@12.25(1.75), ↑:82@14, End:88@15 |
| 5.25 | Ctrl:5@0(1.25), Win:11@1.25(1.25), Alt:17@2.5(1.25), Space:35@3.75(6.25), Fn:53@10(1.5), Ctrl:59@11.5(1.5), ←:77@13, ↓:83@14, →:89@15 |

- [ ] **Step 1: Failing tests** in `tests/layout.rs`: `has_81_keys_with_unique_slots`; `knob_is_slot_84`; `rows_do_not_overlap_and_fit_16_units` (per y, sorted by x: `x[i]+w[i] <= x[i+1]` and last `x+w <= 16.0`); `every_key_is_mapped_on_the_factory_board` (load fixture layer 0, every `keys()` slot decodes to non-`Disabled`; slot 0 is Esc, 53 is `Fn`, 84 is `Firmware(0x1d)`).
- [ ] **Step 2:** `cargo test -p keyknob-core --test layout` → FAIL (module missing).
- [ ] **Step 3:** Implement `layout.rs` from the table.
- [ ] **Step 4:** Same command → 4 passed.
- [ ] **Step 5:** Commit `feat(core): F75 Pro physical layout`.

### Task 2: Picker catalog

**Files:** Create `crates/core/src/catalog.rs`, `crates/core/tests/catalog.rs`.

**Interfaces:**
- Produces: `#[derive(Serialize)] pub struct CatalogItem { pub label: String, pub spec: String }`, `#[derive(Serialize)] pub struct CatalogGroup { pub name: &'static str, pub items: Vec<CatalogItem> }`, `pub fn catalog() -> Vec<CatalogGroup>`.
- Groups, in order: **Letters & numbers** (a–z, 0–9), **Function keys** (F1–F24), **Editing & navigation** (Esc, Enter, Backspace, Tab, Space, Caps Lock, Insert, Delete, Home, End, PgUp, PgDn, arrows, Print Screen, Scroll Lock, Pause, Menu), **Symbols** (- = [ ] \ ; ' ` , . /), **Modifiers** (Ctrl, Shift, Alt, Win, Right Ctrl, Right Shift, Right Alt, Right Win — spec form `key:ctrl` etc.), **Media** (Volume Up/Down, Mute, Play/Pause, Next, Previous, Stop, Brightness Up/Down — `consumer:0x00e9` …), **Mouse** (Left, Right, Middle, Back, Forward — `mouse:1/2/4/8/16`), **Keyboard functions** (Win lock 0x01, Bluetooth 1/2/3 0x05–0x07, 2.4G 0x08, Game mode 0x0a, Windows/Android/macOS/Linux mode 0x18–0x1b, Knob/mode key 0x1d — `firmware:0x..`), **Special** (Disabled, Fn). Labels come from `Action::describe()` of the parsed spec, except Firmware items drop the `"Firmware: "` prefix.
- Factory reset (`0x04`) is **not** offered.

- [ ] **Step 1: Failing tests**: `every_spec_parses_and_round_trips` (each item: `Action::parse(spec)` ok and `Action::from_bytes(a.to_bytes()) == a`); `no_duplicate_specs`; `factory_reset_not_offered` (no item parses to `Firmware(0x04)`); `groups_in_order` (names exactly as listed).
- [ ] **Step 2:** run → FAIL. **Step 3:** implement. **Step 4:** run → 4 passed.
- [ ] **Step 5:** Commit `feat(core): key picker catalog`.

### Task 3: Session (connection, cache, safe edits, backups)

**Files:** Create `crates/core/src/session.rs`, `crates/core/tests/session.rs`. Modify `crates/core/src/backup.rs` (add `ensure_auto_backup`), `crates/cli/src/main.rs` (use it; delete the CLI copy).

**Interfaces:**
- Produces in `backup.rs`: `pub fn ensure_auto_backup<T,S>(kb: &mut Keyboard<T,S>, dir: &Path) -> Result<Option<PathBuf>, Error>` (returns `Some(path)` when it wrote one; `None` if a `*.keyknob.json` already exists in `dir`).
- Produces in `session.rs`:
  ```rust
  pub trait Connector<T: FeatureTransport> { fn connect(&mut self) -> Result<T, Error>; }
  pub struct Session<T, S, C> { /* kb: Option<Keyboard<T,S>>, layers: [Option<Layer>; 2], backup_dir, connector */ }
  impl Session {
      pub fn new(connector: C, sleeper_factory: impl Fn() -> S, backup_dir: PathBuf) -> Self;
      pub fn connect(&mut self) -> Result<(), Error>;      // connect + read layers 0,1 + ensure_auto_backup
      pub fn is_connected(&self) -> bool;
      pub fn layer(&self, i: u8) -> Option<&Layer>;          // cached
      pub fn set_key(&mut self, layer: u8, slot: usize, spec: &str, force: bool) -> Result<Action, Error>;
      pub fn backup_to(&mut self, path: &Path) -> Result<(), Error>;
      pub fn restore_from(&mut self, path: &Path) -> Result<(), Error>; // then re-reads cache
  }
  ```
  `set_key`: parse spec → re-read the layer from the board (cache may be stale) → `Layer::set` → `write_layer_verified` → update cache → return the stored action. On `Error::Hid`/`NotConnected` from any call, drop `kb` (so `is_connected()` is false) and return the error; the next `connect()` reconnects.
  `HidConnector` implements `Connector<HidTransport>` via `HidTransport::open`.

- [ ] **Step 1: Failing tests** (mock connector handing out `MockTransport`s with queued replies): `connect_reads_layers_and_makes_first_backup` (temp dir gets one `backup-*.keyknob.json`; second connect writes none); `set_key_writes_verified_and_updates_cache`; `set_key_refuses_last_fn_without_force` (`WouldRemoveLastFn`, nothing written) and succeeds with `force`; `session_reports_disconnect_and_reconnects` (transport returns `Hid` on send → error, `is_connected()==false`; `connect()` again → ok); `restore_refreshes_cache`.
- [ ] **Step 2:** run → FAIL. **Step 3:** implement; CLI switches to `backup::ensure_auto_backup`. **Step 4:** `cargo test --workspace` → all pass.
- [ ] **Step 5:** Commit `feat(core): session with cached layers and safe edits`.

### Task 4: Tauri app crate and commands

**Files:** Create `crates/app/**` (see structure), add to workspace. Root `package.json` with devDeps `@tauri-apps/cli@^2`, `vite@^6`, `typescript@^5`, `vitest@^3`, dep `@tauri-apps/api@^2`. `tauri.conf.json`: identifier `app.keyknob`, productName `Keyknob`, window 1100×560 min 900×480, `build.frontendDist = "../../ui/dist"`, `devUrl = "http://localhost:5173"`, `beforeDevCommand = "npm run dev"`, `beforeBuildCommand = "npm run build"`.

**Interfaces:**
- Consumes: `Session`, `layout::keys`, `catalog::catalog`.
- Produces (JSON over Tauri IPC, camelCase):
  - `connect() -> Status` where `Status { connected: bool, message: Option<String>, backupPath: Option<String> }`
  - `get_layout() -> Vec<KeyDto { slot, label, x, y, w }>`
  - `get_layer(layer: u8) -> Vec<SlotDto { slot, hex, label }>` (all 127 slots)
  - `set_key(layer: u8, slot: usize, spec: String, force: bool) -> SlotDto`
  - `get_catalog() -> Vec<CatalogGroup>`
  - `backup_to(path: String) -> ()`, `restore_from(path: String) -> ()`
  - Errors: `Err(String)` = core Error Display; for `WouldRemoveLastFn` the string starts with `NEEDS_FORCE:`.
- State: `struct AppState(std::sync::Mutex<Session<HidTransport, RealSleep, HidConnector>>)`. Each command body is a plain `fn do_x(session: &mut Session<…>, …)` generic over the transport, so it's testable with the mock.

- [ ] **Step 1: Failing tests** in `crates/app/src/commands.rs` `#[cfg(test)]`: `get_layer_returns_127_slots_with_labels`; `set_key_maps_last_fn_to_needs_force`; `set_key_calls_are_serialized` (two threads call through `AppState` with a mock that sleeps inside `send_feature`; both edits land, in order, packets not interleaved).
- [ ] **Step 2:** `cargo test -p keyknob-app` → FAIL. **Step 3:** implement crate, commands, `main.rs` (register commands, manage state, `connect` on startup is done by the UI, not Rust). Placeholder `ui/index.html` so `tauri build` has something.
- [ ] **Step 4:** `cargo test -p keyknob-app` → 3 passed; `cargo clippy --workspace -- -D warnings` clean.
- [ ] **Step 5:** Commit `feat(app): Tauri app crate with keyboard commands`.

### Task 5: UI: keyboard view, layer tabs, picker, backup/restore

**Files:** Create `ui/index.html`, `ui/src/{main.ts,api.ts,keyboard.ts,picker.ts,style.css}`, `ui/src/lib/{layoutView.ts,search.ts}` + `.test.ts`, `vite.config.ts` (root `ui`, port 5173, strictPort).

**Interfaces:**
- `layoutView.ts`: `export function keyView(k: KeyDto, slot: SlotDto | undefined, unit: number): { left: number; top: number; width: number; height: number; label: string; sub: string; empty: boolean; round: boolean }` — `left = k.x*unit`, `top = k.y*unit`, `width = k.w*unit - 4`, `height = unit - 4`; `label` = the slot's current function label (e.g. "Volume Up") when it differs from the printed legend `k.label`, else the legend; `sub` = the printed legend when remapped, else `""`; `empty` when slot missing or hex `00000000`; `round` for slot 84.
- `search.ts`: `export function filterCatalog(groups: CatalogGroup[], q: string): CatalogGroup[]` — trims, case-insensitive substring on label; within a group, exact label match first; empty query returns all groups; groups with no hits are dropped.
- Screens (single window):
  - Top bar: "Keyknob", connection pill (green "Connected (USB-C)" / red with the error text), Reconnect, Backup…, Restore… (Tauri dialog plugin `@tauri-apps/plugin-dialog` for file pickers).
  - Layer tabs: **Base** | **Fn**.
  - Keyboard: keys absolutely positioned via `keyView`; remapped keys highlighted with the new label large and the legend small; knob drawn round; selected key outlined.
  - Side panel when a key is selected: legend + slot, current function, search box, grouped list from `filterCatalog`; clicking an item calls `set_key`, shows a spinner on the key, then the new label; on `NEEDS_FORCE:` shows the message with **Do it anyway** / **Cancel**; on other errors shows the text and keeps the old label. "Reset this key" sets it back to the factory value (from the first backup, loaded via a new `get_factory_slot(layer, slot)` command — add to Task 4's command list during this task).
- Visual design: dark keyboard on a light page (follow OS dark mode with `prefers-color-scheme`), system font, keys with 6 px radius; nothing fancy.

- [ ] **Step 1: Failing Vitest tests**: `keyView` positions (`x=1.25,w=1,unit=48` → left 60, width 44), remapped label/sub, `keyView marks empty slots` (`00000000` and missing), knob round; `filterCatalog` cases from Review Focus 5 (`""` → all; `"  "` → all; `"VOL"` finds Volume Up/Down only in Media; `"f1"` puts F1 before F10–F19; `"zzz"` → `[]`).
- [ ] **Step 2:** `npm test` → FAIL. **Step 3:** implement helpers, then the DOM code. **Step 4:** `npm test` → pass; `npm run build` ok; `cargo tauri build --debug` (via `npx tauri build --debug`) ok.
- [ ] **Step 5:** Commit `feat(ui): keymap editor`.

### Task 6: On the real board (manual)

- [ ] **Step 1:** `npx tauri dev`; app opens, pill says Connected, Base layer shows factory legends; Fn tab shows media/firmware functions on the right keys (F10 = Mute, F11 = Volume Down, F12 = Volume Up, E = macOS mode).
- [ ] **Step 2:** Remap Caps Lock (slot 3) to Ctrl, verify in a text field that Caps acts as Ctrl (e.g. Caps+A selects all), then "Reset this key".
- [ ] **Step 3:** Unplug the cable → next click shows the not-connected text; replug → Reconnect works.
- [ ] **Step 4:** Screenshot to `docs/screenshots/keymap.png`; record results in the ledger; commit.
