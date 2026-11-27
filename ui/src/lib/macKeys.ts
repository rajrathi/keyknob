/** Mac-only key changes (stored on the Mac, applied by Karabiner). */

export type GlobeKey = "knob_press" | "caps_lock" | "right_ctrl";
export interface Change { from: string; to: string }
export interface MacRemap { format: number; swapCommandOption: boolean; globe: GlobeKey[]; changes: Change[] }
export interface KeyName { code: string; label: string }
export interface KarabinerStatus { appInstalled: boolean; configFound: boolean; ruleInstalled: boolean; ruleCurrent: boolean; problem: string | null }
export interface MacKeysDto { remap: MacRemap; warning: string | null; fromKeys: KeyName[]; toKeys: KeyName[]; karabiner: KarabinerStatus }

export const GLOBE_KEYS: [GlobeKey, string][] = [
  ["knob_press", "Knob press"],
  ["caps_lock", "Caps Lock"],
  ["right_ctrl", "Right Ctrl"],
];

const GLOBE_CODE: Record<GlobeKey, string> = { knob_press: "f15", caps_lock: "caps_lock", right_ctrl: "right_control" };

/** Keys already changed by the swap or Globe, so "other changes" can't pick them twice. */
export function takenKeys(r: MacRemap): Set<string> {
  const s = new Set<string>(r.globe.map((g) => GLOBE_CODE[g]));
  if (r.swapCommandOption) {
    s.add("left_command");
    s.add("left_option");
  }
  return s;
}

/** First problem with the form, or null. The app checks again when saving. */
export function problem(r: MacRemap, label: (code: string) => string): string | null {
  const seen = takenKeys(r);
  for (const c of r.changes) {
    if (seen.has(c.from)) return `${label(c.from)} is changed twice; keep one change per key.`;
    seen.add(c.from);
  }
  return null;
}

/** Plain-words status of Karabiner for the saved changes. */
export function karabinerLine(k: KarabinerStatus, changesSomething: boolean): { ok: boolean; text: string } {
  if (k.problem) return { ok: false, text: k.problem };
  if (!k.appInstalled) return { ok: false, text: "Karabiner-Elements isn't installed yet, so these changes don't do anything yet." };
  if (!k.configFound) return { ok: false, text: "Open Karabiner-Elements once (it asks for permissions), then click Save and apply." };
  if (!k.ruleCurrent) return { ok: false, text: "Karabiner isn't using these changes yet: click Save and apply." };
  return changesSomething
    ? { ok: true, text: "Karabiner is using these changes (only for the F75)." }
    : { ok: true, text: "No Mac changes: the F75 types exactly what its keys say." };
}
