import { open, save } from "@tauri-apps/plugin-dialog";
import { api, errorText, NEEDS_FORCE } from "./api";
import { renderBoard, type BoardState } from "./keyboard";
import { renderKnob } from "./knob";
import { renderLighting } from "./lighting";
import { renderMac } from "./mac";
import { macroCatalog, renderMacros } from "./macros";
import { invoke } from "@tauri-apps/api/core";
import type { Macro } from "./lib/recorder";
import { renderPicker } from "./picker";
import type { CatalogGroup, KeyDto, SlotDto, Status } from "./types";

const $ = <T extends HTMLElement>(id: string) => document.getElementById(id) as T;

let layout: KeyDto[] = [];
let baseCatalog: CatalogGroup[] = [];
let catalog: CatalogGroup[] = [];
let layer = 0;
const slots: Map<number, SlotDto>[] = [new Map(), new Map()];
const factory: Map<number, string>[] = [new Map(), new Map()];
let selected: number | null = null;
let busy: number | null = null;
let connected = false;
let offlineText = "";
const POLL_MS = 2000;
/** Edits run one at a time, in click order. */
let queue: Promise<unknown> = Promise.resolve();

function setStatus(ok: boolean, text: string) {
  const s = $("status");
  s.textContent = text;
  s.className = `pill ${ok ? "ok" : "bad"}`;
  s.title = text;
}

function boardState(): BoardState {
  return { keys: layout, slots: slots[layer], factory: factory[layer], selected, busy };
}

function redraw() {
  $("board").classList.toggle("offline", !connected);
  renderBoard($("board"), boardState(), pickKey);
  if (selected !== null) renderPanel();
}

function legend(slot: number) {
  return layout.find((k) => k.slot === slot)?.label ?? `slot ${slot}`;
}

function showMsg(text: string, actions?: { label: string; danger?: boolean; run: () => void }[]) {
  const m = $("panel-msg");
  m.hidden = false;
  m.replaceChildren(document.createTextNode(text));
  if (actions?.length) {
    const row = document.createElement("div");
    row.className = "actions";
    for (const a of actions) {
      const b = document.createElement("button");
      b.type = "button";
      b.textContent = a.label;
      if (a.danger) b.className = "danger";
      b.addEventListener("click", a.run);
      row.append(b);
    }
    m.append(row);
  }
}

function hideMsg() {
  $("panel-msg").hidden = true;
}

function renderPanel() {
  if (selected === null) return;
  const cur = slots[layer].get(selected);
  $("panel").hidden = false;
  $("panel-key").textContent = `${legend(selected)} · ${layer === 0 ? "Base" : "Fn"} layer`;
  const c = $("panel-current");
  c.replaceChildren(`Now: ${cur?.label ?? "unknown"} `);
  const code = document.createElement("code");
  code.textContent = cur?.hex ?? "";
  c.append(code);
  if (!connected) {
    showMsg(offlineText || "Keyboard not connected.");
    $("list").replaceChildren();
    ($("reset-key") as HTMLButtonElement).disabled = true;
    return;
  }
  renderPicker($("list"), catalog, ($("search") as HTMLInputElement).value, cur?.hex, choose);
  const fac = factory[layer].get(selected);
  ($("reset-key") as HTMLButtonElement).disabled = !fac || fac === cur?.hex;
}

function pickKey(slot: number) {
  selected = slot;
  hideMsg();
  ($("search") as HTMLInputElement).value = "";
  redraw();
  ($("search") as HTMLInputElement).focus();
}

function apply(slot: number, spec: string, force = false) {
  const l = layer;
  queue = queue.then(async () => {
    busy = slot;
    redraw();
    try {
      const s = await api.setKey(l, slot, spec, force);
      slots[l].set(slot, s);
      hideMsg();
    } catch (e) {
      const t = typeof e === "string" ? e : String(e);
      if (t.startsWith(NEEDS_FORCE)) {
        showMsg(errorText(t), [
          { label: "Do it anyway", danger: true, run: () => { hideMsg(); apply(slot, spec, true); } },
          { label: "Cancel", run: hideMsg },
        ]);
      } else {
        showMsg(errorText(t));
        await refreshStatus();
      }
    } finally {
      busy = null;
      redraw();
    }
  });
}

function choose(spec: string) {
  if (selected !== null) apply(selected, spec);
}

async function loadMacroCatalog() {
  try {
    const dto = await invoke<{ macros: Macro[] }>("get_macros");
    catalog = dto.macros.length ? [...baseCatalog, macroCatalog(dto.macros)] : baseCatalog;
  } catch {
    catalog = baseCatalog;
  }
}

async function loadLayers() {
  for (const l of [0, 1]) {
    const [cur, fac] = await Promise.all([api.layer(l), api.factoryLayer(l).catch(() => [] as SlotDto[])]);
    slots[l] = new Map(cur.map((s) => [s.slot, s]));
    factory[l] = new Map(fac.map((s) => [s.slot, s.hex]));
  }
}

/** Applies a connection status; reloads layers when the board (re)appears. */
async function applyStatus(st: Status) {
  const was = connected;
  connected = st.connected;
  if (!st.connected) {
    offlineText = st.message ?? "Keyboard not connected.";
    setStatus(false, offlineText);
    if (was || selected !== null) redraw();
    return;
  }
  setStatus(true, "Connected (USB-C)");
  if (st.backupPath) $("hint").textContent = `First backup of your keyboard saved to ${st.backupPath}`;
  if (!was) {
    await loadLayers();
    await loadMacroCatalog();
    hideMsg();
    redraw();
  }
}

async function refreshStatus() {
  try {
    connected = false; // connect() re-reads the board
    await applyStatus(await api.connect());
  } catch (e) {
    setStatus(false, errorText(e));
  }
}

function startPolling() {
  setInterval(async () => {
    if (busy !== null) return; // an edit is talking to the board
    try {
      await applyStatus(await api.poll());
    } catch {
      /* the next tick tries again */
    }
  }, POLL_MS);
}

async function init() {
  [layout, baseCatalog] = await Promise.all([api.layout(), api.catalog()]);
  catalog = baseCatalog;
  redraw();
  await refreshStatus();
  startPolling();

  for (const tab of document.querySelectorAll<HTMLButtonElement>('[role="tab"]')) {
    tab.addEventListener("click", () => {
      for (const t of document.querySelectorAll('[role="tab"]')) t.setAttribute("aria-selected", String(t === tab));
      selected = null;
      $("panel").hidden = true;
      const which = tab.dataset.layer;
      $("key-view").hidden = which === "knob" || which === "macros" || which === "lighting" || which === "mac";
      $("knob-view").hidden = which !== "knob";
      $("macros-view").hidden = which !== "macros";
      $("lighting-view").hidden = which !== "lighting";
      $("mac-view").hidden = which !== "mac";
      if (which === "mac") {
        renderMac($("mac-view"), loadLayers).catch((e) => setStatus(false, errorText(e)));
        return;
      }
      if (which === "lighting") {
        renderLighting($("lighting-view"));
        return;
      }
      if (which === "knob") {
        renderKnob($("knob-view")).catch((e) => setStatus(false, errorText(e)));
        return;
      }
      if (which === "macros") {
        renderMacros($("macros-view"), async () => {
          await loadLayers();
          await loadMacroCatalog();
        });
        return;
      }
      layer = Number(tab.dataset.layer);
      redraw();
    });
  }
  $("search").addEventListener("input", renderPanel);
  $("panel-close").addEventListener("click", () => {
    selected = null;
    $("panel").hidden = true;
    redraw();
  });
  $("reset-key").addEventListener("click", () => {
    if (selected === null) return;
    const fac = factory[layer].get(selected);
    if (fac) apply(selected, `raw:${fac}`);
  });
  $("reconnect").addEventListener("click", refreshStatus);
  $("backup").addEventListener("click", async () => {
    const path = await save({ defaultPath: "keyboard.keyknob.json", filters: [{ name: "Keyknob backup", extensions: ["json"] }] });
    if (!path) return;
    try {
      await api.backupTo(path);
      $("hint").textContent = `Saved backup to ${path}`;
    } catch (e) {
      setStatus(false, errorText(e));
    }
  });
  $("restore").addEventListener("click", async () => {
    const path = await open({ multiple: false, filters: [{ name: "Keyknob backup", extensions: ["json"] }] });
    if (!path || Array.isArray(path)) return;
    try {
      await api.restoreFrom(path);
      await loadLayers();
      redraw();
      $("hint").textContent = `Restored key layers from ${path}`;
    } catch (e) {
      setStatus(false, errorText(e));
    }
  });
}

init().catch((e) => setStatus(false, errorText(e)));
