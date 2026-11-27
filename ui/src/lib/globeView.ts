/** Words for the Mac tab, from the board's Globe/Fn state. */

export interface GlobeState { globeSlots: number[]; fnSlots: number[] }

/** Physical key names for the slots the Mac tab offers. */
export const KEY_NAMES: Record<number, string> = { 53: "Fn", 3: "Caps Lock", 59: "Right Ctrl" };

export const GLOBE_CHOICES = [53, 3, 59];
export const FN_CHOICES = [59, 3];

export function keyName(slot: number): string {
  return KEY_NAMES[slot] ?? `key ${slot}`;
}

/** "Fn" or "Right Ctrl": the key to hold for the keyboard's own Fn layer. */
export function fnKeyName(s: GlobeState): string {
  return s.fnSlots.length ? s.fnSlots.map(keyName).join(" or ") : "Fn";
}

export function globeSummary(s: GlobeState): string {
  if (!s.globeSlots.length) return "No key is set up as Globe yet.";
  const g = s.globeSlots.map(keyName).join(" and ");
  return `${g} sends F16, which becomes Globe (fn) through Keyknob's Karabiner rule. The keyboard's own Fn is now ${fnKeyName(s)}.`;
}
