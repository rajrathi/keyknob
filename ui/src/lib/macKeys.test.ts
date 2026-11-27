import { describe, expect, it } from "vitest";
import { karabinerLine, problem, takenKeys, type KarabinerStatus, type MacRemap } from "./macKeys";

const base: MacRemap = { format: 1, swapCommandOption: true, globe: ["knob_press"], changes: [] };
const label = (c: string) => (c === "left_command" ? "Win" : c);
const ok: KarabinerStatus = { appInstalled: true, configFound: true, ruleInstalled: true, ruleCurrent: true, problem: null };

describe("macKeys", () => {
  it("knows which keys the swap and Globe use", () => {
    expect([...takenKeys(base)].sort()).toEqual(["f15", "left_command", "left_option"]);
    expect(takenKeys({ ...base, swapCommandOption: false, globe: [] }).size).toBe(0);
  });
  it("refuses a key changed twice", () => {
    expect(problem({ ...base, changes: [{ from: "left_command", to: "a" }] }, label)).toContain("Win");
    expect(problem({ ...base, changes: [{ from: "a", to: "b" }, { from: "a", to: "c" }] }, label)).toContain("twice");
    expect(problem({ ...base, changes: [{ from: "a", to: "b" }] }, label)).toBeNull();
  });
  it("describes Karabiner", () => {
    expect(karabinerLine(ok, true)).toEqual({ ok: true, text: expect.stringContaining("using these changes") });
    expect(karabinerLine({ ...ok, ruleCurrent: false }, true).text).toContain("Save and apply");
    expect(karabinerLine({ ...ok, appInstalled: false }, true).ok).toBe(false);
    expect(karabinerLine(ok, false).text).toContain("No Mac changes");
  });
});
