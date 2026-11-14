/** Knob tab form <-> knob.json. A modifier row's "" means "same as Normal". */

export interface KnobMods { shift: boolean; ctrl: boolean; alt: boolean; win: boolean }
export interface KnobRule { app: string; mods: KnobMods; left: string; right: string; press: string }
export interface KnobConfig { format: number; enabled: boolean; rules: KnobRule[] }

export type ModRow = "none" | "shift" | "ctrl" | "alt";
export interface Row { mod: ModRow; left: string; right: string; press: string }

export const ROWS: ModRow[] = ["none", "shift", "ctrl", "alt"];
const NO_MODS: KnobMods = { shift: false, ctrl: false, alt: false, win: false };

function modsFor(m: ModRow): KnobMods {
  return m === "none" ? { ...NO_MODS } : { ...NO_MODS, [m]: true };
}

function rowOf(mods: KnobMods): ModRow | null {
  const on = (Object.keys(mods) as (keyof KnobMods)[]).filter((k) => mods[k]);
  if (on.length === 0) return "none";
  if (on.length === 1 && on[0] !== "win") return on[0];
  return null;
}

export function fromConfig(cfg: KnobConfig): Row[] {
  return ROWS.map((mod) => {
    const r = cfg.rules.find((x) => x.app === "*" && rowOf(x.mods) === mod);
    if (r) return { mod, left: r.left, right: r.right, press: r.press };
    return mod === "none" ? { mod, left: "native", right: "native", press: "native" } : { mod, left: "", right: "", press: "" };
  });
}

export function toConfig(rows: Row[], enabled: boolean): KnobConfig {
  const normal = rows.find((r) => r.mod === "none") ?? { mod: "none" as const, left: "native", right: "native", press: "native" };
  const rules: KnobRule[] = [{ app: "*", mods: modsFor("none"), left: normal.left, right: normal.right, press: normal.press }];
  for (const r of rows) {
    if (r.mod === "none" || (!r.left && !r.right && !r.press)) continue;
    rules.push({
      app: "*",
      mods: modsFor(r.mod),
      left: r.left || normal.left,
      right: r.right || normal.right,
      press: r.press || normal.press,
    });
  }
  return { format: 1, enabled, rules };
}
