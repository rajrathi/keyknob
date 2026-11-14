import { invoke } from "@tauri-apps/api/core";
import { errorText } from "./api";

interface Settings { brightness: number; speed: number; colour: number }
interface LightingDto {
  effect: number;
  settings: Settings | null;
  sleepSeconds: number | null;
  effects: { id: number; name: string }[];
  sleepChoices: number[];
}

const COLOURS: [string, string][] = [
  ["Red", "#ef4444"], ["Green", "#22c55e"], ["Blue", "#3b82f6"], ["Yellow", "#eab308"],
  ["Magenta", "#d946ef"], ["Cyan", "#06b6d4"], ["White", "#f8fafc"], ["Random", "conic-gradient(#ef4444, #eab308, #22c55e, #06b6d4, #3b82f6, #d946ef, #ef4444)"],
];
const APPLY_MS = 300;

function minutes(s: number): string {
  return s < 60 ? `${s} s` : s % 60 ? `${s / 60} min` : `${s / 60} min`;
}

export async function renderLighting(root: HTMLElement): Promise<void> {
  root.replaceChildren(Object.assign(document.createElement("p"), { className: "muted", textContent: "Reading lighting settings…" }));
  let dto: LightingDto;
  try {
    dto = await invoke<LightingDto>("get_lighting");
  } catch (e) {
    root.replaceChildren(Object.assign(document.createElement("p"), { className: "bad-text", textContent: errorText(e) }));
    return;
  }
  let effect = dto.effect;
  let settings: Settings = dto.settings ?? { brightness: 9, speed: 3, colour: 7 };
  let sleep: number | null = dto.sleepSeconds;
  let timer: number | undefined;

  const card = document.createElement("div");
  card.className = "card";
  const h = document.createElement("h2");
  h.textContent = "Lighting";
  const note = document.createElement("p");
  note.className = "muted";
  note.textContent = "Changes apply to the keyboard straight away and are checked. Settings are remembered per effect.";
  const status = document.createElement("p");
  status.className = "muted";

  const form = document.createElement("div");
  form.className = "grid-form";
  const row = (label: string, control: HTMLElement) => {
    const l = document.createElement("label");
    l.textContent = label;
    form.append(l, control);
  };

  const effectSel = document.createElement("select");
  for (const e of dto.effects) effectSel.append(new Option(e.name, String(e.id)));
  effectSel.value = String(effect);
  row("Effect", effectSel);

  const range = (min: number, max: number, value: number) => {
    const r = document.createElement("input");
    r.type = "range";
    r.min = String(min);
    r.max = String(max);
    r.value = String(value);
    return r;
  };
  const bright = range(0, 9, settings.brightness);
  const speed = range(0, 4, settings.speed);
  row("Brightness", bright);
  row("Speed", speed);

  const sw = document.createElement("div");
  sw.className = "swatches";
  const swatchBtns = COLOURS.map(([name, css], i) => {
    const b = document.createElement("button");
    b.type = "button";
    b.className = "swatch";
    b.title = name;
    b.setAttribute("aria-label", name);
    b.style.background = css;
    b.addEventListener("click", () => {
      settings.colour = i;
      sync();
      queue();
    });
    sw.append(b);
    return b;
  });
  row("Colour", sw);

  const sleepSel = document.createElement("select");
  sleepSel.append(new Option("Never", ""));
  for (const s of dto.sleepChoices) sleepSel.append(new Option(`After ${minutes(s)}`, String(s)));
  sleepSel.value = sleep === null ? "" : String(sleep);
  row("Sleep (wireless only)", sleepSel);

  function sync() {
    const off = effect === 0;
    for (const c of [bright, speed]) c.disabled = off;
    swatchBtns.forEach((b, i) => {
      b.disabled = off;
      b.setAttribute("aria-pressed", String(i === settings.colour));
    });
  }

  async function apply() {
    status.textContent = "Saving…";
    status.className = "muted";
    try {
      const got = await invoke<LightingDto>("set_lighting", { change: { effect, settings: effect === 0 ? null : settings, sleepSeconds: sleep } });
      status.textContent = "Saved to the keyboard.";
      status.className = "ok-text";
      if (got.settings) settings = got.settings;
    } catch (e) {
      status.textContent = errorText(e);
      status.className = "bad-text";
    }
  }
  function queue() {
    window.clearTimeout(timer);
    timer = window.setTimeout(apply, APPLY_MS);
  }

  effectSel.addEventListener("change", async () => {
    effect = Number(effectSel.value);
    // show the chosen effect's own remembered settings
    await apply();
    try {
      const now = await invoke<LightingDto>("get_lighting");
      if (now.settings) settings = now.settings;
      bright.value = String(settings.brightness);
      speed.value = String(settings.speed);
    } catch {
      /* status already shows the error */
    }
    sync();
  });
  bright.addEventListener("input", () => {
    settings.brightness = Number(bright.value);
    queue();
  });
  speed.addEventListener("input", () => {
    settings.speed = Number(speed.value);
    queue();
  });
  sleepSel.addEventListener("change", () => {
    sleep = sleepSel.value === "" ? null : Number(sleepSel.value);
    queue();
  });

  sync();
  card.append(h, note, form, status);
  root.replaceChildren(card);
}
