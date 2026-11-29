# Keyknob on macOS

Use the AULA F75 Pro as a Mac keyboard with a real Globe (fn) key, the knob
helper, and the rest of Keyknob.

## Install

### Option A: build on the Mac (works today)

Needs Homebrew (<https://brew.sh>). In Terminal, on the Mac:

```sh
git clone <this repository> keyknob && cd keyknob
./packaging/macos/install-from-source.sh
```

The script installs Rust and Node with Homebrew if they're missing, builds
Keyknob, puts it in `/Applications`, installs Karabiner-Elements if it's
missing (`--no-karabiner` to skip), and opens Keyknob. Run it again to update.

### Option B: Homebrew

```sh
brew install --cask rajrathi/keyknob/keyknob karabiner-elements
```

The cask lives in the tap repository
[rajrathi/homebrew-keyknob](https://github.com/rajrathi/homebrew-keyknob).

To publish a version, push a tag (`git tag v0.2.0 && git push origin v0.2.0`).
`.github/workflows/release-macos.yml` builds a universal `.dmg` (Apple
Silicon and Intel) and attaches it to a GitHub release (a pre-release when
the tagged commit isn't on `main`). Then point the cask at it:

```sh
./packaging/macos/bump-cask.sh 0.2.0
```

(With a `TAP_TOKEN` secret, a token that can push to the tap repository, the
release workflow does this step itself.)

Keyknob isn't notarized (that needs a paid Apple developer account). From
0.1.2, releases are signed with one fixed self-signed certificate ("Keyknob
Self-Signed", kept as the `MACOS_CERT_P12` / `MACOS_CERT_PASSWORD` secrets),
so macOS keeps Keyknob's permissions across updates. Builds made with
`install-from-source.sh` are ad-hoc signed. The cask removes the download
quarantine so macOS opens it.

## How settings are split

| Where | What | Applies on |
|---|---|---|
| The keyboard | Base/Fn layer keys, macros, lighting, knob press = Mute or F15 | every computer |
| This Mac (Mac keys tab → Karabiner) | Command/Option swap, Globe keys, any other Mac-only key change | this Mac only |
| Each computer (Knob tab) | what the knob turns and press do | that computer only |

Keep the keyboard in **Windows mode** (Fn+W) everywhere; the Mac does its own
Command/Option swap. In the keyboard's Mac mode (Fn+E) the knob press doesn't
reach the computer over Bluetooth, and the swap would follow the keyboard to
Linux.

## First run

1. **Karabiner-Elements**: open it once and allow what it asks for (its
   driver extension, and Input Monitoring for `karabiner_grabber`).
2. **Keyknob → Mac keys tab**:
   - Tick **Swap Win and Alt**: the bottom row reads Control, Option, Command.
   - **Globe**: tick **Knob press** (good for taps: emoji picker, input
     source, dictation) and, for Globe+key shortcuts, **Caps Lock** or
     **Right Ctrl**. Knob press needs one keyboard setting (the press sends
     F15); the tab offers a button for it, with the USB-C cable plugged in.
     On Linux the press then does what Linux's Knob tab says (Mute by default).
   - Add any other Mac-only changes, then **Save and apply**.
3. **Keyknob → Knob tab → Allow…**: turn Keyknob on under Accessibility
   (and Input Monitoring if macOS asks). The knob helper starts by itself a
   few seconds later.

## Knob: Spaces, app switcher, per-app actions (0.2.0)

Keyknob → **Knob** tab. Each row says what the knob does while you hold a key
(Normal, ⇧, ⌃, ⌥, ⌘); any row can use these:

- **Space left / Space right**: moves one Space. Uses the Mac's own ⌃← / ⌃→
  shortcuts, so keep them on in System Settings › Keyboard › Keyboard
  Shortcuts › Mission Control ("Move left/right a space").
- **Previous / Next app (⌘Tab)**: the app switcher. It picks the app when you
  let go of the key you're holding, or about 0.8 s after the last turn if you
  aren't holding one; pressing the knob also picks.
- **Actions for:** pick an app (or **Add an app…** from the running ones) to
  give it its own actions. Cells left on "Same as All apps" follow All apps.

Checks:

- [ ] ⌃ row = Space left / right: ⌃ + turn moves between Spaces.
- [ ] ⌘ row = Previous / Next app: hold ⌘, turn, let go of ⌘ → that app comes forward.
- [ ] ⌥ (or Normal) row = app switcher: turn and stop → picks after ~0.8 s; turn then press → picks at once.
- [ ] Per-app: add Safari, set its Normal turns to Scroll; the knob scrolls in Safari and changes volume elsewhere.
- [ ] After each test, type a few letters: nothing behaves as if ⌘ were still held.

## Why Karabiner?

macOS only treats the Globe key as Globe when it comes from an Apple
keyboard. Karabiner-Elements (free, open source) sends keys through a
virtual keyboard that macOS sees as an Apple keyboard, so Globe+E (emoji),
Globe+F (full screen), Globe+arrows (Home/End/Page Up/Page Down),
Globe+Delete (forward delete) and "Press 🌐 key to…" all work. A virtual
keyboard driver of Keyknob's own would need an entitlement Apple only grants
to approved developers. macOS's built-in `hidutil` remapping reaches the fn
flag but, by most reports, not the full Globe behaviour.

With Karabiner, F1–F12 act like an Apple keyboard's top row (brightness,
Mission Control, media). Hold Globe for plain F1–F12, or turn on "Use F1,
F2, etc. keys as standard function keys" in System Settings → Keyboard.

## Troubleshooting

| What you see | What to do |
|---|---|
| "macOS blocked Keyknob from the keyboard" | System Settings → Privacy & Security → Input Monitoring → turn Keyknob on → Reconnect |
| "Another app is holding the keyboard" | Quit Karabiner-Elements from its menu-bar icon, change the setting, start it again |
| "macOS blocked Keyknob" / Knob tab asks for Accessibility after an update | Quit Keyknob, run `tccutil reset ListenEvent app.keyknob; tccutil reset Accessibility app.keyknob`, open Keyknob and allow again. From 0.1.2 on, releases are signed with one fixed certificate, so this is needed once (moving to 0.1.2) and not after later updates |
| Globe key does nothing | Karabiner-Elements → EventViewer: the knob press should show `f15` (Caps Lock `caps_lock`) from the F75. Check "Keyknob: Mac key changes" is on (Complex Modifications) and "Modify events" is on for the keyboard (Devices) |
| Works on cable and 2.4G, but not over Bluetooth | Over Bluetooth the F75 also reports itself as a mouse, and Karabiner leaves mice alone. Karabiner-Elements → Devices → "AULA-F75 5.0 KB" → turn on "Modify events". (Keyknob 0.1.3+ does this on Save and apply.) |
| Knob press mutes instead of Globe | The keyboard is in Mac mode: switch to Windows mode with Fn+W. Or the Karabiner rule isn't reaching it (see the Bluetooth row) |
| Command and Option are backwards | The keyboard is in Mac mode: press Fn+W |
| Holding the knob changed the backlight | The keyboard's own long-press mode (~3 s): hold it again to leave. Use Caps Lock or Right Ctrl as Globe for long holds |
| Globe alone doesn't open the emoji picker | System Settings → Keyboard → "Press 🌐 key to" |

## Undo everything

- Mac keys tab: untick everything and **Save and apply**: Keyknob's rule is
  removed from Karabiner (a copy of your `karabiner.json` from before Keyknob
  first touched it is in `~/.config/karabiner/karabiner.json.keyknob-backup`).
- Knob tab → **Make the knob press plain again** (the press sends Mute again).
- `brew uninstall --cask keyknob`, or delete `/Applications/Keyknob.app`.
