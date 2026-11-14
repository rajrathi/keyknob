import { invoke } from "@tauri-apps/api/core";
import { errorText } from "./api";
import { record, remapFor, stepLabel, type KeyEv, type Macro } from "./lib/recorder";

interface MacrosDto { macros: Macro[]; bytesUsed: number; capacity: number }
interface Item extends Macro { id: string }

let original: string[] = [];
let items: Item[] = [];
let capacity = 10240;
let selected = 0;
let nextId = 0;
let recording: KeyEv[] | null = null;
let dirty = false;
let onSaved: () => void = () => {};

const newId = () => `m${nextId++}`;

function el<K extends keyof HTMLElementTagNameMap>(tag: K, text = "", cls = ""): HTMLElementTagNameMap[K] {
  const e = document.createElement(tag);
  if (text) e.textContent = text;
  if (cls) e.className = cls;
  return e;
}
function button(text: string, onClick: () => void, cls = ""): HTMLButtonElement {
  const b = el("button", text, cls);
  b.type = "button";
  b.addEventListener("click", onClick);
  return b;
}
function bytesUsed(): number {
  if (!items.length) return 0;
  return items.reduce((n, m) => n + 4 + 1 + Math.min(30, m.name.length) * 2 + m.steps.length * 4, 0);
}

const onKey = (e: KeyboardEvent) => {
  if (!recording) return;
  e.preventDefault();
  e.stopPropagation();
  recording.push({ type: e.type === "keydown" ? "down" : "up", code: e.code, t: e.timeStamp });
};

/** Loads macros from the keyboard and draws the tab. `saved` runs after a save (keys may have moved). */
export async function renderMacros(root: HTMLElement, saved: () => void): Promise<void> {
  onSaved = saved;
  root.replaceChildren(el("p", "Reading macros from the keyboard…", "muted"));
  try {
    const dto = await invoke<MacrosDto>("get_macros");
    items = dto.macros.map((m) => ({ ...m, id: newId() }));
    original = items.map((m) => m.id);
    capacity = dto.capacity;
    selected = 0;
    dirty = false;
    draw(root);
  } catch (e) {
    root.replaceChildren(el("p", errorText(e), "bad-text"));
  }
}

function draw(root: HTMLElement, message?: { text: string; ok: boolean }) {
  const head = el("div", "", "card");
  const used = bytesUsed();
  head.append(el("h2", "Macros on the keyboard"));
  head.append(el("p", "Macros are stored on the keyboard, so they work on any computer. Assign one to a key from the Base or Fn tab (look for the Macros group).", "muted"));
  const meter = el("div", "", "meter");
  const bar = el("span");
  bar.style.width = `${Math.min(100, (used / capacity) * 100)}%`;
  meter.append(bar);
  head.append(meter, el("p", `${used} of ${capacity} bytes used`, "muted"));
  const actions = el("div", "", "row-actions");
  actions.append(
    button("New macro", () => {
      items.push({ id: newId(), name: `Macro ${items.length + 1}`, steps: [] });
      selected = items.length - 1;
      dirty = true;
      draw(root);
    }),
    button(dirty ? "Save to keyboard" : "Saved", () => save(root), "primary"),
    button("Reload from keyboard", () => renderMacros(root, onSaved)),
  );
  if (message) actions.append(el("span", message.text, message.ok ? "ok-text" : "bad-text"));
  else if (dirty) actions.append(el("span", "Not saved yet", "muted"));
  head.append(actions);

  const layout = el("div", "", "macro-layout");
  const list = el("div", "", "macro-list");
  if (!items.length) list.append(el("p", "No macros yet.", "muted"));
  items.forEach((m, i) => {
    const b = button(`${i + 1}. ${m.name || "(no name)"}`, () => {
      selected = i;
      draw(root);
    });
    if (i === selected) b.setAttribute("aria-current", "true");
    list.append(b);
  });
  layout.append(list);
  const m = items[selected];
  if (m) layout.append(editor(root, m));
  root.replaceChildren(head, layout);
}

function editor(root: HTMLElement, m: Item): HTMLElement {
  const card = el("div", "", "card");
  const nameField = el("label", "Name (up to 30 characters)", "field");
  const name = el("input");
  name.value = m.name;
  name.maxLength = 30;
  name.addEventListener("input", () => {
    m.name = name.value;
    dirty = true;
  });
  name.addEventListener("change", () => draw(root));
  nameField.append(name);
  card.append(nameField);

  const steps = el("div", "", "steps");
  if (!m.steps.length) steps.append(el("span", "No steps. Record some keys or type text below.", "muted"));
  for (const s of m.steps) steps.append(el("span", stepLabel(s), "chip"));
  card.append(steps);

  const rec = el("div", "", "row-actions");
  const recBtn = button(recording ? "Stop recording" : "Record keys", () => {
    if (!recording) {
      recording = [];
      window.addEventListener("keydown", onKey, true);
      window.addEventListener("keyup", onKey, true);
    } else {
      window.removeEventListener("keydown", onKey, true);
      window.removeEventListener("keyup", onKey, true);
      m.steps.push(...record(recording));
      recording = null;
      dirty = true;
    }
    draw(root);
  }, recording ? "recording" : "");
  rec.append(recBtn);
  if (recording) rec.append(el("span", "Recording… press keys on your keyboard, then click Stop.", "bad-text"));
  rec.append(
    button("Clear steps", () => {
      m.steps = [];
      dirty = true;
      draw(root);
    }),
  );
  card.append(rec);

  const textRow = el("div", "", "row-actions");
  const text = el("input");
  text.placeholder = "Text to type, e.g. hello@example.com";
  text.style.flex = "1";
  const delay = el("input");
  delay.type = "number";
  delay.min = "0";
  delay.value = "10";
  delay.style.width = "80px";
  delay.title = "Delay between steps (ms)";
  textRow.append(
    text,
    delay,
    button("Add text", async () => {
      if (!text.value) return;
      const made = await invoke<Macro>("macro_from_text", { name: m.name, text: text.value, delayMs: Number(delay.value) || 0 });
      m.steps.push(...made.steps);
      dirty = true;
      draw(root);
    }),
  );
  card.append(el("p", "Or type the text it should enter (US layout; other characters are skipped). The number is the delay between key steps in ms.", "muted"), textRow);

  const i = items.indexOf(m);
  const manage = el("div", "", "row-actions");
  manage.append(
    button("Move up", () => {
      if (i > 0) [items[i - 1], items[i]] = [items[i], items[i - 1]];
      selected = Math.max(0, i - 1);
      dirty = true;
      draw(root);
    }),
    button("Move down", () => {
      if (i < items.length - 1) [items[i + 1], items[i]] = [items[i], items[i + 1]];
      selected = Math.min(items.length - 1, i + 1);
      dirty = true;
      draw(root);
    }),
    button("Delete macro", () => {
      items.splice(i, 1);
      selected = Math.max(0, i - 1);
      dirty = true;
      draw(root);
    }, "danger"),
  );
  card.append(manage, el("p", "Moving or deleting a macro updates the keys that use it when you save; keys using a deleted macro are cleared.", "muted"));
  return card;
}

async function save(root: HTMLElement) {
  try {
    await invoke("save_macros", {
      macros: items.map(({ name, steps }) => ({ name, steps })),
      remap: remapFor(original, items.map((m) => m.id)),
    });
    original = items.map((m) => m.id);
    dirty = false;
    draw(root, { text: "Saved to the keyboard and checked.", ok: true });
    onSaved();
  } catch (e) {
    draw(root, { text: errorText(e), ok: false });
  }
}

/** Picker entries: each macro × mode. */
export function macroCatalog(ms: Macro[]) {
  const hex = (mode: number, i: number) => `03${mode.toString(16).padStart(2, "0")}01${i.toString(16).padStart(2, "0")}`;
  return {
    name: "Macros",
    items: ms.flatMap((m, i) => {
      const n = m.name || `Macro ${i + 1}`;
      return [
        { label: `${n}: play once`, spec: `macro:${i + 1}:once`, hex: hex(1, i) },
        { label: `${n}: repeat while held`, spec: `macro:${i + 1}:held`, hex: hex(2, i) },
        { label: `${n}: on/off toggle`, spec: `macro:${i + 1}:toggle`, hex: hex(4, i) },
      ];
    }),
  };
}
