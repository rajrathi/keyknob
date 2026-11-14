# Keyknob Plan 4: On-board macros

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Record or type a macro in the app, store it on the keyboard, and assign it to any key (play once / repeat while held / toggle), so it works on any computer without Keyknob.

**Architecture:** `keyknob-core::macros` encodes/decodes the macro bank (pure, tested). `Keyboard` gains multi-packet reads. `Session` reads/writes the bank (verified by read-back). `Action::parse` gains `macro:<n>[:once|held|toggle][:count]`. The app gets a Macros tab (list, editor with recorder) and the key picker gets a "Macros" group.

**Spec:** design doc § Keymap and macros; protocol facts below.

## Global Constraints

- Bank (wired cmd write `0x05`, read `0x85`, sub 0): `N × [offset u16 LE, len u16 LE]` then records; record = `[name_len_bytes u8][name UTF-16LE ≤ 30 chars][steps × 4]`; offsets count from the bank start; `len` includes the name. Max bank 10240 bytes. Write only the used bytes; an empty bank is written as 4 zero bytes.
- Step = `[b0, delay[15:8], delay[7:0], code]`, `b0 = DOWN_BIT? | (type << 4) | delay[19:16]`; type 0 key (HID usage), 1 modifier (`0xe0..0xe7`), 2 mouse button (1,2,4,8,16). Delay in ms (20 bits) is the wait **after** the step.
- **Unknown, settle on hardware:** whether bit 7 means "key down" (xx12ek) or "key up" (trenbolone). The codec takes it from one constant `DOWN_BIT_IS_PRESS`; default `true` (xx12ek tested writes on hardware). Task 5 verifies.
- Multi-packet read: request packets carry `total`, `index`, size; observed working on the owner's board (`06 85 00 00 04 i 00 02`).
- Key → macro: `[0x03, mode, count, index]`, mode 1 = play `count` times, 2 = repeat while held, 4 = toggle; `index` = macro position (0-based).
- Editing macros never touches key layers except when the user assigns one. Deleting a macro that keys point at: the UI warns and offers to clear those keys first.

## Review Focus

1. **Bank too large** (long recordings) → refused before writing, with the size. Test in Task 1.
2. **Macro names**: empty, > 30 chars, emoji (UTF-16 surrogate pairs) → trimmed to 30 UTF-16 units without splitting a pair. Test in Task 1.
3. **Deleting/reordering macros shifts indices** → keys assigned to later macros would point at the wrong macro. The app re-points or warns. Test in Task 3.
4. **Recorder edge cases**: key held (auto-repeat), modifier released after the key, the recorder's own Stop click → repeats dropped, order kept, trailing click not recorded. Test in Task 4.
5. **Garbled bank on the board** (other software wrote it) → parsed as far as valid, nothing written without the user saving. Test in Task 1.

### Task 1: Macro bank codec (`crates/core/src/macros.rs`)
`MacroStep { kind: StepKind (Key|Modifier|Mouse), code: u8, down: bool, delay_ms: u32 }`, `Macro { name: String, steps: Vec<MacroStep> }`, `encode_bank(&[Macro]) -> Result<Vec<u8>, Error>`, `parse_bank(&[u8]) -> Vec<Macro>`, `Macro::from_text(name, text, delay_ms)` (US layout, shift handled), `Macro::byte_len()`. Tests: layout of a 2-macro bank byte-exact; round trip; size limit; name trimming incl. emoji; garbled bank stops at the first bad entry; text → steps.

### Task 2: Multi-packet reads + macro key spec
`Keyboard::read_long(cmd, sub, len)`; `Action::parse("macro:3:held")`, describe "Macro 3 (repeat while held)". Tests with the mock (4-packet read assembles in order; short reply errors).

### Task 3: Session/api
`Session::macros()`, `Session::save_macros(&[Macro])` (encode, write, read back the used length, compare), `api::get_macros`, `api::save_macros(macros, remap: Vec<Option<usize>>)` which also re-points keys on layers 0/1 whose macro index moved (old→new via `remap`; `None` → key set to Disabled). Tests with the mock.

### Task 4: UI: Macros tab, recorder, picker group
Macros tab: list (name, steps, size used), editor with name, step list (key, down/up, delay), **Record** (captures `keydown`/`keyup` with timing inside the app window; repeats dropped), **Type text…**, delete/reorder; **Save to keyboard**. Key picker: "Macros" group with each macro × mode. `ui/src/lib/recorder.ts` (pure: events → steps, `KeyboardEvent.code` → HID usage) with Vitest.

### Task 5: Hardware (owner)
Record "hello" → assign to Fn+H (play once) → press it in a text box: types "hello". Check bit-7 meaning (if keys stick or nothing types, flip `DOWN_BIT_IS_PRESS`). Try "repeat while held" and "toggle".
