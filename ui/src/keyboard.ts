import { keyView } from "./lib/layoutView";
import type { KeyDto, SlotDto } from "./types";

export const UNIT = 52;

export interface BoardState {
  keys: KeyDto[];
  slots: Map<number, SlotDto>;
  factory: Map<number, string>;
  selected: number | null;
  busy: number | null;
}

/** Draws every key; `onPick` fires with the slot number. */
export function renderBoard(root: HTMLElement, s: BoardState, onPick: (slot: number) => void): void {
  const inner = document.createElement("div");
  inner.className = "board-inner";
  const width = Math.max(...s.keys.map((k) => k.x + k.w)) * UNIT;
  const height = Math.max(...s.keys.map((k) => k.y + 1)) * UNIT;
  inner.style.width = `${width}px`;
  inner.style.height = `${height}px`;
  for (const k of s.keys) {
    const v = keyView(k, s.slots.get(k.slot), UNIT, s.factory.get(k.slot));
    const el = document.createElement("button");
    el.type = "button";
    el.className = "key";
    el.classList.toggle("remapped", v.remapped);
    el.classList.toggle("empty", v.empty);
    el.classList.toggle("round", v.round);
    el.classList.toggle("selected", s.selected === k.slot);
    el.classList.toggle("busy", s.busy === k.slot);
    Object.assign(el.style, { left: `${v.left}px`, top: `${v.top}px`, width: `${v.width}px`, height: `${v.height}px` });
    const main = document.createElement("span");
    main.className = "main-label";
    main.textContent = v.label;
    el.append(main);
    if (v.sub) {
      const sub = document.createElement("span");
      sub.className = "sub";
      sub.textContent = v.sub;
      el.append(sub);
    }
    el.setAttribute("aria-label", v.remapped ? `${k.label}, now ${v.label}` : `${k.label}${v.empty ? ", empty" : ""}`);
    el.addEventListener("click", () => onPick(k.slot));
    inner.append(el);
  }
  root.replaceChildren(inner);
}
