import { invoke } from "@tauri-apps/api/core";
import { errorText } from "./api";
import { fromConfig, toConfig, type KnobConfig, type ModRow, type Row } from "./lib/knobForm";

interface KnobConfigDto { config: KnobConfig; warning: string | null }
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

let TURN_PRESETS = LINUX_TURN_PRESETS;
let PRESS_PRESETS = LINUX_PRESS_PRESETS;
let ROW_LABEL: Record<ModRow, string> = { none: "Normal", shift: "With Shift", ctrl: "With Ctrl", alt: "With Alt" };
let CUSTOM_HINT = "keys:ctrl+alt+t · run:firefox · text:hello";

function usePlatform(p: string) {
  const mac = p === "macos";
  TURN_PRESETS = mac ? macify(LINUX_TURN_PRESETS) : LINUX_TURN_PRESETS;
  PRESS_PRESETS = mac ? macify(LINUX_PRESS_PRESETS) : LINUX_PRESS_PRESETS;
  ROW_LABEL = mac
    ? { none: "Normal", shift: "With ⇧ Shift", ctrl: "With ⌃ Control", alt: "With ⌥ Option" }
    : { none: "Normal", shift: "With Shift", ctrl: "With Ctrl", alt: "With Alt" };
  CUSTOM_HINT = mac ? "keys:win+shift+4 · run:open -a Safari · text:hello" : "keys:ctrl+alt+t · run:firefox · text:hello";
}

function el<K extends keyof HTMLElementTagNameMap>(tag: K, props: Partial<HTMLElementTagNameMap[K]> = {}, ...kids: (Node | string)[]) {
  const e = Object.assign(document.createElement(tag), props);
  e.append(...kids);
  return e;
}

function cell(row: Row, field: "left" | "right" | "press", onChange: () => void): HTMLElement {
  const presets = field === "press" ? PRESS_PRESETS : TURN_PRESETS;
  const sel = document.createElement("select");
  sel.setAttribute("aria-label", `${ROW_LABEL[row.mod]}: ${field === "press" ? "press" : `turn ${field}`}`);
  const opt = (value: string, text: string) => {
    const o = document.createElement("option");
    o.value = value;
    o.textContent = text;
    return o;
  };
  if (row.mod !== "none") sel.append(opt("", "Same as Normal"));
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
    onChange();
  });
  input.addEventListener("input", () => {
    row[field] = input.value.trim();
    onChange();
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
  const rows = fromConfig(dto.config);
  let enabled = dto.config.enabled;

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
  for (const r of rows) tbody.append(el("tr", {}, el("td", { textContent: ROW_LABEL[r.mod] }), cell(r, "left", dirty), cell(r, "right", dirty), cell(r, "press", dirty)));
  table.append(tbody);
  if (pressIsGlobe) {
    for (const s of tbody.querySelectorAll<HTMLSelectElement>("td:last-child select")) {
      s.disabled = true;
      s.title = "The knob press is 🌐 Globe on this Mac (Mac keys tab)";
    }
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
      await invoke("knob_set_config", { config: toConfig(rows, enabled) });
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
      textContent: `Saved on this computer only. Hold ${platform === "macos" ? "Shift, Control or Option" : "Shift, Ctrl or Alt"} while turning for a second set of actions. ${
        pressIsGlobe ? "On this Mac the knob press is 🌐 Globe (Mac keys tab)." : "Press actions need the knob press handled by Keyknob (above)."
      }`,
    }),
    table,
    el("div", { className: "row-actions" }, el("label", { className: "switch" }, sw, "Knob actions on"), save, saveMsg),
  );

  root.replaceChildren(helper, pressCard, actions);
}
