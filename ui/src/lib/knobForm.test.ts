import { describe, expect, it } from "vitest";
import { fromConfig, toConfig, type KnobConfig, type Row } from "./knobForm";

const rule = (mods: Partial<Record<"shift" | "ctrl" | "alt" | "win", boolean>>, left: string, right: string, press: string) => ({
  app: "*",
  mods: { shift: false, ctrl: false, alt: false, win: false, ...mods },
  left,
  right,
  press,
});

describe("knobForm", () => {
  it("always has the four rows, Normal first", () => {
    const rows = fromConfig({ format: 1, enabled: true, rules: [] });
    expect(rows.map((r) => r.mod)).toEqual(["none", "shift", "ctrl", "alt"]);
    expect(rows[0]).toEqual({ mod: "none", left: "native", right: "native", press: "native" });
    expect(rows[1]).toEqual({ mod: "shift", left: "", right: "", press: "" });
  });

  it("round-trips a config", () => {
    const cfg: KnobConfig = {
      format: 1,
      enabled: false,
      rules: [rule({}, "scroll:up:1", "scroll:down:1", "media:play"), rule({ shift: true }, "volume:-1", "volume:+1", "mute")],
    };
    expect(toConfig(fromConfig(cfg), cfg.enabled)).toEqual(cfg);
  });

  it("drops modifier rows left on 'same as Normal'", () => {
    const rows: Row[] = [
      { mod: "none", left: "zoom:out", right: "zoom:in", press: "native" },
      { mod: "shift", left: "", right: "", press: "" },
      { mod: "ctrl", left: "", right: "", press: "" },
      { mod: "alt", left: "", right: "", press: "" },
    ];
    expect(toConfig(rows, true).rules).toEqual([rule({}, "zoom:out", "zoom:in", "native")]);
  });

  it("fills a partly set modifier row from Normal", () => {
    const rows: Row[] = [
      { mod: "none", left: "scroll:up:1", right: "scroll:down:1", press: "media:play" },
      { mod: "ctrl", left: "zoom:out", right: "zoom:in", press: "" },
    ];
    expect(toConfig(rows, true).rules[1]).toEqual(rule({ ctrl: true }, "zoom:out", "zoom:in", "media:play"));
  });

  it("ignores rules it can't show (several modifiers, per-app)", () => {
    const cfg: KnobConfig = {
      format: 1,
      enabled: true,
      rules: [rule({}, "native", "native", "native"), rule({ shift: true, ctrl: true }, "nothing", "nothing", "nothing"), { ...rule({}, "zoom:in", "zoom:in", "zoom:in"), app: "firefox" }],
    };
    const rows = fromConfig(cfg);
    expect(rows[0].left).toBe("native");
    expect(rows.slice(1).every((r) => r.left === "")).toBe(true);
  });
});
