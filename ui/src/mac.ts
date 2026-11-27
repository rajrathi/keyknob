import { invoke } from "@tauri-apps/api/core";
import { errorText } from "./api";
import { GLOBE_KEYS, karabinerLine, problem, takenKeys, type Change, type GlobeKey, type MacKeysDto, type MacRemap } from "./lib/macKeys";

type PressState = "f15" | "plain" | "other" | null;

const BREW_KARABINER = "brew install --cask karabiner-elements";

function el<K extends keyof HTMLElementTagNameMap>(tag: K, props: Partial<HTMLElementTagNameMap[K]> = {}, ...kids: (Node | string)[]) {
  const e = Object.assign(document.createElement(tag), props);
  e.append(...kids);
  return e;
}

function link(label: string, which: string) {
  const b = el("button", { type: "button", textContent: label });
  b.addEventListener("click", () => invoke("open_link", { which }).catch(() => {}));
  return b;
}

function checkbox(label: string, checked: boolean, onChange: (on: boolean) => void): HTMLLabelElement {
  const c = document.createElement("input");
  c.type = "checkbox";
  c.checked = checked;
  c.addEventListener("change", () => onChange(c.checked));
  return el("label", { className: "switch" }, c, label);
}

function keySelect(label: string, keys: { code: string; label: string }[], value: string, onChange: (v: string) => void): HTMLSelectElement {
  const s = document.createElement("select");
  s.setAttribute("aria-label", label);
  for (const k of keys) s.append(new Option(k.label, k.code));
  s.value = value;
  s.addEventListener("change", () => onChange(s.value));
  return s;
}

function notOnMac(): HTMLElement {
  return el(
    "div",
    { className: "card" },
    el("h2", { textContent: "Mac keys" }),
    el("p", {
      textContent:
        "Mac-only key changes (Command and Option, the Globe key, anything else) are made in Keyknob on the Mac. They're saved on the Mac and applied there by Karabiner-Elements, so they never reach this computer.",
    }),
    el("p", {
      className: "muted",
      textContent: "Changes on the Base and Fn tabs are stored in the keyboard and apply on every computer. Knob actions are saved per computer.",
    }),
  );
}

function karabinerSetup(dto: MacKeysDto, rerender: () => void): HTMLElement | null {
  const k = dto.karabiner;
  if (k.appInstalled && k.configFound && !k.problem) return null;
  const card = el("div", { className: "card" }, el("h2", { textContent: "First: Karabiner-Elements" }));
  if (!k.appInstalled) {
    card.append(
      el("p", { textContent: "Keyknob uses Karabiner-Elements (free, open source) to make these changes on the Mac. It's also the only way to get a real Globe key from a non-Apple keyboard. Install it from a terminal:" }),
      el("code", { className: "cmd", textContent: BREW_KARABINER }),
    );
  }
  card.append(el("p", { className: "muted", textContent: "Then open Karabiner-Elements once and allow what macOS asks for (its driver extension, and Input Monitoring for karabiner_grabber)." }));
  if (k.problem) card.append(el("p", { className: "bad-text", textContent: k.problem }));
  const again = el("button", { type: "button", textContent: "Check again" });
  again.addEventListener("click", rerender);
  const row = el("div", { className: "row-actions" });
  if (!k.appInstalled) row.append(link("Open the download page", "karabiner-download"));
  else row.append(link("Open Karabiner-Elements", "karabiner-app"));
  row.append(again);
  card.append(row);
  return card;
}

/** The knob press has to send F15 for "Globe on the knob press". */
function pressNote(press: PressState, rerender: () => void): HTMLElement | null {
  if (press === "f15") return null;
  const box = el("div", { className: "msg" });
  if (press === null) {
    box.append("Globe on the knob press needs one keyboard setting (the knob press sends F15). Connect the USB-C cable to set it.");
    return box;
  }
  box.append(
    "Globe on the knob press needs one keyboard setting: the knob press sends F15 instead of Mute. This is the same as “Let Keyknob handle the knob press” on the Knob tab. It's the one part stored in the keyboard; on Linux the press then does what that computer's Knob tab says (Mute by default).",
  );
  const msg = el("p", { className: "muted" });
  const b = el("button", { type: "button", className: "primary", textContent: "Set the knob press" });
  b.addEventListener("click", async () => {
    b.disabled = true;
    try {
      await invoke("knob_press_setup");
      rerender();
    } catch (e) {
      msg.textContent = errorText(e);
      msg.className = "bad-text";
      b.disabled = false;
    }
  });
  box.append(el("div", { className: "actions" }, b), msg);
  return box;
}

function changesCard(dto: MacKeysDto, press: PressState, rerender: () => void): HTMLElement {
  const r: MacRemap = structuredClone(dto.remap);
  const fromLabel = (code: string) => dto.fromKeys.find((k) => k.code === code)?.label ?? code;
  const saved = JSON.stringify(dto.remap);
  const status = el("p");
  const formMsg = el("p", { className: "muted" });
  const changeRows = el("div", { className: "change-rows" });
  const pressSlot = el("div");
  const save = el("button", { type: "button", className: "primary", textContent: "Save and apply" });

  const refresh = () => {
    const dirty = JSON.stringify(r) !== saved;
    const p = problem(r, fromLabel);
    save.disabled = p !== null;
    formMsg.textContent = p ?? (dirty ? "Not saved yet." : "");
    formMsg.className = p ? "bad-text" : "muted";
    const line = karabinerLine(dto.karabiner, dto.remap.swapCommandOption || dto.remap.globe.length > 0 || dto.remap.changes.length > 0);
    status.textContent = line.text;
    status.className = line.ok ? "ok-text" : "bad-text";
    const note = r.globe.includes("knob_press") ? pressNote(press, rerender) : null;
    pressSlot.replaceChildren(...(note ? [note] : []));
  };

  const drawChanges = () => {
    changeRows.replaceChildren();
    r.changes.forEach((c: Change, i) => {
      const taken = takenKeys(r);
      const from = keySelect("Key on the F75", dto.fromKeys.filter((k) => k.code === c.from || !taken.has(k.code)), c.from, (v) => {
        c.from = v;
        refresh();
      });
      const to = keySelect("Becomes on the Mac", dto.toKeys, c.to, (v) => {
        c.to = v;
        refresh();
      });
      const rm = el("button", { type: "button", className: "ghost", textContent: "Remove" });
      rm.setAttribute("aria-label", "Remove this change");
      rm.addEventListener("click", () => {
        r.changes.splice(i, 1);
        drawChanges();
        refresh();
      });
      changeRows.append(el("div", { className: "change-row" }, from, el("span", { className: "muted", textContent: "→" }), to, rm));
    });
  };

  const add = el("button", { type: "button", textContent: "Add a change" });
  add.addEventListener("click", () => {
    const taken = takenKeys(r);
    const used = new Set(r.changes.map((c) => c.from));
    const free = dto.fromKeys.find((k) => !taken.has(k.code) && !used.has(k.code) && k.code !== "f15");
    r.changes.push({ from: free?.code ?? "caps_lock", to: "left_control" });
    drawChanges();
    refresh();
  });

  save.addEventListener("click", async () => {
    save.disabled = true;
    formMsg.textContent = "Saving…";
    formMsg.className = "muted";
    try {
      await invoke("mac_keys_save", { remap: r });
      rerender();
    } catch (e) {
      formMsg.textContent = errorText(e);
      formMsg.className = "bad-text";
      save.disabled = false;
    }
  });

  const globeBoxes = el(
    "div",
    { className: "row-actions" },
    ...GLOBE_KEYS.map(([g, label]) =>
      checkbox(label, r.globe.includes(g), (on) => {
        r.globe = on ? [...r.globe, g as GlobeKey] : r.globe.filter((x) => x !== g);
        drawChanges();
        refresh();
      }),
    ),
  );

  drawChanges();
  const card = el(
    "div",
    { className: "card" },
    el("h2", { textContent: "Mac-only key changes" }),
    el("p", {
      className: "muted",
      textContent:
        "Saved on this Mac and applied by Karabiner-Elements to the F75 only. The keyboard itself isn't changed, so Linux and other computers keep the normal PC layout. Keep the keyboard in Windows mode (Fn+W).",
    }),
    status,
    el("h3", { textContent: "Command and Option" }),
    checkbox("Swap Win and Alt, so the bottom row reads ⌃ Control, ⌥ Option, ⌘ Command like an Apple keyboard (recommended)", r.swapCommandOption, (on) => {
      r.swapCommandOption = on;
      drawChanges();
      refresh();
    }),
    el("h3", { textContent: "🌐 Globe (fn)" }),
    el("p", {
      className: "muted",
      textContent:
        "Tap Globe for the emoji picker, input source or dictation (see “Press 🌐 key to” in Keyboard settings). Hold it with another key for Globe+E, Globe+F (full screen), Globe+arrows (Home/End), Globe+Delete (forward delete).",
    }),
    globeBoxes,
    pressSlot,
    el("p", {
      className: "muted",
      textContent:
        "About the knob press: holding the knob for about 3 seconds switches the keyboard's backlight mode, so it's best for quick taps. For Globe+key shortcuts, also tick Caps Lock or Right Ctrl.",
    }),
    el("h3", { textContent: "Other changes" }),
    changeRows,
    el("div", { className: "row-actions" }, add),
    el("div", { className: "row-actions" }, save, link("Open Keyboard settings", "keyboard-settings")),
    formMsg,
    el("p", {
      className: "muted",
      textContent:
        "Good to know: with Karabiner, F1–F12 behave like an Apple keyboard's top row (brightness, Mission Control, media). Hold Globe for plain F1–F12, or turn on “Use F1, F2, etc. keys as standard function keys” in Keyboard settings.",
    }),
  );
  refresh();
  return card;
}

export async function renderMac(root: HTMLElement): Promise<void> {
  const rerender = () => {
    renderMac(root).catch((e) => root.replaceChildren(el("p", { className: "bad-text", textContent: errorText(e) })));
  };
  const platform = await invoke<string>("platform");
  if (platform !== "macos") {
    root.replaceChildren(notOnMac());
    return;
  }
  const [dto, press] = await Promise.all([
    invoke<MacKeysDto>("mac_keys_get"),
    invoke<PressState>("knob_press_state").catch(() => null),
  ]);
  const cards: HTMLElement[] = [];
  if (dto.warning) cards.push(el("div", { className: "card" }, el("p", { className: "bad-text", textContent: dto.warning })));
  const setup = karabinerSetup(dto, rerender);
  if (setup) cards.push(setup);
  cards.push(changesCard(dto, press, rerender));
  root.replaceChildren(...cards);
}
