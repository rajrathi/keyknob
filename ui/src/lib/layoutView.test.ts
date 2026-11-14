import { describe, expect, it } from "vitest";
import { keyView } from "./layoutView";

const f1 = { slot: 12, label: "F1", x: 1.25, y: 0, w: 1 };

describe("keyView", () => {
  it("positions keys in pixels from key units", () => {
    const v = keyView(f1, { slot: 12, hex: "0000003a", label: "F1" }, 48);
    expect([v.left, v.top, v.width, v.height]).toEqual([60, 0, 44, 44]);
    expect(v.label).toBe("F1");
    expect(v.sub).toBe("");
    expect(v.empty).toBe(false);
    expect(v.round).toBe(false);
  });

  it("shows the new function large and the legend small when remapped", () => {
    const caps = { slot: 3, label: "Caps", x: 0, y: 3.25, w: 1.75 };
    const v = keyView(caps, { slot: 3, hex: "00010000", label: "Ctrl" }, 40);
    expect(v.label).toBe("Ctrl");
    expect(v.sub).toBe("Caps");
    expect(v.width).toBe(66);
  });

  it("treats the board's own name for the printed key as not remapped", () => {
    const caps = { slot: 3, label: "Caps", x: 0, y: 3.25, w: 1.75 };
    expect(keyView(caps, { slot: 3, hex: "00000039", label: "Caps Lock" }, 40, "00000039").sub).toBe("");
  });

  it("keyView marks empty slots", () => {
    expect(keyView(f1, { slot: 12, hex: "00000000", label: "Disabled" }, 48).empty).toBe(true);
    const missing = keyView(f1, undefined, 48);
    expect(missing.empty).toBe(true);
    expect(missing.label).toBe("F1");
    expect(missing.sub).toBe("slot 12");
  });

  it("draws the knob round", () => {
    const knob = { slot: 84, label: "Knob", x: 15, y: 0, w: 1 };
    expect(keyView(knob, { slot: 84, hex: "0700001d", label: "Knob/mode key" }, 48, "0700001d").round).toBe(true);
  });
});
