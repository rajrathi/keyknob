# Keyknob Plan 5a: Lighting effects and sleep timer

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans. Steps use checkbox (`- [ ]`) syntax.

**Goal:** Pick one of the keyboard's 18 lighting effects, set its brightness, speed and colour, and set the sleep timer, from a Lighting tab; changes apply live and are verified by read-back.

**Architecture:** `LedBlock` gains typed getters/setters (pure, tested); `Keyboard::write_led_verified`; `Session::read_led/write_led`; `api::get_lighting/set_lighting` do read-modify-write so unknown bytes are preserved. UI: Lighting tab.

## Global Constraints
- LED block = 128 bytes, `[126..128] = 5a a5`; write cmd `0x04`, read `0x84`.
- `0x09` = 1 only for the per-key "self-define" effect (21), else 0; `0x0a` = effect id (0 off, 1–18, 21).
- Effect settings slot = `effect id − 1` (owner's board: effect 1 → slot 0 at `0x3a`); slot i at `0x3a + 2i`: `[brightness 0–9, speed 0–4 << 4 | colour 0–7]`. **To confirm visually with the owner.**
- Colour 0 red, 1 green, 2 blue, 3 yellow, 4 magenta, 5 cyan, 6 white, 7 random.
- Sleep `0x18`: 0 = never, 2/3/4/6/8/10/20/30/40 = 60/90/120/180/240/300/600/900/1200 s. Only these values are written.
- Read-modify-write only; every other byte stays as read.
- Per-key colours (cmd `0x06`) and profiles: Plan 5b.

## Tasks
1. `LedBlock` setters/getters + `effects()` table (ids/names) + sleep code ↔ seconds. Tests: set effect 21 sets 0x09; brightness clamps; unknown bytes unchanged; sleep only valid codes.
2. `Keyboard::write_led_verified` (write, read back, restore on mismatch); `Session::read_led/write_led`; `api::get_lighting/set_lighting`. Tests with the mock.
3. App commands + Lighting tab (effect, brightness, speed, colour, sleep; applies ~300 ms after the last change).
4. Owner: pick a few effects, check brightness/speed/colour visibly change the right effect.
