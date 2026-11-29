# Knob on the Mac: Spaces, app switcher, ⌘ row, per-app rules (design)

_2026-11-29. Owner-approved choices are marked (owner); the rest are Claude's calls._

## Why

The owner now uses the AULA F75 mostly on a Mac mini (Bluetooth, Karabiner
modifying it, keyboard in Windows mode). The knob today only has global
rows (Normal / Shift / Ctrl / Alt) and per-event actions like volume, scroll
and keys. The owner wants the knob to move around macOS: switch Spaces and
switch apps with a modifier held, and behave differently per app.

## Goals

1. **Switch Space** action: a knob turn moves one Space left / right.
2. **App switcher** action: knob turns step through the ⌘+Tab switcher.
3. **⌘ (Command) row** on the Knob tab on macOS, next to ⇧ / ⌃ / ⌥, with
   Mac labels. The owner wants to put Spaces / the switcher on whichever of
   ⌘, ⌥ or ⌃ they like (owner) — so both actions must work on every row,
   including Normal.
4. **Per-app rules** on macOS: an app can override any row; whatever it
   leaves blank comes from "All apps".

## Non-goals

- Globe + turn row (owner: dropped).
- Linux / Windows versions of the new actions and of per-app rules. On Linux
  the new actions are hidden in the UI and do nothing if present in
  `knob.json`; per-app rules are ignored (only `"*"` applies). Linux rows stay
  Normal / Shift / Ctrl / Alt.
- Presets per app (the owner didn't name apps; the user picks apps and actions).
- Fixing the Fn+arrow lighting question (firmware-side; handled in chat).

## Anti-goals (would be a failure even if it "works")

- **A stuck ⌘ key.** If Keyknob ever leaves its synthetic ⌘ held (switcher
  never closed, helper disabled mid-switch, app quit, config reload), every
  keypress becomes a shortcut. Every exit path must release it.
- Slowing the event tap: macOS disables taps that take too long, which would
  silently turn the knob back into plain volume. No blocking work (process
  spawn, window-server queries) inside the tap callback.
- Changing anything on the keyboard itself (settings must not flow between
  computers — owner, from Plan 6).

## Constraints (from the code today)

- macOS knob helper: one HID-level `CGEventTap` (`crates/knob/src/macos/mod.rs`)
  sees volume aux keys (= knob turns) and F15 (= knob press, unless Karabiner
  makes F15 Globe). Logic lives in platform-free `MacHub` (`machub.rs`) →
  `Runner` (`runner.rs`) → `KnobConfig::resolve` (`rules.rs`), so it's unit
  tested on Linux. Actions go over a channel to a worker thread that runs
  `MacOutput` (`macos/output.rs`), which posts events tagged `OWN_EVENT_TAG`.
- Modifiers: `mackeys::held(flags)` → `[shift, ctrl, option, command]`, mapped
  to `Mods { shift, ctrl, alt, win }`. Flags are post-Karabiner, so they mean
  what the Mac sees (Command = `win`).
- `knob.json` format 1: `rules: [{ app, mods, left, right, press }]`, `app`
  is `"*"` only today; actions are spec strings (`scroll:up:1`, `keys:ctrl+tab`).
  The UI (`ui/src/lib/knobForm.ts`, `ui/src/knob.ts`) only builds `"*"` rules
  and drops any rule whose mods include `win`.
- Knob press on the Mac may be Globe (Karabiner F15 → fn), in which case
  Keyknob never sees the press.

## Approaches considered (app switcher — the only open "how")

- **A. Keyknob holds ⌘ for you (owner picked).** First turn posts ⌘ down + Tab
  (switcher opens); later turns post Tab / ⇧Tab with ⌘ still down. It picks
  (posts ⌘ up) when the modifier the user was holding at the first turn is
  released; if none was held, ~0.8 s after the last turn; a knob press while
  open also picks. Works on any row, Normal included.
- **B. The user holds ⌘.** Only on the ⌘ row; turns post Tab under the
  user's own ⌘, releasing ⌘ picks. Simpler, but can't live on ⌥ / ⌃ / Normal.
- Dropped: Mission Control / Exposé style "next window" (not what ⌘+Tab is),
  and a fixed-timeout-only version of A (fights a user who holds a key).

## Design

### Actions (new spec strings, both platforms parse them)

| Spec | Describe | macOS does |
|---|---|---|
| `space:left` / `space:right` | Space left / right | posts ⌃← / ⌃→ with the flags a real arrow key carries (Control + Fn + NumericPad), and none of the user's other held modifiers (Claude's call: synthetic ⌃← often doesn't switch Spaces without the arrow-key flags) |
| `apps:next` / `apps:prev` | Next app / previous app | switcher step (below) |

Mac's own "Move left/right a space" shortcuts (⌃←/⌃→, on by default) must be
enabled; the Knob tab says so next to the action. On the knob press these
actions are allowed but odd; the UI offers them for turns only.

### Switcher (approach A)

- State: closed / open { release_on: modifier held at the first step, or none }.
- Step while closed: post ⌘ down, then Tab (or ⇧Tab for prev) with Command flag.
  Step while open: Tab / ⇧Tab with Command flag; reset the 0.8 s timer.
- **While open, every turn steps the switcher** (left = previous, right =
  next), whatever its row says, and is never resolved through the rules
  (Claude's call: Keyknob's own ⌘ shows up in the held flags, so ⌃ would read
  as ⌃+⌘ on the second turn; and a row with `apps:next` on only one side
  would otherwise have no way back). The switcher sits ahead of
  `Runner`/`resolve` in `MacHub`. The UI pairs the two: picking App switcher
  or Switch Space on one turn sets the other turn to the opposite direction.
- If the user already holds ⌘ physically at the first step, Keyknob doesn't
  post its own ⌘ down/up; the user's ⌘ release picks.
- Close (post ⌘ up), whichever first:
  - the `release_on` modifier goes up (needs `kCGEventFlagsChanged` in the tap
    mask; only the user's own, untagged events count);
  - no `release_on` and 0.8 s since the last step;
  - a knob press (F15) while open — closes, and the press's own action is
    not run;
  - safety: knob actions disabled, config replaced, helper/app shutting down,
    and a hard cap of 10 s open.
- The state machine is platform-free (so it's unit tested like `MacHub`); the
  tap feeds it modifier changes, and the worker thread owns timers and posts
  events.
- The user's held modifier (e.g. ⌃ on the ⌃ row) stays physically down while
  Keyknob's ⌘ is down. Posted Tab events carry exactly Command (+Shift for
  prev) in their flags. Whether a held ⌥ / ⌃ disturbs the switcher is a
  hardware test item.

### Rows

- macOS Knob tab rows: Normal, ⇧ Shift, ⌃ Control, ⌥ Option, ⌘ Command.
  Linux unchanged (Normal, Shift, Ctrl, Alt).
- Stored as today (`mods.win = true` for ⌘). The UI stops dropping `win` rules.

### Per-app rules (macOS)

- `Rule.app` = an app's bundle id (e.g. `com.apple.Safari`) or `"*"`. Format
  stays 1 (old files are valid; new files with bundle ids on Linux are simply
  never matched).
- Resolution for (frontmost app, held mods, event):
  1. app + exact mods, 2. `"*"` + exact mods, 3. app + no mods, 4. `"*"` + no
  mods, 5. Native. (So a global ⌃ = Spaces still works inside an app that only
  overrides Normal; an app's Normal applies when a modifier has no row anywhere.)
- Blank cells in an app's row mean "same as All apps" **and keep following it**
  (Claude's call: changing All apps later should reach the app's blank cells).
  So in app rules (`app != "*"`) `left` / `right` / `press` are optional
  (omitted in JSON = blank), and resolution is per cell: the steps above are
  tried in order, skipping rules whose cell for this event is blank. A blank in
  Safari's ⌃ row with no All-apps ⌃ row therefore comes from Safari's Normal,
  then All apps' Normal. `"*"` rules keep all three cells (unchanged).
  Still format 1: old files parse; older Keyknob builds would reject a blank
  cell, which only matters if the owner downgrades.
- Frontmost app: read from `NSWorkspace.frontmostApplication.bundleIdentifier`,
  kept current off the tap thread (activation notification or a cheap poll),
  so the tap callback only reads a cached string.
- UI: an app selector above the table: "All apps" + each app that has rules,
  and "Add app…" listing running regular apps (name + icon optional, bundle id
  stored). Removing an app deletes its rules. Shown on macOS only.

## Tests that must exist

- `rules.rs`: resolution order above, with and without per-app rules.
- Action parse / to_spec / describe round-trips for the four new specs.
- Switcher state machine: open/step/close on modifier release, on timeout, on
  knob press, on disable/config change; ⌘ up is always posted exactly once;
  turns while open step it regardless of rules; no own ⌘ when ⌘ is held.
- Per-cell resolution: blank app cells fall through to All apps.
- `MacHub`: flags-changed events reach the switcher; F15 while open closes
  without running the press action.
- UI `knobForm`: ⌘ row round-trip; per-app rows fill blanks from "All apps".

## Hardware checks for the owner (Mac)

- ⌃ row = Space left/right: turns move Spaces.
- ⌘ row = App switcher: hold ⌘, turn, release ⌘ → picks.
- ⌥ or Normal row = App switcher: turn and stop → picks after ~0.8 s; press picks.
- Per-app: Safari Normal = scroll, other apps volume.
- Nothing ever leaves ⌘ stuck (type after each test).

## Left to the builder

- How the frontmost app is tracked (notification vs poll), as long as the tap
  only reads a cache.
- Exact UI layout of the app selector and how running apps are listed (a new
  Tauri command on macOS).
- Whether the switcher lives in `MacOutput`'s worker (with `recv_timeout`) or a
  separate small thread.
- Release version bump (0.2.0 suggested) and cask bump after the owner's test.
