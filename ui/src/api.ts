import { invoke } from "@tauri-apps/api/core";
import type { CatalogGroup, KeyDto, SlotDto, Status } from "./types";

/** Thin typed wrappers over the Rust commands. Rejections carry the core's error text. */
export const api = {
  connect: () => invoke<Status>("connect"),
  poll: () => invoke<Status>("poll"),
  layout: () => invoke<KeyDto[]>("get_layout"),
  layer: (layer: number) => invoke<SlotDto[]>("get_layer", { layer }),
  factoryLayer: (layer: number) => invoke<SlotDto[]>("get_factory_layer", { layer }),
  setKey: (layer: number, slot: number, spec: string, force = false) =>
    invoke<SlotDto>("set_key", { layer, slot, spec, force }),
  catalog: () => invoke<CatalogGroup[]>("get_catalog"),
  backupTo: (path: string) => invoke<void>("backup_to", { path }),
  restoreFrom: (path: string) => invoke<void>("restore_from", { path }),
};

export const NEEDS_FORCE = "NEEDS_FORCE:";

export function errorText(e: unknown): string {
  const s = typeof e === "string" ? e : e instanceof Error ? e.message : String(e);
  return s.startsWith(NEEDS_FORCE) ? s.slice(NEEDS_FORCE.length) : s;
}
