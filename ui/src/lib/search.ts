import type { CatalogGroup } from "../types";

/** Case-insensitive substring filter; exact label matches first; empty groups dropped. */
export function filterCatalog(groups: CatalogGroup[], query: string): CatalogGroup[] {
  const q = query.trim().toLowerCase();
  if (!q) return groups;
  return groups
    .map((g) => {
      const hits = g.items.filter((i) => i.label.toLowerCase().includes(q));
      const exact = hits.filter((i) => i.label.toLowerCase() === q);
      const rest = hits.filter((i) => i.label.toLowerCase() !== q);
      return { name: g.name, items: [...exact, ...rest] };
    })
    .filter((g) => g.items.length > 0);
}
