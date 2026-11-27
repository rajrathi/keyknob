import { invoke } from "@tauri-apps/api/core";
import { errorText } from "./api";
import { FN_CHOICES, GLOBE_CHOICES, fnKeyName, globeSummary, keyName, type GlobeState } from "./lib/globeView";

interface KarabinerStatus { appInstalled: boolean; configFound: boolean; ruleInstalled: boolean; problem: string | null }

const BREW_KARABINER = "brew install --cask karabiner-elements";

function el<K extends keyof HTMLElementTagNameMap>(tag: K, props: Partial<HTMLElementTagNameMap[K]> = {}, ...kids: (Node | string)[]) {
  const e = Object.assign(document.createElement(tag), props);
  e.append(...kids);
  return e;
}

function select(label: string, choices: number[], value: number, recommended: number): HTMLSelectElement {
  const s = document.createElement("select");
  s.setAttribute("aria-label", label);
  for (const c of choices) s.append(new Option(c === recommended ? `${keyName(c)} (recommended)` : keyName(c), String(c)));
  s.value = String(value);
  return s;
}

/** A button that runs `work`, shows its error in `msg`, then re-renders. */
function action(label: string, msg: HTMLElement, work: () => Promise<unknown>, rerender: () => void, primary = false) {
  const b = el("button", { type: "button", textContent: label, className: primary ? "primary" : "" });
  b.addEventListener("click", async () => {
    b.disabled = true;
    msg.textContent = "Working…";
    msg.className = "muted";
    try {
      await work();
      rerender();
    } catch (e) {
      msg.textContent = errorText(e);
      msg.className = "bad-text";
      b.disabled = false;
    }
  });
  return b;
}

function link(label: string, which: string) {
  const b = el("button", { type: "button", textContent: label });
  b.addEventListener("click", () => invoke("open_link", { which }).catch(() => {}));
  return b;
}

function globeCard(state: GlobeState | null, rerender: () => void, boardChanged: () => Promise<void>): HTMLElement {
  const card = el("div", { className: "card" }, el("h2", { textContent: "Globe (fn) key" }));
  card.append(
    el("p", {
      className: "muted",
      textContent:
        "macOS only gives the real Globe key to Apple keyboards. Keyknob makes one key on the F75 send F16, and a Karabiner-Elements rule (below) turns that F16 into Globe. You get Globe+E for emoji, Globe+F for full screen, Globe+arrows for Home/End, Globe+Delete to delete forward, and the “Press 🌐 key” setting.",
    }),
  );
  const msg = el("p", { className: "muted" });
  if (!state) {
    card.append(el("p", { className: "bad-text", textContent: "Connect the keyboard with the USB-C cable (switch set to wired) to set this up." }));
    return card;
  }
  card.append(el("p", { className: state.globeSlots.length ? "ok-text" : "muted", textContent: globeSummary(state) }));

  const globe = select("Key to use as Globe", GLOBE_CHOICES, state.globeSlots[0] ?? 53, 53);
  const fnTo = select("New place for the keyboard's Fn", FN_CHOICES, 59, 59);
  const fnRow = el("label", { className: "field" }, "Move the keyboard's own Fn (lighting, Bluetooth, Mac mode…) to", fnTo);
  const showFnRow = () => {
    fnRow.hidden = !(Number(globe.value) === 53 && state.fnSlots.length === 1 && state.fnSlots[0] === 53);
  };
  globe.addEventListener("change", showFnRow);
  showFnRow();

  const form = el("div", { className: "row-actions" }, el("label", { className: "field" }, "Key to use as Globe", globe), fnRow);
  const buttons = el("div", { className: "row-actions" });
  buttons.append(
    action(
      state.globeSlots.length ? "Update the keyboard" : "Write to the keyboard",
      msg,
      async () => {
        await invoke("globe_setup", { globe: Number(globe.value), fnTo: fnRow.hidden ? null : Number(fnTo.value) });
        await boardChanged();
      },
      rerender,
      true,
    ),
  );
  if (state.globeSlots.length) {
    buttons.append(
      action("Undo (put these keys back)", msg, async () => {
        await invoke("globe_undo");
        await boardChanged();
      }, rerender),
    );
  }
  card.append(
    form,
    buttons,
    msg,
    el("p", {
      className: "muted",
      textContent: "This is stored on the keyboard. On Linux or Windows the Globe key just sends F16, which does nothing unless you give it a job.",
    }),
  );
  return card;
}

async function karabinerCard(platform: string, rerender: () => void): Promise<HTMLElement> {
  const card = el("div", { className: "card" }, el("h2", { textContent: "Karabiner-Elements (turns F16 into Globe)" }));
  const msg = el("p", { className: "muted" });
  if (platform !== "macos") {
    const rule = await invoke<string>("karabiner_rule");
    card.append(
      el("p", { className: "muted", textContent: "This part happens on the Mac: install Keyknob there and click “Turn on Keyknob's Globe rule”. To do it by hand, save this as ~/.config/karabiner/assets/complex_modifications/keyknob.json on the Mac, then in Karabiner-Elements: Complex Modifications → Add predefined rule → Keyknob → Enable." }),
      el("details", {}, el("summary", { textContent: "Show the rule" }), el("code", { className: "cmd", textContent: rule })),
    );
    return card;
  }
  let st: KarabinerStatus;
  try {
    st = await invoke<KarabinerStatus>("karabiner_status");
  } catch (e) {
    card.append(el("p", { className: "bad-text", textContent: errorText(e) }));
    return card;
  }
  const buttons = el("div", { className: "row-actions" });
  if (!st.appInstalled) {
    card.append(
      el("p", { textContent: "Karabiner-Elements isn't installed. It's free and open source. Install it from a terminal:" }),
      el("code", { className: "cmd", textContent: BREW_KARABINER }),
      el("p", { className: "muted", textContent: "Then open Karabiner-Elements once and allow what macOS asks for (its driver extension, and Input Monitoring for karabiner_grabber)." }),
    );
    buttons.append(link("Open the download page", "karabiner-download"));
    buttons.append(action("Check again", msg, async () => {}, rerender));
  } else if (st.ruleInstalled) {
    card.append(el("p", { className: "ok-text", textContent: "Keyknob's Globe rule is on. Karabiner picks up changes by itself." }));
    buttons.append(link("Open Karabiner-Elements", "karabiner-app"), action("Turn the rule off", msg, () => invoke("karabiner_remove"), rerender));
  } else {
    card.append(
      el("p", { textContent: st.configFound ? "Karabiner-Elements is installed. Keyknob's rule isn't on yet." : "Karabiner-Elements is installed but hasn't been opened yet. Open it once first (it asks for permissions), then come back." }),
    );
    buttons.append(action("Turn on Keyknob's Globe rule", msg, () => invoke("karabiner_install"), rerender, true));
    if (!st.configFound) buttons.append(link("Open Karabiner-Elements", "karabiner-app"));
  }
  if (st.problem) card.append(el("p", { className: "bad-text", textContent: st.problem }));
  card.append(
    buttons,
    msg,
    el("p", {
      className: "muted",
      textContent:
        "Good to know: with Karabiner, F1–F12 behave like an Apple keyboard's top row (brightness, Mission Control, media). Hold Globe for plain F1–F12, or turn on “Use F1, F2, etc. keys as standard function keys” in Keyboard settings. “Press 🌐 key to” is in Keyboard settings too.",
    }),
    el("div", { className: "row-actions" }, link("Open Keyboard settings", "keyboard-settings")),
  );
  return card;
}

function modsCard(state: GlobeState | null): HTMLElement {
  const fn = state ? fnKeyName(state) : "Fn";
  return el(
    "div",
    { className: "card" },
    el("h2", { textContent: "Command and Option" }),
    el("p", {
      textContent: `Press ${fn}+E once: the keyboard switches to Mac mode and the bottom row reads Control, Option, Command, like an Apple keyboard. ${fn}+W switches back to Windows mode. (Whether the keyboard keeps the mode after unplugging isn't checked yet: if Command and Option swap back, press ${fn}+E again.)`,
    }),
    el("p", { className: "muted", textContent: "Mac mode swaps the Win and Alt keys inside the keyboard, so nothing needs to change on the Mac." }),
  );
}

/** `boardChanged` reloads the Base/Fn tabs after keys were written. */
export async function renderMac(root: HTMLElement, boardChanged: () => Promise<void>): Promise<void> {
  const rerender = () => {
    renderMac(root, boardChanged).catch((e) => root.replaceChildren(el("p", { className: "bad-text", textContent: errorText(e) })));
  };
  const [platform, state] = await Promise.all([
    invoke<string>("platform"),
    invoke<GlobeState | null>("globe_state").catch(() => null),
  ]);
  root.replaceChildren(globeCard(state, rerender, boardChanged), await karabinerCard(platform, rerender), modsCard(state));
}
