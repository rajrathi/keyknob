import type { KeyDto, SlotDto } from "../types";

export const KNOB_SLOT = 84;

export interface KeyView {
  left: number;
  top: number;
  width: number;
  height: number;
  /** Big text: the key's current function when remapped, else the printed legend. */
  label: string;
  /** Small text: the printed legend when remapped, a slot hint when empty, else "". */
  sub: string;
  empty: boolean;
  remapped: boolean;
  round: boolean;
}

const GAP = 4;

/**
 * Where and how to draw one key. `factoryHex` is what the slot held when
 * Keyknob first saw the board; without it, "remapped" falls back to comparing
 * the function's name with the printed legend.
 */
export function keyView(k: KeyDto, slot: SlotDto | undefined, unit: number, factoryHex?: string): KeyView {
  const base = {
    left: k.x * unit,
    top: k.y * unit,
    width: k.w * unit - GAP,
    height: unit - GAP,
    round: k.slot === KNOB_SLOT,
  };
  if (!slot || slot.hex === "00000000") {
    return { ...base, label: k.label, sub: slot ? "empty" : `slot ${k.slot}`, empty: true, remapped: false };
  }
  const remapped = factoryHex !== undefined ? slot.hex !== factoryHex : slot.label !== k.label;
  return {
    ...base,
    label: remapped ? slot.label : k.label,
    sub: remapped ? k.label : "",
    empty: false,
    remapped,
  };
}
