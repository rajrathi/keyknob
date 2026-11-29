import { invoke } from "@tauri-apps/api/core";
import { errorText } from "./api";
import { ALL_APPS, appsIn, fromConfig, pairTurn, rowsFor, toConfig, type KnobConfig, type ModRow, type Row } from "./lib/knobForm";

interface KnobConfigDto { config: KnobConfig; warning: string | null }
interface RunningApp { bundleId: string; name: string }
interface KnobStatus { attached: string[]; error: string | null; needsPermission: string | null }
type PressState = "f15" | "plain" | "other" | null;

const CUSTOM = "__custom";
const UDEV_CMD =
  "sudo cp ~/keyknob/packaging/linux/70-keyknob.rules /etc/udev/rules.d/ && sudo udevadm control --reload && sudo udevadm trigger";

/** [spec, label] in menu order. "" = same as Normal (modifier rows only). */
const LINUX_TURN_PRESETS: [string, string][] = [
  ["native", "Normal (volume)"],
  ["scroll:up:1", "Scroll up"],
  ["scroll:down:1", "Scroll down"],
  ["scroll:up:3", "Scroll up fast"],
  ["scroll:down:3", "Scroll down fast"],
  ["scroll:left:1", "Scroll left"],
  ["scroll:right:1", "Scroll right"],
  ["zoom:out", "Zoom out"],
  ["zoom:in", "Zoom in"],
  ["brightness:-1", "Screen brightness down"],
  ["brightness:+1", "Screen brightness up"],
  ["volume:-3", "Volume down (big steps)"],
  ["volume:+3", "Volume up (big steps)"],
  ["keys:ctrl+shift+tab", "Previous tab"],
  ["keys:ctrl+tab", "Next tab"],
  ["keys:ctrl+z", "Undo"],
  ["keys:ctrl+shift+z", "Redo"],
  ["media:prev", "Previous track"],
  ["media:next", "Next track"],
  ["nothing", "Nothing"],
];
const LINUX_PRESS_PRESETS: [string, string][] = [
  ["native", "Normal (mute)"],
  ["media:play", "Play / pause"],
  ["media:next", "Next track"],
  ["keys:ctrl+w", "Close tab"],
  ["keys:ctrl+0", "Reset zoom"],
  ["keys:win", "Open launcher (Super)"],
  ["nothing", "Nothing"],
];
/** macOS: Command (= "win" in key specs) instead of Ctrl for app shortcuts. */
const MAC_SHORTCUTS: Record<string, [string, string]> = {
  "keys:ctrl+shift+tab": ["keys:win+shift+lbracket", "Previous tab"],
  "keys:ctrl+tab": ["keys:win+shift+rbracket", "Next tab"],
  "keys:ctrl+z": ["keys:win+z", "Undo"],
  "keys:ctrl+shift+z": ["keys:win+shift+z", "Redo"],
  "keys:ctrl+w": ["keys:win+w", "Close tab"],
  "keys:ctrl+0": ["keys:win+0", "Reset zoom"],
  "keys:win": ["keys:win+space", "Spotlight"],
};
const macify = (list: [string, string][]): [string, string][] => list.map(([v, t]) => MAC_SHORTCUTS[v] ?? [v, t]);
/** macOS-only turn actions, offered right after Normal. */
const MAC_TURN_EXTRAS: [string, string][] = [
  ["space:left", "Space left"],
  ["space:right", "Space right"],
  ["apps:prev", "Previous app (⌘Tab)"],
  ["apps:next", "Next app (⌘Tab)"],
];

let TURN_PRESETS = LINUX_TURN_PRESETS;
let PRESS_PRESETS = LINUX_PRESS_PRESETS;
const LINUX_LABELS: Record<ModRow, string> = { none: "Normal", shift: "With Shift", ctrl: "With Ctrl", alt: "With Alt", win: "With Super" };
const MAC_LABELS: Record<ModRow, string> = { none: "Normal", shift: "With ⇧ Shift", ctrl: "With ⌃ Control", alt: "With ⌥ Option", win: "With ⌘ Command" };
let ROW_LABEL = LINUX_LABELS;
let ROWS: ModRow[] = rowsFor("linux");
let CUSTOM_HINT = "keys:ctrl+alt+t · run:firefox · text:hello";

function usePlatform(p: string) {
  const mac = p === "macos";
  const macTurns = macify(LINUX_TURN_PRESETS);
  TURN_PRESETS = mac ? [macTurns[0], ...MAC_TURN_EXTRAS, ...macTurns.slice(1)] : LINUX_TURN_PRESETS;
  PRESS_PRESETS = mac ? macify(LINUX_PRESS_PRESETS) : LINUX_PRESS_PRESETS;
  ROW_LABEL = mac ? MAC_LABELS : LINUX_LABELS;
  ROWS = rowsFor(p);
  CUSTOM_HINT = mac ? "keys:win+shift+4 · run:open -a Safari · text:hello" : "keys:ctrl+alt+t · run:firefox · text:hello";
}

function el<K extends keyof HTMLElementTagNameMap>(tag: K, props: Partial<HTMLElementTagNameMap[K]> = {}, ...kids: (Node | string)[]) {
  const e = Object.assign(document.createElement(tag), props);
  e.append(...kids);
  return e;
}

/** `app` = ALL_APPS or a bundle id: decides what a blank cell means. */
function cell(row: Row, field: "left" | "right" | "press", app: string, onChange: (paired: boolean) => void): HTMLElement {
  const presets = field === "press" ? PRESS_PRESETS : TURN_PRESETS;
  const sel = document.createElement("select");
  sel.setAttribute("aria-label", `${ROW_LABEL[row.mod]}: ${field === "press" ? "press" : `turn ${field}`}`);
  const opt = (value: string, text: string) => {
    const o = document.createElement("option");
    o.value = value;
    o.textContent = text;
    return o;
  };
  if (app !== ALL_APPS) sel.append(opt("", "Same as All apps"));
  else if (row.mod !== "none") sel.append(opt("", "Same as Normal"));
  for (const [v, t] of presets) sel.append(opt(v, t));
  sel.append(opt(CUSTOM, "Custom…"));
  const input = document.createElement("input");
  input.type = "text";
  input.placeholder = CUSTOM_HINT;
  const known = row[field] === "" || presets.some(([v]) => v === row[field]);
  sel.value = known ? row[field] : CUSTOM;
  input.value = known ? "" : row[field];
  input.hidden = known;
  sel.addEventListener("change", () => {
    input.hidden = sel.value !== CUSTOM;
    row[field] = sel.value === CUSTOM ? input.value.trim() : sel.value;
    if (!input.hidden) input.focus();
    const before = field === "left" ? row.right : row.left;
    if (field !== "press") pairTurn(row, field);
    onChange(before !== (field === "left" ? row.right : row.left));
  });
  input.addEventListener("input", () => {
    row[field] = input.value.trim();
    onChange(false);
  });
  return el("td", {}, sel, input);
}

export async function renderKnob(root: HTMLElement): Promise<void> {
  const [dto, status, press, platform] = await Promise.all([
    invoke<KnobConfigDto>("knob_get_config"),
    invoke<KnobStatus>("knob_status"),
    invoke<PressState>("knob_press_state").catch(() => null),
    invoke<string>("platform").catch(() => "linux"),
  ]);
  usePlatform(platform);
  // macOS: Karabiner turns the knob press into Globe before Keyknob sees it
  const pressIsGlobe =
    platform === "macos" &&
    (await invoke<{ remap: { globe: string[] } }>("mac_keys_get").then((d) => d.remap.globe.includes("knob_press")).catch(() => false));
  const byApp = new Map<string, Row[]>([[ALL_APPS, fromConfig(dto.config, ALL_APPS, ROWS)]]);
  if (platform === "macos") for (const a of appsIn(dto.config)) byApp.set(a, fromConfig(dto.config, a, ROWS));
  let current = ALL_APPS;
  let enabled = dto.config.enabled;
  const appNames = new Map<string, string>();
  const running: RunningApp[] = platform === "macos" ? await invoke<RunningApp[]>("knob_running_apps").catch(() => []) : [];
  for (const a of running) appNames.set(a.bundleId, a.name);
  const appLabel = (id: string) => (id === ALL_APPS ? "All apps" : appNames.get(id) ?? id);

  // Helper status
  const helper = el("div", { className: "card" }, el("h2", { textContent: "Knob helper" }));
  if (status.error) {
    helper.append(el("p", { className: "bad-text", textContent: status.error }));
    if (status.needsPermission) {
      const allow = el("button", { type: "button", className: "primary", textContent: "Allow…" });
      allow.addEventListener("click", async () => {
        await invoke("request_permissions").catch(() => {});
        await invoke("open_link", { which: status.needsPermission === "accessibility" ? "accessibility" : "input-monitoring" }).catch(() => {});
      });
      const recheck = el("button", { type: "button", textContent: "Check again" });
      recheck.addEventListener("click", () => renderKnob(root));
      helper.append(el("div", { className: "row-actions" }, allow, recheck));
    } else if (platform === "linux" && /udev|permission|No AULA/i.test(status.error)) {
      helper.append(el("p", { className: "muted", textContent: "Run this once in a terminal, then replug the keyboard:" }), el("code", { className: "cmd", textContent: UDEV_CMD }));
    }
  } else {
    helper.append(el("p", { className: "ok-text", textContent: "Running. Listening to:" }), el("p", { className: "muted", textContent: status.attached.join(" · ") }));
  }
  if (dto.warning) helper.append(el("p", { className: "bad-text", textContent: dto.warning }));

  // Knob press
  const pressCard = el("div", { className: "card" }, el("h2", { textContent: "Knob press" }));
  const pressMsg = el("p", { className: "muted" });
  const pressBtns = el("div", { className: "row-actions" });
  const pressBtn = (label: string, cmd: string, primary = false) => {
    const b = el("button", { type: "button", textContent: label, className: primary ? "primary" : "" });
    b.addEventListener("click", async () => {
      b.disabled = true;
      try {
        await invoke(cmd);
        await renderKnob(root);
      } catch (e) {
        pressMsg.textContent = errorText(e);
        pressMsg.className = "bad-text";
        b.disabled = false;
      }
    });
    return b;
  };
  if (press === "f15") {
    pressMsg.textContent = pressIsGlobe
      ? "The keyboard sends F15 for the press; on this Mac, Karabiner turns it into 🌐 Globe (Mac keys tab). On other computers, Keyknob there decides what it does."
      : "Keyknob handles the press (the keyboard sends F15). Without Keyknob running, pressing the knob does nothing.";
    pressBtns.append(pressBtn("Make the knob press plain again (mute)", "knob_press_plain"));
  } else if (press === "plain") {
    pressMsg.textContent = "The press does the keyboard's default (mute). To give it your own action, let Keyknob handle it. This changes one setting on the keyboard; you can undo it here.";
    pressBtns.append(pressBtn("Let Keyknob handle the knob press", "knob_press_setup", true));
  } else if (press === "other") {
    pressMsg.textContent = "The knob press is set to something else on the Base layer (see the Base tab).";
    pressBtns.append(pressBtn("Let Keyknob handle the knob press", "knob_press_setup"));
  } else {
    pressMsg.textContent = "Connect the keyboard with the USB-C cable to change how the press works.";
  }
  pressCard.append(pressMsg, pressBtns);

  // Actions table
  const saveMsg = el("span", { className: "muted" });
  const dirty = () => {
    saveMsg.textContent = "Not saved yet";
    saveMsg.className = "muted";
  };
  const table = el("table", { className: "knob-table" });
  table.append(el("thead", {}, el("tr", {}, el("th", { textContent: "" }), el("th", { textContent: "Turn left" }), el("th", { textContent: "Turn right" }), el("th", { textContent: "Press" }))));
  const tbody = el("tbody");
  const fillTable = () => {
    tbody.replaceChildren();
    for (const r of byApp.get(current) ?? []) {
      const changed = (paired: boolean) => {
        dirty();
        if (paired) fillTable();
      };
      tbody.append(el("tr", {}, el("td", { textContent: ROW_LABEL[r.mod] }), cell(r, "left", current, changed), cell(r, "right", current, changed), cell(r, "press", current, changed)));
    }
    if (pressIsGlobe) {
      for (const s of tbody.querySelectorAll<HTMLSelectElement>("td:last-child select")) {
        s.disabled = true;
        s.title = "The knob press is 🌐 Globe on this Mac (Mac keys tab)";
      }
    }
  };
  fillTable();
  table.append(tbody);

  // macOS: which app the table is for
  const appBar = el("div", { className: "row-actions" });
  if (platform === "macos") {
    const appSel = document.createElement("select");
    appSel.setAttribute("aria-label", "Knob actions for");
    const addSel = document.createElement("select");
    addSel.setAttribute("aria-label", "App to add");
    const removeBtn = el("button", { type: "button", textContent: "Remove app" });
    const fillApps = () => {
      appSel.replaceChildren(...[...byApp.keys()].map((id) => el("option", { value: id, textContent: appLabel(id) })));
      appSel.value = current;
      const addable = running.filter((a) => !byApp.has(a.bundleId));
      addSel.replaceChildren(
        el("option", { value: "", textContent: addable.length ? "Add an app…" : "No other apps running" }),
        ...addable.map((a) => el("option", { value: a.bundleId, textContent: a.name })),
      );
      addSel.disabled = addable.length === 0;
      removeBtn.hidden = current === ALL_APPS;
    };
    appSel.addEventListener("change", () => {
      current = appSel.value;
      fillApps();
      fillTable();
    });
    addSel.addEventListener("change", () => {
      if (!addSel.value) return;
      current = addSel.value;
      byApp.set(current, fromConfig({ format: 1, enabled, rules: [] }, current, ROWS));
      fillApps();
      fillTable();
      dirty();
    });
    removeBtn.addEventListener("click", () => {
      byApp.delete(current);
      current = ALL_APPS;
      fillApps();
      fillTable();
      dirty();
    });
    fillApps();
    appBar.append(el("label", {}, "Actions for ", appSel), addSel, removeBtn);
  }

  const sw = document.createElement("input");
  sw.type = "checkbox";
  sw.checked = enabled;
  sw.addEventListener("change", () => {
    enabled = sw.checked;
    dirty();
  });
  const save = el("button", { type: "button", className: "primary", textContent: "Save" });
  save.addEventListener("click", async () => {
    save.disabled = true;
    try {
      await invoke("knob_set_config", { config: toConfig(byApp, enabled) });
      saveMsg.textContent = "Saved. The knob uses it right away.";
      saveMsg.className = "ok-text";
    } catch (e) {
      saveMsg.textContent = errorText(e);
      saveMsg.className = "bad-text";
    } finally {
      save.disabled = false;
    }
  });
  const actions = el(
    "div",
    { className: "card" },
    el("h2", { textContent: "What the knob does" }),
    el("p", {
      className: "muted",
      textContent: `Saved on this computer only. Hold ${platform === "macos" ? "⇧, ⌃, ⌥ or ⌘" : "Shift, Ctrl or Alt"} while turning for another set of actions. ${
        platform === "macos" ? "Add an app to give it its own actions; what it leaves on “Same as All apps” follows All apps. " : ""
      }${pressIsGlobe ? "On this Mac the knob press is 🌐 Globe (Mac keys tab)." : "Press actions need the knob press handled by Keyknob (above)."}`,
    }),
    appBar,
    table,
    ...(platform === "macos"
      ? [
          el("p", {
            className: "muted",
            textContent:
              "Space left/right use the Mac's ⌃← / ⌃→ shortcuts (System Settings › Keyboard › Keyboard Shortcuts › Mission Control). The app switcher picks when you let go of the key you're holding, or a moment after the last turn; pressing the knob also picks.",
          }),
        ]
      : []),
    el("div", { className: "row-actions" }, el("label", { className: "switch" }, sw, "Knob actions on"), save, saveMsg),
  );

  root.replaceChildren(helper, pressCard, actions);
}
