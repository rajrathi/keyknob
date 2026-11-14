import { filterCatalog } from "./lib/search";
import type { CatalogGroup } from "./types";

/** Renders the grouped, filtered function list. */
export function renderPicker(
  root: HTMLElement,
  groups: CatalogGroup[],
  query: string,
  currentHex: string | undefined,
  onChoose: (spec: string, label: string) => void,
): void {
  const frag = document.createDocumentFragment();
  const hits = filterCatalog(groups, query);
  if (hits.length === 0) {
    const p = document.createElement("p");
    p.className = "hint";
    p.textContent = "Nothing matches. Try another word.";
    frag.append(p);
  }
  for (const g of hits) {
    const h = document.createElement("div");
    h.className = "group-name";
    h.textContent = g.name;
    frag.append(h);
    for (const it of g.items) {
      const b = document.createElement("button");
      b.type = "button";
      b.className = "item";
      b.textContent = it.label;
      if (it.hex === currentHex) {
        b.classList.add("current");
        b.setAttribute("aria-current", "true");
      }
      b.addEventListener("click", () => onChoose(it.spec, it.label));
      frag.append(b);
    }
  }
  root.replaceChildren(frag);
}
