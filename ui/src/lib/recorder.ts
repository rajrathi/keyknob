/** Macro recording in the app window: browser key events → macro steps. */

export type StepKind = "key" | "modifier" | "mouse" | number;
export interface MacroStep { kind: StepKind; code: number; down: boolean; delayMs: number }
export interface Macro { name: string; steps: MacroStep[] }
export interface KeyEv { type: "down" | "up"; code: string; t: number }

const NAMED: Record<string, number> = {
  Enter: 0x28, Escape: 0x29, Backspace: 0x2a, Tab: 0x2b, Space: 0x2c, Minus: 0x2d, Equal: 0x2e,
  BracketLeft: 0x2f, BracketRight: 0x30, Backslash: 0x31, Semicolon: 0x33, Quote: 0x34, Backquote: 0x35,
  Comma: 0x36, Period: 0x37, Slash: 0x38, CapsLock: 0x39, PrintScreen: 0x46, ScrollLock: 0x47, Pause: 0x48,
  Insert: 0x49, Home: 0x4a, PageUp: 0x4b, Delete: 0x4c, End: 0x4d, PageDown: 0x4e, ArrowRight: 0x4f,
  ArrowLeft: 0x50, ArrowDown: 0x51, ArrowUp: 0x52, ContextMenu: 0x65,
};
const MODS: Record<string, number> = {
  ControlLeft: 0xe0, ShiftLeft: 0xe1, AltLeft: 0xe2, MetaLeft: 0xe3,
  ControlRight: 0xe4, ShiftRight: 0xe5, AltRight: 0xe6, MetaRight: 0xe7,
};

export function usageForCode(code: string): { kind: "key" | "modifier"; code: number } | null {
  if (code in MODS) return { kind: "modifier", code: MODS[code] };
  if (code in NAMED) return { kind: "key", code: NAMED[code] };
  let m = /^Key([A-Z])$/.exec(code);
  if (m) return { kind: "key", code: 0x04 + m[1].charCodeAt(0) - 65 };
  m = /^Digit([0-9])$/.exec(code);
  if (m) return { kind: "key", code: m[1] === "0" ? 0x27 : 0x1e + Number(m[1]) - 1 };
  m = /^F([0-9]{1,2})$/.exec(code);
  if (m) {
    const n = Number(m[1]);
    if (n >= 1 && n <= 12) return { kind: "key", code: 0x3a + n - 1 };
    if (n >= 13 && n <= 24) return { kind: "key", code: 0x68 + n - 13 };
  }
  return null;
}

const MAX_DELAY = 0xfffff;

/** Repeats dropped; releases without a press dropped; keys still held are released at the end. */
export function record(events: KeyEv[]): MacroStep[] {
  const held = new Set<string>();
  const kept: { ev: KeyEv; u: { kind: "key" | "modifier"; code: number } }[] = [];
  for (const ev of events) {
    const u = usageForCode(ev.code);
    if (!u) continue;
    if (ev.type === "down") {
      if (held.has(ev.code)) continue;
      held.add(ev.code);
    } else {
      if (!held.has(ev.code)) continue;
      held.delete(ev.code);
    }
    kept.push({ ev, u });
  }
  const steps: MacroStep[] = kept.map(({ ev, u }, i) => ({
    kind: u.kind,
    code: u.code,
    down: ev.type === "down",
    delayMs: i + 1 < kept.length ? Math.min(MAX_DELAY, Math.max(0, Math.round(kept[i + 1].ev.t - ev.t))) : 0,
  }));
  const stillHeld = kept.filter((k) => k.ev.type === "down" && held.has(k.ev.code)).reverse();
  for (const k of stillHeld) steps.push({ kind: k.u.kind, code: k.u.code, down: false, delayMs: 0 });
  return steps;
}

/** remap[oldIndex] = new index, or null when that macro is gone. */
export function remapFor(oldIds: string[], newIds: string[]): (number | null)[] {
  return oldIds.map((id) => {
    const i = newIds.indexOf(id);
    return i < 0 ? null : i;
  });
}

const MOD_NAME: Record<number, string> = {
  0xe0: "Ctrl", 0xe1: "Shift", 0xe2: "Alt", 0xe3: "Win", 0xe4: "Right Ctrl", 0xe5: "Right Shift", 0xe6: "Right Alt", 0xe7: "Right Win",
};
const MOUSE_NAME: Record<number, string> = { 1: "Mouse left", 2: "Mouse right", 4: "Mouse middle", 8: "Mouse back", 16: "Mouse forward" };

function keyName(code: number): string {
  if (code >= 0x04 && code <= 0x1d) return String.fromCharCode(65 + code - 0x04);
  if (code >= 0x1e && code <= 0x26) return String(code - 0x1e + 1);
  if (code === 0x27) return "0";
  if (code >= 0x3a && code <= 0x45) return `F${code - 0x3a + 1}`;
  if (code >= 0x68 && code <= 0x73) return `F${code - 0x68 + 13}`;
  const named = Object.entries(NAMED).find(([, v]) => v === code);
  return named ? named[0].replace(/^Arrow/, "") : `0x${code.toString(16)}`;
}

export function stepLabel(s: MacroStep): string {
  const what = s.kind === "modifier" ? MOD_NAME[s.code] ?? "Modifier" : s.kind === "mouse" ? MOUSE_NAME[s.code] ?? "Mouse" : s.kind === "key" ? keyName(s.code) : `type ${s.kind}`;
  return `${s.down ? "↓" : "↑"} ${what}${s.delayMs ? ` · ${s.delayMs} ms` : ""}`;
}
