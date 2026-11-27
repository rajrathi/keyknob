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

### Option B: Homebrew cask (once the repository is on GitHub)

```sh
brew tap kyokulabs/keyknob https://github.com/kyokulabs/keyknob
brew install --cask keyknob karabiner-elements
```

To publish a version, push a tag (`git tag v0.1.0 && git push --tags`).
`.github/workflows/release-macos.yml` builds a universal `.dmg` (Apple
Silicon and Intel), attaches it to a GitHub release, and updates
`Casks/keyknob.rb` with the new version and checksum.

Keyknob is ad-hoc signed, not notarized (that needs a paid Apple developer
account). The cask removes the download quarantine so macOS opens it.

## First run

1. **Karabiner-Elements**: open it once and allow what it asks for (its
   driver extension, and Input Monitoring for `karabiner_grabber`).
2. **Keyknob → Mac keys tab**, with the USB-C cable plugged in:
   - *Key to use as Globe*: **Fn** (recommended). The keyboard's own Fn
     (lighting, Bluetooth, Mac mode) moves to **Right Ctrl**.
   - **Write to the keyboard**.
   - **Turn on Keyknob's Globe rule**. This adds one rule to Karabiner:
     F16 from this keyboard (cable, 2.4G, Bluetooth IDs) becomes fn.
3. **Command and Option**: press **Right Ctrl+E** (or Fn+E if you kept Fn).
   The keyboard's Mac mode makes the bottom row read Control, Option,
   Command. Right Ctrl+W goes back to Windows mode.
4. **Keyknob → Knob tab → Allow…**: turn Keyknob on under Accessibility
   (and Input Monitoring if macOS asks). The knob helper starts by itself a
   few seconds later.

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
| Knob tab asks for Accessibility after an update | A new build has a new signature: turn Keyknob off and on again under Accessibility |
| Globe key does nothing | Karabiner-Elements → EventViewer: pressing the key should show `f16` from the F75. Check the rule is on (Complex Modifications) and "Modify events" is on for the keyboard (Devices) |
| Globe alone doesn't open the emoji picker | System Settings → Keyboard → "Press 🌐 key to" |

## Undo everything

- Keyknob → Mac keys → **Undo (put these keys back)** restores the keys from
  Keyknob's first backup of the keyboard.
- Keyknob → Mac keys → **Turn the rule off** removes only Keyknob's rule
  from Karabiner (a copy of your `karabiner.json` from before Keyknob first
  touched it is in `~/.config/karabiner/karabiner.json.keyknob-backup`).
- `brew uninstall --cask keyknob`, or delete `/Applications/Keyknob.app`.
