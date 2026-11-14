import { describe, expect, it } from "vitest";
import { filterCatalog } from "./search";
import type { CatalogGroup } from "../types";

const groups: CatalogGroup[] = [
  { name: "Function keys", items: ["F1", "F10", "F11", "F12", "F13", "F19", "F2"].map((l) => ({ label: l, spec: `key:${l.toLowerCase()}`, hex: "" })) },
  { name: "Media", items: [{ label: "Volume Up", spec: "consumer:0x00e9", hex: "020000e9" }, { label: "Volume Down", spec: "consumer:0x00ea", hex: "020000ea" }, { label: "Mute", spec: "consumer:0x00e2", hex: "020000e2" }] },
];

describe("filterCatalog", () => {
  it("returns everything for an empty or blank query", () => {
    expect(filterCatalog(groups, "")).toEqual(groups);
    expect(filterCatalog(groups, "   ")).toEqual(groups);
  });
  it("is case-insensitive and drops groups without hits", () => {
    const r = filterCatalog(groups, "VOL");
    expect(r.map((g) => g.name)).toEqual(["Media"]);
    expect(r[0].items.map((i) => i.label)).toEqual(["Volume Up", "Volume Down"]);
  });
  it("puts an exact label match first", () => {
    const r = filterCatalog(groups, " f1 ");
    expect(r[0].items[0].label).toBe("F1");
    expect(r[0].items.map((i) => i.label)).toEqual(["F1", "F10", "F11", "F12", "F13", "F19"]);
  });
  it("returns nothing for no matches", () => {
    expect(filterCatalog(groups, "zzz")).toEqual([]);
  });
});
