/** Knob tab form <-> knob.json. A row's "" means "same as Normal" (All apps)
 * or "same as All apps" (an app's rows; stored as a missing cell). */

export interface KnobMods { shift: boolean; ctrl: boolean; alt: boolean; win: boolean }
export interface KnobRule { app: string; mods: KnobMods; left?: string; right?: string; press?: string }
export interface KnobConfig { format: number; enabled: boolean; rules: KnobRule[] }

export type ModRow = "none" | "shift" | "ctrl" | "alt" | "win";
export interface Row { mod: ModRow; left: string; right: string; press: string }

export const ALL_APPS = "*";
const NO_MODS: KnobMods = { shift: false, ctrl: false, alt: false, win: false };
const CELLS = ["left", "right", "press"] as const;

/** Rows the Knob tab shows: ⌘ (Command = "win") only on macOS. */
export function rowsFor(platform: string): ModRow[] {
  return platform === "macos" ? ["none", "shift", "ctrl", "alt", "win"] : ["none", "shift", "ctrl", "alt"];
}

function modsFor(m: ModRow): KnobMods {
  return m === "none" ? { ...NO_MODS } : { ...NO_MODS, [m]: true };
}

function rowOf(mods: KnobMods): ModRow | null {
  const on = (Object.keys(mods) as (keyof KnobMods)[]).filter((k) => mods[k]);
  if (on.length === 0) return "none";
  if (on.length === 1) return on[0];
  return null;
}

export function fromConfig(cfg: KnobConfig, app: string, rows: ModRow[]): Row[] {
  return rows.map((mod) => {
    const r = cfg.rules.find((x) => x.app === app && rowOf(x.mods) === mod);
    if (app === ALL_APPS && mod === "none") {
      return { mod, left: r?.left ?? "native", right: r?.right ?? "native", press: r?.press ?? "native" };
    }
    return { mod, left: r?.left ?? "", right: r?.right ?? "", press: r?.press ?? "" };
  });
}

/** All apps first (blank modifier cells filled from Normal), then each app
 * (blank cells left out, so they follow All apps). */
export function toConfig(byApp: Map<string, Row[]>, enabled: boolean): KnobConfig {
  const allRows = byApp.get(ALL_APPS) ?? [];
  const normal = allRows.find((r) => r.mod === "none") ?? { mod: "none" as const, left: "native", right: "native", press: "native" };
  const rules: KnobRule[] = [{ app: ALL_APPS, mods: modsFor("none"), left: normal.left, right: normal.right, press: normal.press }];
  for (const r of allRows) {
    if (r.mod === "none" || (!r.left && !r.right && !r.press)) continue;
    rules.push({
      app: ALL_APPS,
      mods: modsFor(r.mod),
      left: r.left || normal.left,
      right: r.right || normal.right,
      press: r.press || normal.press,
    });
  }
  for (const [app, rows] of byApp) {
    if (app === ALL_APPS) continue;
    for (const r of rows) {
      const rule: KnobRule = { app, mods: modsFor(r.mod) };
      for (const c of CELLS) if (r[c]) rule[c] = r[c];
      if (CELLS.some((c) => rule[c])) rules.push(rule);
    }
  }
  return { format: 1, enabled, rules };
}

/** Apps (bundle ids) that have rules, in file order. */
export function appsIn(cfg: KnobConfig): string[] {
  return [...new Set(cfg.rules.map((r) => r.app).filter((a) => a !== ALL_APPS))];
}

const OPPOSITE: Record<string, string> = {
  "space:left": "space:right",
  "space:right": "space:left",
  "apps:prev": "apps:next",
  "apps:next": "apps:prev",
};

/** Picking Space / app switcher on one turn sets the other turn to the opposite direction. */
export function pairTurn(row: Row, field: "left" | "right"): void {
  const other = OPPOSITE[row[field]];
  if (other) row[field === "left" ? "right" : "left"] = other;
}
