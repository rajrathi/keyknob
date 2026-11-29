# Handoff (2026-11-29): continue on the Mac

Written for the next Claude Code session, which runs **on the owner's Mac mini** so it can run
Keyknob, read its output and watch what the knob sends. The previous sessions ran on the
owner's Linux PC, where macOS code could only be type-checked.

## State

- Branch **`plan8-knob-mac`** (from `plan6-macos`), pushed. Not merged into `main`
  (`main` = Plans 1–2; Plans 3–8 wait for hardware tests).
- **v0.2.0** released (GitHub pre-release, universal DMG); the Homebrew tap
  (`rajrathi/homebrew-keyknob`) points at 0.2.0. The owner installed it with
  `brew upgrade --cask keyknob`.
- Plan 8 = knob on the Mac: Space left/right and Previous/Next app (⌘Tab) actions on
  any row, a ⌘ row, per-app actions. Design:
  `docs/superpowers/specs/2026-11-29-knob-mac-features-design.md`, plan:
  `docs/superpowers/plans/2026-11-29-plan8-knob-mac-features.md`.
- Tests: `cargo test --workspace`, `npm test`, `npm run build` all pass (on Linux).

## Open problem #1: the knob turn shows nothing on 0.2.0

Owner report, right after installing 0.2.0: "rotating knob is not showing anything".
Not yet known: whether the Knob tab's "Knob helper" card says Running or asks for
Accessibility, and whether the volume changes at all. Ask/check these first.

Suspects, most likely first:
1. **Accessibility trust lost after the update.** Releases are signed with one fixed
   self-signed certificate (since 0.1.2) so it *should* survive, but check the Knob tab.
   Fix: Allow… → toggle Keyknob off/on in System Settings › Privacy › Accessibility.
2. **Something in the 0.2.0 event-tap changes** (`crates/knob/src/macos/mod.rs`):
   - the tap mask now includes `kCGEventFlagsChanged`;
   - a new `keyknob-frontmost` thread calls `NSWorkspace.frontmostApplication` every 250 ms
     from a background thread (`macos/apps.rs`); if that misbehaves off the main thread,
     move it to the main thread or use `NSWorkspaceDidActivateApplicationNotification`;
   - the worker thread now loops on `recv_timeout(100 ms)`, calls `Switcher::tick` with
     `CGEventSourceFlagsState`, and posts switcher keys. If the worker died, actions that
     the tap dropped would silently never run (Normal = volume passes through, so a
     fully silent knob on Normal points at the tap/permission instead).
3. Karabiner: the knob turns are consumer volume keys; check in Karabiner-EventViewer that
   they still arrive (Bluetooth needs the "modify events" device entry Keyknob adds).

How to look, on the Mac:
- Run from source with logs: `npm install && npx tauri dev` (quit the installed Keyknob
  first; only one copy should run). Accessibility must then be granted to the dev binary /
  Terminal.
- `log stream --predicate 'process CONTAINS "keyknob"' --level debug` for crashes/denials.
- Bisect: `git checkout v0.1.3 && npx tauri dev` — if the knob works there, the cause is in
  `v0.1.3..v0.2.0` (`git log --oneline v0.1.3..v0.2.0`).
- The logic is unit-tested without macOS (`crates/knob/tests/{mac,switcher,rules}.rs`); the
  untested part is the glue in `crates/knob/src/macos/`.

## Open problem #2: keyboard lighting is off, Fn+↑ does nothing (Mac, Bluetooth)

Not a Keyknob bug: Fn combos are handled inside the keyboard's firmware. Factory Fn layer:
Fn+↑/↓ = brightness, Fn+←/→ = speed (they don't turn an "Off" effect on); Fn+\ and
Fn+Left Shift are lighting keys (`08 00 00 00` / `08 00 00 01`, exact meaning not decoded).
Suggested to the owner: try Fn+\ and Fn+Left Shift; plug in the cable (battery saving on
Bluetooth?); a ~3 s knob hold toggles the firmware's knob-lighting mode. If still off: cable
in, Keyknob › Lighting tab, read the effect/brightness (effect 0 = Off). Never suggest
Fn+Esc (factory reset). Owner hasn't reported back.

## Owner checks still pending for Plan 8 (after #1 is fixed)

See `packaging/macos/README.md` › "Knob: Spaces, app switcher, per-app actions":
⌃ + turn moves Spaces; ⌘ + turn switches apps (release ⌘ picks); ⌥/Normal switcher picks
~0.8 s after the last turn or on knob press; per-app (Safari Normal = Scroll); ⌘ never stuck.

## Calls made in Plan 8 that hardware may overturn

1. Keyknob's own ⌘ down/up are posted as **flags-changed** events (`CGEventSetType`), like a
   real ⌘. If the switcher doesn't open/close, try plain key-down/up events.
2. Space keys: kVK 0x7b/0x7c with flags Control + Fn (0x800000) + NumericPad (0x200000),
   none of the user's held modifiers.
3. Frontmost app polled every 250 ms (first turn after an app switch may use the old app).
4. Turning knob actions off from the tray closes an open switcher on the next tapped event
   (10 s cap otherwise).
5. For 150 ms after Keyknob's ⌘ up (`CMD_SETTLE`), a ⌘ in the flags is treated as Keyknob's.

Deferred minors: quitting in the exact moment the switcher opens could post ⌘ down after
Keyknob's release (`release_keys` vs a queued job); `platform()`'s doc comment sits above
`knob_running_apps` in `crates/app/src/main.rs`.

## Releasing (unchanged)

`git tag vX.Y.Z && git push origin vX.Y.Z` → wait for "Release (macOS)" → run
`./packaging/macos/bump-cask.sh X.Y.Z` with `GH_TOKEN` for an account that can push the tap.
Bump `version` in `Cargo.toml` and `crates/app/tauri.conf.json` first. Keep the keyboard in
Windows mode (Fn+W) on the Mac: Mac mode drops the knob press over Bluetooth.

## Owner preferences worth keeping

- Settings must not flow between computers: Mac-only changes live on the Mac (Karabiner
  rule + `~/Library/Application Support/keyknob/`), nothing Mac-specific on the keyboard.
- Plain language, short answers; the owner chooses features, Claude makes the technical calls.
- The owner's private notes file `NOTES-FOR-YOU.md` is git-ignored; ask the owner to copy it
  from the Linux PC if you need the older history.
