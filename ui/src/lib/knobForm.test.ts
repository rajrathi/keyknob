import { describe, expect, it } from "vitest";
import { appsIn, fromConfig as fromCfg, pairTurn, rowsFor, toConfig as toCfg, type KnobConfig, type Row } from "./knobForm";

const R4 = rowsFor("linux");
const fromConfig = (cfg: KnobConfig) => fromCfg(cfg, "*", R4);
const toConfig = (rows: Row[], enabled: boolean) => toCfg(new Map([["*", rows]]), enabled);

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

  it("has a ⌘ row on macOS only", () => {
    expect(rowsFor("macos")).toEqual(["none", "shift", "ctrl", "alt", "win"]);
    expect(rowsFor("linux")).toEqual(["none", "shift", "ctrl", "alt"]);
  });

  it("round-trips the ⌘ row", () => {
    const cfg: KnobConfig = {
      format: 1,
      enabled: true,
      rules: [rule({}, "native", "native", "native"), rule({ win: true }, "apps:prev", "apps:next", "native")],
    };
    const mac = rowsFor("macos");
    expect(toCfg(new Map([["*", fromCfg(cfg, "*", mac)]]), true)).toEqual(cfg);
  });

  it("keeps an app's blank cells blank and drops all-blank app rows", () => {
    const S = "com.apple.Safari";
    const mac = rowsFor("macos");
    const all: Row[] = fromCfg({ format: 1, enabled: true, rules: [] }, "*", mac);
    const safari: Row[] = fromCfg({ format: 1, enabled: true, rules: [] }, S, mac);
    expect(safari[0]).toEqual({ mod: "none", left: "", right: "", press: "" });
    safari[0].left = "scroll:up:1";
    const cfg = toCfg(new Map([["*", all], [S, safari]]), true);
    expect(cfg.rules.filter((r) => r.app === S)).toEqual([
      { app: S, mods: { shift: false, ctrl: false, alt: false, win: false }, left: "scroll:up:1" },
    ]);
    // and back
    expect(fromCfg(cfg, S, mac)[0]).toEqual({ mod: "none", left: "scroll:up:1", right: "", press: "" });
  });

  it("lists each app with rules once", () => {
    const cfg: KnobConfig = {
      format: 1,
      enabled: true,
      rules: [
        rule({}, "native", "native", "native"),
        { app: "com.apple.Safari", mods: { shift: false, ctrl: false, alt: false, win: false }, left: "zoom:in" },
        { app: "com.apple.Safari", mods: { shift: true, ctrl: false, alt: false, win: false }, press: "mute" },
        { app: "com.figma.Desktop", mods: { shift: false, ctrl: false, alt: false, win: false }, right: "zoom:in" },
      ],
    };
    expect(appsIn(cfg)).toEqual(["com.apple.Safari", "com.figma.Desktop"]);
  });

  it("pairs Space and app-switcher turns", () => {
    const r: Row = { mod: "ctrl", left: "space:left", right: "", press: "" };
    pairTurn(r, "left");
    expect(r.right).toBe("space:right");
    const a: Row = { mod: "win", left: "", right: "apps:prev", press: "" };
    pairTurn(a, "right");
    expect(a.left).toBe("apps:next");
    const z: Row = { mod: "none", left: "zoom:in", right: "scroll:down:1", press: "" };
    pairTurn(z, "left");
    expect(z.right).toBe("scroll:down:1");
  });
});
