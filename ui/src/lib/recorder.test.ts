import { describe, expect, it } from "vitest";
import { record, remapFor, stepLabel, usageForCode, type KeyEv } from "./recorder";

const ev = (type: "down" | "up", code: string, t: number): KeyEv => ({ type, code, t });

describe("usageForCode", () => {
  it("maps browser key codes to HID usages", () => {
    expect(usageForCode("KeyA")).toEqual({ kind: "key", code: 0x04 });
    expect(usageForCode("Digit0")).toEqual({ kind: "key", code: 0x27 });
    expect(usageForCode("F13")).toEqual({ kind: "key", code: 0x68 });
    expect(usageForCode("ArrowUp")).toEqual({ kind: "key", code: 0x52 });
    expect(usageForCode("ShiftLeft")).toEqual({ kind: "modifier", code: 0xe1 });
    expect(usageForCode("MetaRight")).toEqual({ kind: "modifier", code: 0xe7 });
    expect(usageForCode("Lang1")).toBeNull();
  });
});

describe("record", () => {
  it("turns key events into steps with the gap as the delay", () => {
    const steps = record([ev("down", "ShiftLeft", 0), ev("down", "KeyA", 40), ev("up", "KeyA", 100), ev("up", "ShiftLeft", 130)]);
    expect(steps).toEqual([
      { kind: "modifier", code: 0xe1, down: true, delayMs: 40 },
      { kind: "key", code: 0x04, down: true, delayMs: 60 },
      { kind: "key", code: 0x04, down: false, delayMs: 30 },
      { kind: "modifier", code: 0xe1, down: false, delayMs: 0 },
    ]);
  });

  it("drops auto-repeat and releases of keys pressed before recording", () => {
    const steps = record([ev("up", "Enter", 0), ev("down", "KeyB", 10), ev("down", "KeyB", 500), ev("down", "KeyB", 530), ev("up", "KeyB", 600)]);
    expect(steps.map((s) => [s.code, s.down, s.delayMs])).toEqual([[0x05, true, 590], [0x05, false, 0]]);
  });

  it("releases keys still held when recording stops", () => {
    const steps = record([ev("down", "ControlLeft", 0), ev("down", "KeyC", 20)]);
    expect(steps.map((s) => [s.code, s.down])).toEqual([[0xe0, true], [0x06, true], [0x06, false], [0xe0, false]]);
  });

  it("skips keys it can't store", () => {
    expect(record([ev("down", "Lang1", 0), ev("up", "Lang1", 5)])).toEqual([]);
  });
});

describe("remapFor", () => {
  it("maps old positions to new ones, null for deleted", () => {
    expect(remapFor(["a", "b", "c"], ["c", "a"])).toEqual([1, null, 0]);
    expect(remapFor([], ["x"])).toEqual([]);
  });
});

describe("stepLabel", () => {
  it("reads naturally", () => {
    expect(stepLabel({ kind: "key", code: 0x04, down: true, delayMs: 0 })).toBe("↓ A");
    expect(stepLabel({ kind: "modifier", code: 0xe1, down: false, delayMs: 25 })).toBe("↑ Shift · 25 ms");
    expect(stepLabel({ kind: "mouse", code: 1, down: true, delayMs: 0 })).toBe("↓ Mouse left");
  });
});
