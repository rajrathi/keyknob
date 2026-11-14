# Keyknob: a cross-platform configurator for the AULA F75 Pro

Date: 2026-11-14
Status: approved by the owner 2026-11-14 (including the macOS keys section)

## Intent

The AULA F75 Pro's only official software is a Windows-only driver. The owner
wants something like VIA: one app, the same on macOS, Windows and Linux, to
remap keys, record macros and set the usual "gaming keyboard" options, and
above all to get far more out of the knob than the firmware allows.

The keyboard runs SinoWealth firmware, not QMK, so VIA can't talk to it. Its
vendor protocol has been recovered by others (see Prior art), and that is what
this app speaks.

## Goals

1. **Key remapping on the keyboard itself**, base and Fn layers: any key,
   modifier combo, media key, mouse button, macro, or firmware function (OS
   mode, Win-lock, BT channel, etc.). Saved on the board, so it works on any
   computer with no software running.
2. **On-board macros**: record or type a sequence of key presses with delays,
   assign it to a key, choose play-once / repeat-while-held / toggle.
3. **Knob customization via a background helper**: the knob's turn left, turn
   right and press trigger host-side actions (system volume, scroll, zoom,
   screen brightness, media scrub, tab switching, any key combo, run a
   command), with **per-application overrides** where the OS allows it, and
   optional modifiers (e.g. "turn while holding Shift" = a different action).
4. **Usual extras**: lighting effects (18 hardware modes, brightness, speed,
   colour), per-key RGB painting, sleep timeout, profiles (save/load the full
   keyboard state, export/import as a file), restore factory keymap, battery
   level if the board reports it.
5. **"Remap per OS"**: a profile can be tied to an OS, and the app offers the
   firmware's own Windows/macOS/Linux mode switch as a key function.

## Non-goals (v1)

- QMK-only features the firmware can't do: tap-hold, combos, leader keys,
  more than the board's layers. (They could later be done in the helper.)
- Writing settings over 2.4 GHz or Bluetooth. Config writes go over the USB-C
  cable; the helper's knob handling works on every connection, because it only
  listens to keys the OS receives.
- Live/streamed lighting effects and audio-reactive lighting.
- Flashing firmware, or supporting other AULA models (the protocol layer
  should not make that hard, but it isn't a goal).

## Anti-goals (failure even if it "works")

- **Bricking or scrambling the keyboard.** Every write is preceded by a read
  and a sanity check, and the app keeps an automatic backup of the board's
  state taken before its first write.
- Knob that's dead or broken when the helper isn't running, with no way back
  (see the knob design: there's always a one-click "knob = plain volume" mode).
- A heavy, always-hungry background process. The helper should idle at ~0% CPU
  and a few tens of MB.
- Needing the official Windows driver for anything.

## Constraints and facts

From the owner's machine (Linux, Pop!_OS kernel 7.0):

| USB ID | What | Use |
|---|---|---|
| `258a:010c` "BY Tech Gaming Keyboard" | keyboard over USB-C | config read/write: interface 1, feature report `0x06` (519 B + id) |
| `3554:fa09` "Compx 2.4G Wireless Receiver" | its 2.4G dongle | vendor report `0x13` (19 B); read-only for config (writes reported to work for keymap in one project and not at all in another; treat as unsupported) |

Protocol facts (from the prior-art projects, to be re-verified on this board):

- Wired packet: `[0x06, cmd, sub, 0, total, index, len_lo, len_hi, payload≤512]`;
  reads send `cmd|0x80` then GetFeature 520 bytes. 20 ms between packets.
- Wired commands: key matrix `0x03` (sub = layer), LED settings `0x04`, macro
  buffer `0x05`, per-key LED `0x06`, RGB table `0x0a`, reset `0x11`.
- Key matrix: 128 slots × 4 bytes per layer, last slot `00 00 5a a5`.
  Slot codes: `00 mods 00 usage` (key), `02 00 hi lo` (consumer),
  `03 mode count idx` (macro), `05 btn` (mouse), `07 .. .. fn` (firmware
  function: Win-lock, OS mode, BT channel, 2.4G…), `0d` (Fn).
- Macro buffer: table of `[addr u16, size u16]`, then per macro a UTF-16LE name
  and 4-byte events `[(type<<4)|up<<7|delay_hi, delay_mid, delay_lo, code]`.
- LED settings: 128-byte block ending `5a a5`; effect id at 0x0a, sleep at
  0x18, per-slot brightness/speed/colour from 0x3a.
- Long-pressing the knob (~2 s) puts the firmware in its own "knob controls
  backlight" mode (flag at LED block 0x1a); it never leaves on its own.

Platform constraints that shape the helper:

- **Hearing the knob globally**: Windows low-level keyboard hook; macOS
  `CGEventTap` (needs Input Monitoring permission); Linux reads `/dev/input`
  (evdev) directly, since Wayland gives apps no global key access (needs a udev
  rule, shipped anyway for the hidraw node).
- **Doing actions**: synthetic scroll/keys via `enigo` on Windows/macOS/X11,
  `/dev/uinput` on Linux Wayland. Screen brightness is per-OS and best-effort
  (laptop panel via OS API; external monitors via DDC/CI).
- **Per-app detection**: easy on Windows, macOS and X11. On Wayland it depends
  on the desktop (GNOME, KDE, COSMIC each differ); best-effort, falls back to
  the global knob profile.
- macOS builds will show an "unidentified developer" warning unless signed and
  notarized (needs an Apple developer account; out of scope for v1).

## Approaches considered

| | Approach | Trade-off |
|---|---|---|
| **A (chosen)** | **One Tauri desktop app**: Rust core (hidapi, protocol, helper) + web UI, with a tray icon running in the background | One install does config and knob; works without a browser. Needs a build per OS, the udev rule on Linux, and signing for a clean macOS install. |
| B | WebHID web configurator + separate native knob helper | Configurator needs no install, but Chrome/Edge only, two programs to keep in sync, and the helper must be installed anyway. |
| C | CLI + config file | Fastest to build, but no visual keyboard; not the VIA-like experience asked for. |

The owner picked A: the helper is needed anyway, so the configurator lives in
the same install.

## Design

### Shape

```
keyknob (one Tauri app, one process)
├── core/            Rust library, no UI
│   ├── transport    hidapi; finds 258a:010c iface 1 (and the dongle, read-only)
│   ├── protocol     packet framing, read/write of matrix, macros, LED, reset
│   ├── model        Keymap, Macro, Lighting, Profile (serde, versioned JSON)
│   └── safety       read-before-write, sanity checks, auto-backup
├── helper/          knob engine: input listener → action router → actions
│   ├── listen_{win,mac,linux}
│   ├── focus_{win,mac,x11,wayland*}   active-app detection
│   └── act_{...}    volume, scroll, keys, brightness, media, command
└── ui/              web UI (TypeScript, Svelte or plain TS — builder's call)
    ├── Keymap       visual F75 layout, click a key → pick its new function
    ├── Macros       record / edit / assign
    ├── Knob         global + per-app action table, live "turn the knob" test
    ├── Lighting     effects + per-key paint
    └── Settings     sleep, profiles, backup/restore, factory reset, startup
```

The app starts at login (optional) into the tray. Closing the window keeps the
helper running; "Quit" in the tray stops everything.

### The knob, in detail

Phase 0 (see `2026-11-14-phase0-findings.md`) found:

- **Press** = layer 0 slot 84 (`07 00 00 1d` by default, sends Mute).
  Rewritable: set to F15, the press sends F15 and the turns are unaffected.
- **Turns** are hard-wired in firmware to Volume Down / Volume Up. No slot.

So the knob works like this:

1. The app writes **F15** into slot 84. The helper hears F15 without having
   to block anything.
2. The helper **intercepts Volume Up/Down** for the turns: when the active
   rule maps a turn to something other than volume, it swallows the event
   and runs the action; when the rule is "volume", it lets the original event
   through, so the OS shows its own volume pop-up.
   - Linux: grab only this keyboard's consumer-control evdev node
     (`EVIOCGRAB`) and re-emit the other media keys through uinput.
   - Windows: low-level keyboard hook swallowing `VK_VOLUME_UP/DOWN` (shown
     to work by the sister project). It can't tell which keyboard sent them.
   - macOS: event tap on system-defined media key events. Same limitation.
   - Fn+F11/F12 send the same codes as the turns. Plan 3 decides between
     remapping them on the board (F21-F23, re-emitted as real volume by the
     helper) and treating them as knob turns.
3. **Helper off = safe:** the turns still change the volume. A "Plain knob"
   button writes `07 00 00 1d` back into slot 84 so the press mutes again.
   The helper watches for the firmware's long-press backlight mode (LED block
   `0x1a`, plus the vendor input report `06 0a 07 00 10…`) and can turn it
   off, as an option.

Knob config is a list of rules, evaluated top to bottom:

```json
{ "app": "firefox", "mods": [], "left": "key:ctrl+shift+tab",
  "right": "key:ctrl+tab", "press": "key:ctrl+w" }
{ "app": "*", "mods": ["shift"], "left": "brightness:-5", "right": "brightness:+5" }
{ "app": "*", "mods": [], "left": "volume:-2", "right": "volume:+2", "press": "mute" }
```

Built-in actions: volume ±n / mute, scroll vertical/horizontal ±n, zoom,
brightness ±n, media (next/prev/play, seek), key combo, type text, run
command, switch knob "mode" (cycle between a user-defined list of rule sets,
with a small on-screen note showing the current mode).

### Keymap and macros

- The UI shows the F75 layout (geometry from the vendor KB.ini, as in the
  prior-art projects), a layer switch (Base / Fn), and a picker grouped by:
  keys, modifiers+key, media, mouse, macros, firmware functions, "disabled".
- Writes: read the layer → check Esc reads `00 00 00 29` and the end marker →
  patch → write → read back and compare. Any mismatch stops and offers restore
  from backup.
- Macros: record live from the keyboard (helper captures key down/up with
  timing) or edit as a list of steps; play mode once / while held / toggle.
  Buffer capacity 4 KB; the UI shows space used.

### macOS keys (Control, Command, Option, Fn/Globe)

What macOS sees from the F75's bottom row: Ctrl → Control, Win → Command,
Alt → Option, Fn → nothing (the firmware keeps Fn for its own layer switch).
So Command and Option sit in swapped positions compared with an Apple
keyboard.

- **Command/Option swap**, offered two ways:
  1. The firmware's own Mac mode, **Fn+E** (Fn+W back). Phase 0 confirmed
     it swaps Win/Alt at runtime without touching the stored keymap, so the
     row reads Control, Option, Command. This is the default answer.
  2. A one-click "Mac layout" preset in the keymap editor: Win slot → Option,
     Alt slot → Command, plus an optional Caps Lock → Control. Stored on the
     board. Phase 0 also records how the board encodes a bare modifier key
     (read the existing Alt/Win slots) so the preset writes the same form.
- **One keymap on the board at a time.** For people who move the keyboard
  between a Mac and another computer, the UI offers: (a) the firmware OS-mode
  key, (b) putting the Mac layout on the Fn layer, or (c) an OS-tied profile
  the app writes automatically when it starts on a Mac with the cable
  connected.
- **Real Globe/Fn key (via Karabiner-Elements).** macOS only accepts the Globe
  usage from Apple-ID keyboards, so it needs a virtual HID driver; Apple only
  grants that entitlement to approved developers, so Keyknob does not ship its
  own. Instead:
  1. The user picks a physical key to be Globe (the Fn position, Caps Lock or
     right Ctrl). Keyknob writes **F16** into that slot; if the Fn position is
     chosen, the firmware Fn function moves to another key the user picks.
  2. Keyknob detects Karabiner-Elements, and offers to install it if missing
     (link + steps; it does not install it silently), then installs a
     Karabiner "complex modification" rule: `F16 → fn`, limited to this
     keyboard's vendor/product ID. Karabiner handles Globe+key combos, holding
     and repeat.
  3. The Globe rule and the Mac layout are independent: either works alone.
  Not done: driving Karabiner's VirtualHIDDevice directly without the
  Karabiner app (it would mean grabbing and re-emitting the whole keyboard).
- **Top-row Mac functions.** Brightness, volume and media use standard
  consumer codes on the board. Mission Control, Launchpad, Show Desktop,
  emoji picker and dictation are helper actions (they are unreliable as
  consumer codes from non-Apple keyboards), usable on keys (via F17–F24) and
  on the knob.

### Profiles and safety

- A profile = both layers + macros + lighting + sleep + knob rules, stored as
  versioned JSON in the OS config dir; export/import as a `.keyknob.json` file.
- On first connect the app reads the whole board and saves it as
  `backup-<date>.keyknob.json` before allowing any write.
- "Restore factory keymap" uses the reset command, behind a confirmation.

### Packaging

- Builds: `.msi` (Windows), `.dmg` (macOS, unsigned in v1), `.AppImage` and
  `.deb` (Linux). Linux ships a udev rule (hidraw for `258a:010c`/`3554:fa09`,
  read access to the keyboard's input node, `/dev/uinput`) and the app offers
  a one-click "fix permissions" step.
- macOS first run walks the user through Input Monitoring and Accessibility
  permissions.

## Phases

0. **Probe (spike, read-only first):** connect over USB-C, read both layers,
   the LED block and the macro buffer; confirm the protocol facts on this
   exact board; find the knob slots. Gate for everything else.
1. **Core + keymap UI:** transport, protocol, safety, backup, keymap editor.
2. **Knob helper:** F15 press + volume-key interception, listener + actions on Linux first (the
   owner's machine), then Windows and macOS; per-app rules.
3. **Macros.**
4. **Lighting, sleep, profiles, battery.**
5. **macOS keys:** Mac layout preset, OS-tied profiles, Globe via
   Karabiner, Mac helper actions.
6. **Packaging** for all three OSes.

## Prior art

- `trenbolone1122/aula-f75-linux`: F75 protocol recovered from the Windows
  driver with Ghidra; docs/PROTOCOL.md. **No license**, so we use its
  documented facts and write our own code.
- `xx12ek/aula-f99-pro-hub` (MIT): sister board with the same USB IDs; adds
  key-type table, firmware functions, knob/backlight mode, battery read.
- `cloudglides/aula-f75-linux-drivers` (MIT): WebHID configurator for the F75;
  useful cross-check.

## Left to the builder

- UI framework inside Tauri (Svelte vs plain TS), visual styling.
- Exact crates for input/output per OS (`rdev`/`evdev`/`enigo`/`windows-rs`/
  `core-graphics`), within the constraints above.
- Rule-file format details beyond the shape shown.
- Testing approach: the protocol layer must be unit-tested against captured
  packets; hardware tests are manual.

## Calls made by Claude (owner to check)

- App name "Keyknob" and location `~/keyknob`.
- Knob press via F15 in slot 84; knob turns by intercepting the volume keys
  (Phase 0 showed the turns can't be remapped on the board).
- Config writes over USB-C only; 2.4G/BT treated as read-only.
- Linux first for the helper, since that's the owner's machine.
- Tap-hold/combos left out of v1.
- Real Globe key via an F16 → fn rule in Karabiner-Elements (owner agreed),
  not a Keyknob-owned driver.
- Mac Mission Control/Launchpad/emoji/dictation as helper actions mapped
  through F17–F24 rather than raw consumer codes.
