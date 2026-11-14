/** Shapes returned by the Rust commands (see crates/app/src/commands.rs). */
export interface KeyDto { slot: number; label: string; x: number; y: number; w: number }
export interface SlotDto { slot: number; hex: string; label: string }
export interface CatalogItem { label: string; spec: string; hex: string }
export interface CatalogGroup { name: string; items: CatalogItem[] }
export interface Status { connected: boolean; message: string | null; backupPath: string | null }
