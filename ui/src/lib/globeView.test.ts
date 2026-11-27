import { describe, expect, it } from "vitest";
import { fnKeyName, globeSummary, keyName } from "./globeView";

describe("globeView", () => {
  it("names the offered keys", () => {
    expect(keyName(53)).toBe("Fn");
    expect(keyName(59)).toBe("Right Ctrl");
    expect(keyName(7)).toBe("key 7");
  });
  it("says where Fn went", () => {
    expect(fnKeyName({ globeSlots: [53], fnSlots: [59] })).toBe("Right Ctrl");
    expect(fnKeyName({ globeSlots: [], fnSlots: [] })).toBe("Fn");
  });
  it("summarises", () => {
    expect(globeSummary({ globeSlots: [], fnSlots: [53] })).toContain("No key");
    const s = globeSummary({ globeSlots: [53], fnSlots: [59] });
    expect(s).toContain("Fn sends F16");
    expect(s).toContain("now Right Ctrl");
  });
});
