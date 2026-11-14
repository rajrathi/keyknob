# Keyknob Plan 1: Core protocol library + probe CLI

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A Rust library that safely reads and writes the AULA F75 Pro's key layers over the USB-C cable, plus a `keyknob` CLI that probes the board (Phase 0), backs it up, restores it, and sets single key slots.

**Architecture:** Cargo workspace. `keyknob-core` holds pure, fully unit-tested codecs (packet framing, 4-byte key actions, 512-byte layers, 128-byte LED block) and a `Keyboard<T: FeatureTransport>` that adds timing and read-before/after-write safety; the real transport is a thin hidapi wrapper, everything else runs against a mock. `keyknob-cli` is a small clap binary on top. The later Tauri app (Plan 2) reuses `keyknob-core` unchanged.

**Tech Stack:** Rust stable (edition 2021), `hidapi` 2.x, `thiserror`, `serde` + `serde_json`, `clap` 4 (derive), `hex`.

**Spec:** `docs/superpowers/specs/2026-11-14-keyknob-design.md`

**Plan series:** 1 core + probe (this) → 2 Tauri app + keymap UI → 3 knob helper → 4 macros → 5 lighting/sleep/profiles → 6 macOS keys → 7 packaging. Plans 2+ are written after Task 7 here records the Phase 0 findings, because those findings (knob slots, modifier encoding, Mac mode) change them.

## Global Constraints

- License: MIT for all Keyknob code. **Do not copy code from `trenbolone1122/aula-f75-linux` (no license).** Protocol facts from its docs are fine.
- Target device for writes: USB `258a:010c`, HID interface number **1**, feature report id **0x06**, buffer **520 bytes** (id + 519).
- Wired packet layout: `[0]=0x06, [1]=cmd, [2]=sub, [3]=0, [4]=total, [5]=index, [6..8]=payload_len u16 LE (≤512), [8..]=payload`, zero-padded to 520.
- Read = SetFeature header with `cmd | 0x80`, wait **20 ms**, GetFeature 520 bytes, payload at byte 8.
- Write = wait **20 ms** before each SetFeature; on failure retry up to **3** times, **70 ms** apart.
- Wired commands: key matrix **0x03** (sub = layer 0..3), LED block **0x04**, macro **0x05**, per-key LED **0x06**, RGB table **0x0a**, reset **0x11**. Plan 1 only *writes* 0x03.
- Layer = 128 slots × 4 bytes = 512 bytes; slot 127 must be `00 00 5a a5`. LED block = 128 bytes; bytes 126..128 must be `5a a5`.
- Safety: never write a layer that wasn't read and validated in the same session; always read back after writing and compare.
- 2.4G dongle `3554:fa09` and Bluetooth: not used in Plan 1.
- All timing goes through an injectable `Sleeper` so unit tests run instantly.

## Review Focus

1. **Keyboard connected only by 2.4G/Bluetooth** (no `258a:010c` present) → CLI says "Connect the USB-C cable…" and exits 2; no panic. Test in Task 4.
2. **Hidraw permission denied** (no udev rule yet, normal on first run) → message names `packaging/linux/70-keyknob.rules` and the install command. Test in Task 4.
3. **Garbled or mismatched read reply** (wrong command echo, length > 512, board busy) → error, and nothing is written afterwards. Tests in Tasks 1 and 5.
4. **Read-back differs after a write** → `Keyboard` restores the pre-write layer automatically and returns `Error::VerifyFailed`. Test in Task 5.
5. **Remapping the only Fn key in a layer** → refused unless forced, since it would lock the user out of the Fn layer. Test in Task 3.

---

## File structure

```
keyknob/
├── Cargo.toml                       workspace
├── LICENSE                          MIT
├── crates/core/
│   ├── Cargo.toml
│   ├── src/lib.rs                   re-exports, Error
│   ├── src/frame.rs                 wired packet encode/decode
│   ├── src/action.rs                4-byte key action codec + names
│   ├── src/layer.rs                 512-byte layer model + validation
│   ├── src/led.rs                   128-byte LED block (read-only view in Plan 1)
│   ├── src/transport.rs             FeatureTransport trait, HidTransport, device selection, error mapping
│   ├── src/keyboard.rs              Keyboard<T>: timed read/write, verified layer writes
│   ├── src/backup.rs                Backup struct, JSON (hex) save/load
│   └── tests/                       frame.rs, action.rs, layer.rs, keyboard.rs, backup.rs, transport.rs
│       └── support/mock.rs          MockTransport + NoSleep
├── crates/cli/
│   ├── Cargo.toml
│   └── src/main.rs                  probe | backup | restore | get | set
└── packaging/linux/70-keyknob.rules
```

---

### Task 1: Workspace, toolchain and packet framing

**Files:**
- Create: `Cargo.toml`, `LICENSE`, `.gitignore`, `crates/core/Cargo.toml`, `crates/core/src/lib.rs`, `crates/core/src/frame.rs`
- Test: `crates/core/tests/frame.rs`

**Interfaces:**
- Produces:
  - `pub const REPORT_ID: u8 = 0x06; pub const REPORT_LEN: usize = 520; pub const MAX_PAYLOAD: usize = 512;`
  - `pub fn encode_write(cmd: u8, sub: u8, payload: &[u8]) -> Result<Vec<[u8; REPORT_LEN]>, Error>`: splits into ≤512-byte packets, `total`/`index` set; empty payload → `Error::EmptyPayload`; more than 255 packets → `Error::PayloadTooLarge`.
  - `pub fn encode_read_request(cmd: u8, sub: u8) -> [u8; REPORT_LEN]`: header only, `cmd | 0x80`, total 1, index 0, len 0.
  - `pub fn decode_reply(cmd: u8, buf: &[u8]) -> Result<Vec<u8>, Error>`: checks `buf[0]==0x06`, `buf[1] & 0x7f == cmd & 0x7f`, `len ≤ 512` and `8 + len ≤ buf.len()`; returns `buf[8..8+len]`.
  - `pub enum Error` in `lib.rs` (thiserror), variants used across the plan: `EmptyPayload, PayloadTooLarge, BadReply(String), BadLayer(String), BadLedBlock, WouldRemoveLastFn { layer: u8 }, ReservedSlot, NotConnected, PermissionDenied(String), Hid(String), VerifyFailed { layer: u8, restored: bool }, Io(String), Json(String)`.

- [ ] **Step 1: Install the toolchain**

Run: `curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y && sudo apt-get install -y libudev-dev pkg-config`
Expected: `~/.cargo/bin/cargo --version` prints a version; `pkg-config --modversion libudev` prints a version. (`sudo` needs the owner. Ask them to run it with `! sudo apt-get install -y libudev-dev pkg-config` if needed.)

- [ ] **Step 2: Create the workspace and `git init`**

Workspace members `crates/core` (package `keyknob-core`) and `crates/cli` (package `keyknob`, binary `keyknob`; add it in Task 6, but list it now with a stub `main` printing nothing). MIT `LICENSE`. `.gitignore`: `/target`, `*.keyknob.json` (backups are personal data).

- [ ] **Step 3: Write the failing tests** in `crates/core/tests/frame.rs`

```rust
use keyknob_core::frame::*;

#[test] fn write_single_packet_header() {
    let p = encode_write(0x03, 1, &[0xAA; 512]).unwrap();
    assert_eq!(p.len(), 1);
    assert_eq!(&p[0][..8], &[0x06, 0x03, 0x01, 0x00, 0x01, 0x00, 0x00, 0x02]);
    assert_eq!(p[0][8], 0xAA); assert_eq!(p[0][519], 0xAA);
}
#[test] fn write_splits_and_indexes() {
    let p = encode_write(0x05, 0, &[1u8; 1100]).unwrap();
    assert_eq!(p.len(), 3);
    assert_eq!((p[2][4], p[2][5]), (3, 2));
    assert_eq!(u16::from_le_bytes([p[2][6], p[2][7]]), 76);
    assert!(p[2][8 + 76..].iter().all(|&b| b == 0));
}
#[test] fn write_rejects_empty() { assert!(matches!(encode_write(3,0,&[]), Err(Error::EmptyPayload))); }
#[test] fn read_request_sets_high_bit() {
    let r = encode_read_request(0x03, 2);
    assert_eq!(&r[..8], &[0x06, 0x83, 0x02, 0, 1, 0, 0, 0]);
    assert_eq!(r.len(), 520);
}
#[test] fn decode_ok() {
    let mut b = [0u8; 520]; b[0]=6; b[1]=0x83; b[6]=4; b[8..12].copy_from_slice(&[1,2,3,4]);
    assert_eq!(decode_reply(0x03, &b).unwrap(), vec![1,2,3,4]);
}
#[test] fn decode_rejects_wrong_cmd_bad_len_bad_id() {
    let mut b = [0u8; 520]; b[0]=6; b[1]=0x84; b[6]=4;
    assert!(matches!(decode_reply(0x03, &b), Err(Error::BadReply(_))));
    b[1]=0x83; b[6]=0x01; b[7]=0x02; // 513
    assert!(matches!(decode_reply(0x03, &b), Err(Error::BadReply(_))));
    b[0]=0x05; b[6]=4; b[7]=0;
    assert!(matches!(decode_reply(0x03, &b), Err(Error::BadReply(_))));
}
```

- [ ] **Step 4: Run** `cargo test -p keyknob-core --test frame`. Expected: FAIL (module missing).
- [ ] **Step 5: Implement** `frame.rs` and `Error` per Interfaces.
- [ ] **Step 6: Run** `cargo test -p keyknob-core --test frame`. Expected: 6 passed.
- [ ] **Step 7: Commit** `git add -A && git commit -m "feat(core): workspace and wired packet framing"`

---

### Task 2: Key action codec

**Files:**
- Create: `crates/core/src/action.rs`
- Test: `crates/core/tests/action.rs`

**Interfaces:**
- Produces:
  - `bitflags`-free `pub struct Mods(pub u8)` with consts `CTRL=0x01, SHIFT=0x02, ALT=0x04, WIN=0x08, RCTRL=0x10, RSHIFT=0x20, RALT=0x40, RWIN=0x80`.
  - ```rust
    pub enum Action {
        Disabled,                                   // 00 00 00 00
        Key { mods: Mods, usage: u8 },              // 00 mods 00 usage
        Command(u8),                                // 01 n 00 00
        Consumer(u16),                              // 02 00 hi lo
        Macro { mode: u8, count: u8, index: u8 },   // 03 mode count index
        Mouse(u8),                                  // 05 btn 00 00
        Firmware(u8),                               // 07 00 00 fn
        FirmwareTriple(u8, u8, u8),                 // 08 a b c
        Fn,                                         // 0d 00 00 00
        Unknown([u8; 4]),                           // anything else, kept byte-exact
    }
    ```
    `impl Action { pub fn from_bytes(b: [u8;4]) -> Action; pub fn to_bytes(&self) -> [u8;4]; pub fn parse(spec: &str) -> Result<Action, Error>; pub fn describe(&self) -> String }`
  - `from_bytes` returns `Unknown` whenever re-encoding would not reproduce the input (e.g. `0d 01 00 00`, `05 01 00 07`), so `to_bytes(from_bytes(x)) == x` for **all** 2³² inputs.
  - `pub fn usage_name(u: u8) -> Option<&'static str>` and `pub fn usage_from_name(s: &str) -> Option<u8>`: HID keyboard page names: `a`–`z` (0x04–0x1d), `1`–`0` (0x1e–0x27), `enter esc backspace tab space` (0x28–0x2c), `minus equal lbracket rbracket backslash semicolon quote grave comma dot slash capslock` (0x2d–0x39, skipping 0x32), `f1`–`f12` (0x3a–0x45), `printscreen scrolllock pause insert home pageup delete end pagedown right left down up` (0x46–0x52), `f13`–`f24` (0x68–0x73), `lctrl lshift lalt lgui rctrl rshift ralt rgui` (0xe0–0xe7).
  - `parse` grammar (case-insensitive): `disabled` | `fn` | `key:<name or 0xNN>` | `key:<mod>+…+<name>` with mods `ctrl shift alt win rctrl rshift ralt rwin` | `consumer:0xNNNN` | `mouse:<1|2|4|8|16>` | `firmware:0xNN` | `raw:<8 hex digits>`.
  - `describe`: e.g. `Key{CTRL|SHIFT, 0x2b}` → `"Ctrl+Shift+Tab"`, `Consumer(0xe9)` → `"Volume Up"` (names for `0xe9 Volume Up, 0xea Volume Down, 0xe2 Mute, 0xcd Play/Pause, 0xb5 Next, 0xb6 Previous`), otherwise `"Consumer 0x00e9"`-style; `Unknown` → `"raw 0d010000"`.

- [ ] **Step 1: Write the failing tests**

```rust
use keyknob_core::action::*;
#[test] fn known_codes() {
    assert_eq!(Action::from_bytes([0,0,0,0x29]), Action::Key{mods:Mods(0),usage:0x29});
    assert_eq!(Action::from_bytes([2,0,0,0xcd]), Action::Consumer(0xcd));
    assert_eq!(Action::from_bytes([0x0d,0,0,0]), Action::Fn);
    assert_eq!(Action::from_bytes([3,1,1,0]), Action::Macro{mode:1,count:1,index:0});
}
#[test] fn round_trip_is_byte_exact() {
    for b in [[0x0d,1,0,0],[5,1,0,7],[0x42,9,9,9],[7,1,0,0x1a],[0,0x22,0,0x2b],[0,0,0x5a,0xa5]] {
        assert_eq!(Action::from_bytes(b).to_bytes(), b, "{b:02x?}");
    }
}
#[test] fn parse_specs() {
    assert_eq!(Action::parse("key:f14").unwrap().to_bytes(), [0,0,0,0x69]);
    assert_eq!(Action::parse("key:ctrl+shift+tab").unwrap().to_bytes(), [0,0x03,0,0x2b]);
    assert_eq!(Action::parse("consumer:0x00e9").unwrap().to_bytes(), [2,0,0,0xe9]);
    assert_eq!(Action::parse("raw:0d000000").unwrap(), Action::Fn);
    assert!(Action::parse("key:nope").is_err());
}
#[test] fn describe_reads_well() {
    assert_eq!(Action::parse("key:ctrl+shift+tab").unwrap().describe(), "Ctrl+Shift+Tab");
    assert_eq!(Action::Consumer(0xe9).describe(), "Volume Up");
}
```

- [ ] **Step 2: Run** `cargo test -p keyknob-core --test action`. Expected: FAIL.
- [ ] **Step 3: Implement** `action.rs` per Interfaces.
- [ ] **Step 4: Run** the same. Expected: 4 passed.
- [ ] **Step 5: Commit** `git commit -am "feat(core): key action codec"` (after `git add`).

---

### Task 3: Layer model

**Files:**
- Create: `crates/core/src/layer.rs`, `crates/core/src/led.rs`
- Test: `crates/core/tests/layer.rs`

**Interfaces:**
- Consumes: `Action` (Task 2), `Error` (Task 1).
- Produces:
  - `pub const SLOTS: usize = 128; pub const END_MARKER: [u8;4] = [0,0,0x5a,0xa5];`
  - `#[derive(Clone, PartialEq, Debug)] pub struct Layer { pub index: u8, bytes: [u8; 512] }`
  - `Layer::parse(index: u8, bytes: &[u8]) -> Result<Layer, Error>`: requires exactly 512 bytes and slot 127 == `END_MARKER`, else `BadLayer`.
  - `Layer::check_sane(&self) -> Result<(), Error>`: for `index == 0` only, slot 0 must decode to `Key{mods:0, usage:0x29}` (Esc). Other layers: marker check only.
  - `get(&self, slot: usize) -> Action`; `as_bytes(&self) -> &[u8; 512]`
  - `set(&mut self, slot: usize, a: Action, force: bool) -> Result<(), Error>`: slot ≥ 127 → `ReservedSlot`; if the slot currently holds `Fn`, `a != Fn`, it's the only `Fn` in this layer, and `!force` → `WouldRemoveLastFn{layer}`.
  - `find(&self, pred: impl Fn(&Action) -> bool) -> Vec<usize>` (used by probe to locate the knob).
  - `led.rs`: `pub struct LedBlock([u8;128])` with `parse(&[u8]) -> Result<LedBlock, Error>` (requires `[126]==0x5a && [127]==0xa5`, else `BadLedBlock`), `effect() -> u8` (byte 0x0a), `sleep_code() -> u8` (0x18), `firmware_mode_flag() -> u8` (0x1a), `as_bytes()`.

- [ ] **Step 1: Write the failing tests.** Test helper `fn base() -> Vec<u8>`: 512 zero bytes, slot 0 = `00 00 00 29`, slot 100 = `0d 00 00 00`, slot 120 = `02 00 00 e9`, slot 127 = marker.

```rust
#[test] fn parses_and_validates() {
    let l = Layer::parse(0, &base()).unwrap(); l.check_sane().unwrap();
    let mut bad = base(); bad[511] = 0; assert!(Layer::parse(0, &bad).is_err());
    assert!(Layer::parse(0, &base()[..511]).is_err());
    let mut noesc = base(); noesc[3] = 0x04;
    assert!(Layer::parse(0, &noesc).unwrap().check_sane().is_err());
    assert!(Layer::parse(1, &noesc).unwrap().check_sane().is_ok());
}
#[test] fn set_and_find() {
    let mut l = Layer::parse(0, &base()).unwrap();
    assert_eq!(l.find(|a| *a == Action::Consumer(0xe9)), vec![120]);
    l.set(120, Action::parse("key:f14").unwrap(), false).unwrap();
    assert_eq!(&l.as_bytes()[480..484], &[0,0,0,0x69]);
    assert!(matches!(l.set(127, Action::Disabled, false), Err(Error::ReservedSlot)));
}
#[test] fn guards_last_fn() {
    let mut l = Layer::parse(0, &base()).unwrap();
    assert!(matches!(l.set(100, Action::Disabled, false), Err(Error::WouldRemoveLastFn{layer:0})));
    l.set(5, Action::Fn, false).unwrap();
    l.set(100, Action::Disabled, false).unwrap(); // another Fn exists now
    let mut m = Layer::parse(0, &base()).unwrap();
    m.set(100, Action::Disabled, true).unwrap();
}
#[test] fn led_block() {
    let mut b = [0u8;128]; b[126]=0x5a; b[127]=0xa5; b[0x0a]=3; b[0x18]=2;
    let l = LedBlock::parse(&b).unwrap(); assert_eq!((l.effect(), l.sleep_code()), (3, 2));
    b[127]=0; assert!(LedBlock::parse(&b).is_err());
}
```

- [ ] **Step 2: Run** `cargo test -p keyknob-core --test layer`. Expected: FAIL.
- [ ] **Step 3: Implement** `layer.rs` and `led.rs`.
- [ ] **Step 4: Run** the same. Expected: 4 passed.
- [ ] **Step 5: Commit** `git commit -m "feat(core): layer and LED block models"`

---

### Task 4: Transport, device selection and error mapping

**Files:**
- Create: `crates/core/src/transport.rs`, `crates/core/tests/support/mock.rs`, `packaging/linux/70-keyknob.rules`
- Test: `crates/core/tests/transport.rs`

**Interfaces:**
- Produces:
  - ```rust
    pub trait FeatureTransport {
        fn send_feature(&mut self, buf: &[u8]) -> Result<(), Error>;
        fn get_feature(&mut self, buf: &mut [u8]) -> Result<usize, Error>; // buf[0] preset to report id
    }
    pub trait Sleeper { fn sleep_ms(&self, ms: u64); }
    pub struct RealSleep; // std::thread::sleep
    pub struct DevCandidate { pub vid: u16, pub pid: u16, pub interface: i32, pub path: String }
    pub fn select_device(c: &[DevCandidate]) -> Result<String, Error>
    pub fn map_open_error(msg: &str) -> Error
    pub struct HidTransport { /* hidapi::HidDevice */ }
    impl HidTransport { pub fn open() -> Result<HidTransport, Error> }
    impl FeatureTransport for HidTransport
    ```
  - `select_device`: first candidate with `vid 0x258a, pid 0x010c, interface 1`; otherwise if any `vid 0x3554 pid 0xfa09` present → `NotConnected` (CLI explains "only the 2.4G receiver is plugged in"); otherwise `NotConnected`.
  - `map_open_error`: message containing `"Permission denied"` or `"EACCES"` (case-insensitive) → `PermissionDenied(msg)`; else `Hid(msg)`.
  - `Error::NotConnected` Display: `"AULA F75 not found on USB. Connect the USB-C cable and set the switch to wired. (Settings can't be written over 2.4G or Bluetooth.)"`
  - `Error::PermissionDenied` Display: `"No permission to talk to the keyboard. Install the udev rule: sudo cp packaging/linux/70-keyknob.rules /etc/udev/rules.d/ && sudo udevadm control --reload && sudo udevadm trigger, then replug the cable."`
  - Test support (`tests/support/mock.rs`): `MockTransport { pub sent: Vec<Vec<u8>>, pub replies: VecDeque<Vec<u8>>, pub fail_sends: usize }` (fails the next N sends) and `NoSleep` (records total ms slept).
  - udev rule: `KERNEL=="hidraw*", ATTRS{idVendor}=="258a", ATTRS{idProduct}=="010c", TAG+="uaccess"` and the same for `3554:fa09`.

- [ ] **Step 1: Write the failing tests**

```rust
#[test] fn picks_wired_interface_1() {
    let c = vec![cand(0x258a,0x010c,0,"/a"), cand(0x258a,0x010c,1,"/b")];
    assert_eq!(select_device(&c).unwrap(), "/b");
}
#[test] fn dongle_only_is_not_connected() {
    let e = select_device(&[cand(0x3554,0xfa09,1,"/d")]).unwrap_err();
    assert!(matches!(e, Error::NotConnected)); assert!(e.to_string().contains("USB-C cable"));
}
#[test] fn permission_errors_point_to_udev_rule() {
    let e = map_open_error("hidapi: Permission denied (13)");
    assert!(matches!(e, Error::PermissionDenied(_))); assert!(e.to_string().contains("70-keyknob.rules"));
    assert!(matches!(map_open_error("other"), Error::Hid(_)));
}
```

- [ ] **Step 2: Run** `cargo test -p keyknob-core --test transport`. Expected: FAIL.
- [ ] **Step 3: Implement** `transport.rs` (`HidTransport::open` enumerates via `hidapi::HidApi`, builds `DevCandidate`s, calls `select_device`, opens by path, maps errors with `map_open_error`), the mock and the rule. Add `hidapi = "2"` to core.
- [ ] **Step 4: Run** the same. Expected: 3 passed. `cargo build` succeeds (hidapi links against libudev).
- [ ] **Step 5: Commit** `git commit -m "feat(core): HID transport, device selection, udev rule"`

---

### Task 5: Keyboard: timed reads and verified layer writes

**Files:**
- Create: `crates/core/src/keyboard.rs`
- Test: `crates/core/tests/keyboard.rs`

**Interfaces:**
- Consumes: `frame::*`, `Layer`, `LedBlock`, `FeatureTransport`, `Sleeper`, mock.
- Produces:
  - `pub struct Keyboard<T: FeatureTransport, S: Sleeper> { .. }`, `Keyboard::new(t: T, s: S)`
  - `pub fn read(&mut self, cmd: u8, sub: u8) -> Result<Vec<u8>, Error>`: send `encode_read_request`, sleep 20, `get_feature` into a 520-byte buffer with `[0]=0x06`, `decode_reply`.
  - `pub fn write(&mut self, cmd: u8, sub: u8, payload: &[u8]) -> Result<(), Error>`: per packet: sleep 20, send; on error sleep 70 and retry, max 3 attempts total, then return the last error.
  - `pub fn read_layer(&mut self, layer: u8) -> Result<Layer, Error>` (cmd 0x03, `Layer::parse`, `check_sane`); `layer > 3` → `BadLayer`.
  - `pub fn read_led(&mut self) -> Result<LedBlock, Error>` (cmd 0x04).
  - `pub fn write_layer_verified(&mut self, new: &Layer) -> Result<(), Error>`: (1) `read_layer(new.index)` as `before` (fails → nothing written); (2) `write`; (3) `read_layer` again; if bytes ≠ `new`, write `before` back, re-read, return `VerifyFailed{layer, restored}` where `restored` says whether the re-read matched `before`.

- [ ] **Step 1: Write the failing tests** (mock replies are 520-byte buffers built by a helper `reply(cmd, &payload)`).

```rust
#[test] fn read_layer_sends_request_and_parses() {
    let mut kb = kb_with(vec![reply(0x83, &base())]);
    let l = kb.read_layer(0).unwrap();
    assert_eq!(&kb.t().sent[0][..3], &[0x06, 0x83, 0x00]);
    assert_eq!(l.get(0).to_bytes(), [0,0,0,0x29]);
}
#[test] fn garbled_reply_means_no_write() {
    let mut kb = kb_with(vec![reply(0x84, &base())]);
    let mut l = Layer::parse(0, &base()).unwrap(); l.set(120, Action::Disabled, false).unwrap();
    assert!(kb.write_layer_verified(&l).is_err());
    assert_eq!(kb.t().sent.len(), 1); // only the read request
}
#[test] fn verified_write_happy_path() {
    let mut l = Layer::parse(0, &base()).unwrap(); l.set(120, Action::parse("key:f14").unwrap(), false).unwrap();
    let mut kb = kb_with(vec![reply(0x83,&base()), reply(0x83, l.as_bytes())]);
    kb.write_layer_verified(&l).unwrap();
    let w = &kb.t().sent[1]; assert_eq!(&w[..8], &[6,3,0,0,1,0,0,2]); assert_eq!(&w[8+480..8+484], &[0,0,0,0x69]);
}
#[test] fn readback_mismatch_restores() {
    let mut l = Layer::parse(0, &base()).unwrap(); l.set(120, Action::Disabled, false).unwrap();
    let mut kb = kb_with(vec![reply(0x83,&base()), reply(0x83,&base()), reply(0x83,&base())]);
    let e = kb.write_layer_verified(&l).unwrap_err();
    assert!(matches!(e, Error::VerifyFailed{layer:0, restored:true}));
    assert_eq!(&kb.t().sent[3][8..8+512], &base()[..]); // the restore write
}
#[test] fn write_retries_three_times() {
    let mut kb = kb_with(vec![]); kb.t_mut().fail_sends = 2;
    kb.write(0x03, 0, &[1;512]).unwrap();
    kb.t_mut().fail_sends = 3;
    assert!(kb.write(0x03, 0, &[1;512]).is_err());
}
```

- [ ] **Step 2: Run** `cargo test -p keyknob-core --test keyboard`. Expected: FAIL.
- [ ] **Step 3: Implement** `keyboard.rs` (add `t()`/`t_mut()` accessors, `#[doc(hidden)]`).
- [ ] **Step 4: Run** the same. Expected: 5 passed.
- [ ] **Step 5: Commit** `git commit -m "feat(core): keyboard reads and verified layer writes"`

---

### Task 6: Backups and the `keyknob` CLI

**Files:**
- Create: `crates/core/src/backup.rs`, `crates/cli/Cargo.toml`, `crates/cli/src/main.rs`
- Test: `crates/core/tests/backup.rs`

**Interfaces:**
- Consumes: `Keyboard`, `Layer`, `LedBlock`, `Action`, `HidTransport::open`.
- Produces:
  - `#[derive(Serialize, Deserialize)] pub struct Backup { pub format: u32 /* =1 */, pub created: String /* RFC 3339 */, pub layers: Vec<String> /* 4 × hex of 512 B; "" if unreadable */, pub led: String /* hex of 128 B */ }`
  - `Backup::take<T,S>(kb: &mut Keyboard<T,S>) -> Result<Backup, Error>`: layers 0..3 (a failing layer 1..3 is stored as `""`; layer 0 failing is an error), LED block.
  - `Backup::save(&self, path) / Backup::load(path) -> Result<Backup, Error>`; load rejects `format != 1` and hex of wrong length.
  - `Backup::restore<T,S>(&self, kb) -> Result<(), Error>`: `write_layer_verified` for every non-empty layer (LED not restored in Plan 1).
  - CLI (clap derive), every command except `backup`/`restore`/`set` is read-only:
    - `keyknob probe [--out report.txt]`: auto-backup to `~/.local/share/keyknob/backup-<timestamp>.keyknob.json` (platform data dir via `dirs` crate) if no backup exists there yet; print for layers 0..3 each non-`Disabled` slot as `L<layer> slot <n>: <hex> <describe>`; print **knob candidates**: slots on any layer holding Consumer `0xe9`, `0xea` or `0xe2`; print **modifier encoding**: slots on layer 0 that are `Key` with `usage` in `0xe0..=0xe7` *or* `usage == 0 && mods != 0`; print LED effect, sleep code, firmware-mode flag; write the whole output to `--out` too.
    - `keyknob backup <file>`, `keyknob restore <file>`
    - `keyknob get <layer> <slot>`
    - `keyknob set <layer> <slot> <spec> [--force]`: reads layer, `set`, `write_layer_verified`; prints before → after.
  - Exit codes: 0 ok, 2 `NotConnected`/`PermissionDenied`, 1 everything else; errors print their Display text only.

- [ ] **Step 1: Write the failing tests** for `Backup` with the mock: `take` then `save`/`load` round-trips byte-exact; `load` of `{"format":2,…}` fails; `restore` issues one verified write per non-empty layer (count write packets in `sent`).
- [ ] **Step 2: Run** `cargo test -p keyknob-core --test backup`. Expected: FAIL.
- [ ] **Step 3: Implement** `backup.rs`, then the CLI.
- [ ] **Step 4: Run** `cargo test --workspace && cargo clippy --workspace -- -D warnings`. Expected: all pass, no warnings. `cargo run -p keyknob -- --help` lists the five commands.
- [ ] **Step 5: Commit** `git commit -m "feat: backups and keyknob CLI"`

---

### Task 7: Phase 0 on the real board (manual, with the owner)

Gate for Plans 2–7. Owner present; the keyboard on the USB-C cable, switch on wired.

**Files:**
- Create: `docs/superpowers/specs/2026-11-14-phase0-findings.md`

- [ ] **Step 1: Install the udev rule** (owner runs: `! sudo cp ~/keyknob/packaging/linux/70-keyknob.rules /etc/udev/rules.d/ && sudo udevadm control --reload && sudo udevadm trigger`), replug. Expected: `ls -l /dev/hidraw*` shows an ACL (`+`) on the keyboard's nodes.
- [ ] **Step 2: Probe.** `cargo run -p keyknob -- probe --out phase0-probe.txt`. Expected: backup file created; layer 0 slot 0 is `00000029 Esc`; end markers fine. If the read fails or looks wrong, stop: record the raw bytes and do not write anything.
- [ ] **Step 3: Record** in the findings doc: which layers read, knob candidate slots, how Alt/Win are encoded, LED effect/sleep/mode flag values, anything `Unknown`.
- [ ] **Step 4: Knob test write.** For one knob candidate slot: `keyknob set 0 <slot> key:f14`; owner turns the knob while `sudo evtest` (or `wev`) shows events. Expected: `KEY_F14`. Then `keyknob set 0 <slot> consumer:0x00e9` (or `keyknob restore <backup>`) and confirm volume works again. Repeat for the other direction and for the press.
- [ ] **Step 5: Mac mode check.** Find the firmware OS-mode key combo (from the probe's `Firmware(0x1a)` slot, or the manual), switch to Mac mode, re-run `probe` to a second file, `diff` the two, then switch back. Record what changed (Win/Alt swap? top row?).
- [ ] **Step 6: Commit** the findings doc (not the probe output or backups: personal data, gitignored) and summarize to the owner what it changes for Plans 2–7.
