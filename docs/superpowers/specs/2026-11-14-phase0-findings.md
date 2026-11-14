# Phase 0 findings (owner's AULA F75 Pro, USB-C, 2026-11-14)

Probed with `keyknob probe` (read-only) and hidraw input captures; the knob
test writes were verified and restored by `keyknob set`.

## Transport

- Wired config interface: `258a:010c` interface 1 (`/dev/hidraw12` here),
  feature report `0x06`, 520 bytes. Works with the `uaccess` udev rule.
- **Read requests must carry the wanted length in bytes 6-7.** With length 0
  the board answers an 8-byte echo of the header. Fixed in `frame.rs`.
- Layer writes (`cmd 0x03`) and read-back verification work.

## Layers

- Layer 0 = base, layer 1 = Fn, layers 2-3 = all zero apart from the end marker.
- 80 keys on layer 0, same matrix indices as the plain F75 (Esc = 0, Fn = 53).
- **Modifiers are a mods bitmask with usage 0**: LCtrl `00 01 00 00`,
  LShift `00 02 00 00`, LAlt `00 04 00 00`, LWin `00 08 00 00`,
  RCtrl `00 10 00 00`, RShift `00 20 00 00`. No RAlt/RWin keys on this board.
- Slots 75/76 hold `0x32`/`0x64` (ISO keys, not physically present on ANSI).
- Fn layer: Fn+Q/W/E = Android/Windows/macOS mode (`07 00 00 19/18/1a`),
  Fn+1/2/3 = Bluetooth 1/2/3, Fn+` = 2.4G, Fn+Esc = factory reset,
  Fn+Win = Win lock, Fn+F10/F11/F12 = Mute/Vol-/Vol+, several `08 xx yy zz`
  lighting functions (to decode in Plan 5).

## Knob

| Action | What arrives | Configurable on the board? |
|---|---|---|
| Turn left | Consumer Volume Down `0xEA` (hidraw report 2) | **No**, hard-wired in firmware |
| Turn right | Consumer Volume Up `0xE9` | **No** |
| Press | Consumer Mute `0xE2` by default | **Yes: layer 0 slot 84** (`07 00 00 1d`). Set to F15, the press sent F15 (`0x6a`); the turns were unaffected |
| Hold ~3 s | firmware enters its own backlight mode, LED block `0x1a` = 1, vendor input report `06 0a 07 00 10 00 00 00`; holding again leaves it | (flag is in the LED block) |

Consequence for the design: the F13/F14/F15 plan holds for the **press
only**. The turns must be intercepted on the host (the spec's fallback path):
the helper swallows Volume Up/Down when a knob rule says something else, and
lets them through when the rule is "volume", which keeps the OS's own
volume pop-up. With the helper off, the turns still change the volume.

Caveat: Fn+F11/F12 send the same codes as the knob turns. Plan 3 decides
whether to remap them on the board (e.g. to F21-F23, re-emitted by the
helper) or treat them as knob turns.

## LED block

`effect 1` (Fixed on), sleep code 2 (60 s), firmware-mode flag at `0x1a`
confirmed (0 normal, 1 knob-backlight mode).

## Mac mode (Fn+E / Fn+W)

Captured on the boot keyboard interface (`hidraw11`, modifier byte):

| Physical key | Windows mode (Fn+W) | Mac mode (Fn+E) |
|---|---|---|
| Win | `0x08` LGUI (Command on a Mac) | `0x04` LAlt (Option) |
| Alt | `0x04` LAlt (Option) | `0x08` LGUI (Command) |

- Mac mode swaps Win/Alt so the bottom row reads Control, Option, Command,
  like an Apple keyboard. It is a runtime firmware state: the stored layers
  and LED block did not change.
- Switching mode sends the same vendor input report as the knob hold
  (`06 0a 07 00 10 00 00 00`), so the helper can notice mode changes.
- Not checked: whether Mac mode also changes the top row, and whether the mode
  survives a replug.

Consequence for the design: the "Mac layout" preset is optional; Fn+E is the
primary answer, and the preset is for people who want the swap stored in the
keymap itself. The Globe key plan (F16 + Karabiner rule) is unchanged.
