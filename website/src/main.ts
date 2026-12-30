import "@fontsource/radio-canada/latin-400.css";
import "@fontsource/radio-canada/latin-500.css";
import "@fontsource/radio-canada/latin-600.css";
import "@fontsource-variable/radio-canada-big/index.css";
import "./style.css";
import { clock, COLOURS, DAY, type Kind } from "./day";
import { FILES, READY, VERSION } from "./downloads";
import { english, french } from "./french";
import type { View } from "./scene";

const base = import.meta.env.BASE_URL;
const one = <T extends HTMLElement>(query: string) => document.querySelector<T>(query)!;
const all = <T extends HTMLElement>(query: string) => [...document.querySelectorAll<T>(query)];

for (const link of all<HTMLAnchorElement>("a[data-os]")) {
  const system = link.dataset.os as keyof typeof FILES;
  if (READY[system]) {
    link.href = `https://github.com/luckyman147/shareluck/releases/download/v${VERSION}/${FILES[system]}`;
  } else {
    link.dataset.t = system === "windows" ? "soonWindows" : "soonUbuntu";
    link.textContent = english[link.dataset.t];
    link.setAttribute("aria-disabled", "true");
  }
}
const command = `sudo apt install ./${FILES.ubuntu}`;
one("#command").textContent = command;
// The visitor's own system comes first.
const linux = /Linux|X11/.test(navigator.userAgent) && !/Android/.test(navigator.userAgent);
document.documentElement.dataset.system = linux ? "ubuntu" : "windows";
if (linux) {
  one(".systems").prepend(one('article[data-system="ubuntu"]'));
  one(".actions").prepend(one('.actions [data-os="ubuntu"]'));
}

let view: View | null = null;
let words = english;
let on = true;
const written = new Map(all("[data-t]").map((e) => [e, e.textContent!]));
const knob = one<HTMLButtonElement>("#knob");

const length = (minutes: number) => (minutes < 60 ? `${minutes} min` : `${Math.floor(minutes / 60)} h ${String(minutes % 60).padStart(2, "0")}`);

function speak(lang: "en" | "fr") {
  words = lang === "fr" ? french : english;
  document.documentElement.lang = lang;
  document.title = words.pageTitle;
  for (const [element, text] of written) element.textContent = lang === "fr" ? french[element.dataset.t!] : text;
  const other = one("#language");
  other.textContent = lang === "fr" ? "English" : "Français";
  other.lang = lang === "fr" ? "en" : "fr";
  for (const image of all<HTMLImageElement>("[data-picture]")) image.src = `${base}app/${image.dataset.picture}-${lang}.png`;
  const sums = new Map<Kind, number>();
  for (const p of DAY) sums.set(p.kind, (sums.get(p.kind) ?? 0) + p.to - p.from);
  one("#totals").replaceChildren(
    ...[...sums].sort((a, b) => b[1] - a[1]).map(([kind, minutes]) => {
      const row = document.createElement("div");
      const [name, time] = [document.createElement("dt"), document.createElement("dd")];
      name.textContent = words[kind];
      name.style.setProperty("--colour", COLOURS[kind]);
      time.textContent = length(minutes);
      row.append(name, time);
      return row;
    }),
  );
  knob.setAttribute("aria-label", on ? words.hide : words.show);
  view?.language(lang);
}

const remembered = () => {
  try {
    return localStorage.getItem("language");
  } catch {
    return null;
  }
};
const asked = new URLSearchParams(location.search).get("lang") ?? remembered() ?? navigator.language;
speak(asked.startsWith("fr") ? "fr" : "en");
one("#language").addEventListener("click", () => {
  const lang = words === english ? "fr" : "en";
  try {
    localStorage.setItem("language", lang);
  } catch {
    // Then the choice only lasts for this visit.
  }
  speak(lang);
});

one("#copy").addEventListener("click", async (event) => {
  const button = event.currentTarget as HTMLElement;
  try {
    await navigator.clipboard.writeText(command);
    button.textContent = words.copied;
    setTimeout(() => (button.textContent = words === french ? french.copy : written.get(button)!), 2000);
  } catch {
    getSelection()?.selectAllChildren(one("#command"));
  }
});

/** Which part of the page is being read: 0 is the first, 1.5 is halfway from the second to the third. */
function reading(sections: HTMLElement[], calm: boolean) {
  const narrow = innerWidth < 860;
  const line = narrow ? innerHeight * 0.72 : innerHeight * 0.5;
  const middles = sections.map((s) => {
    const box = s.getBoundingClientRect();
    // A part taller than the window counts from its first screen.
    return box.top + Math.min(box.height, innerHeight) / 2;
  });
  let i = 0;
  while (i + 1 < middles.length && middles[i + 1] <= line) i++;
  if (i + 1 === middles.length || middles[0] > line) return i;
  const way = (line - middles[i]) / (middles[i + 1] - middles[i]);
  if (calm) return Math.round(i + way);
  // The scene rests while a text is in the middle, and moves in between.
  const t = Math.min(Math.max((way - 0.2) / 0.6, 0), 1);
  return i + t * t * (3 - 2 * t);
}

async function show() {
  const canvas = one<HTMLCanvasElement>("#scene");
  const calm = matchMedia("(prefers-reduced-motion: reduce)").matches;
  try {
    const [{ createView }] = await Promise.all([import("./scene"), document.fonts.load('500 76px "Radio Canada"')]);
    view = createView(canvas, base, calm);
  } catch (error) {
    // Without 3D, the page shows the same things as pictures.
    console.warn("No 3D here:", error);
    document.documentElement.classList.add("flat");
    return;
  }
  const scene = view;
  scene.language(document.documentElement.lang);
  scene.onDraw = ({ x, y, size, shown }) => {
    knob.hidden = !shown;
    knob.style.transform = `translate(${x}px, ${y}px) translate(-50%, -50%)`;
    knob.style.width = knob.style.height = `${Math.max(size, 44)}px`;
  };
  knob.addEventListener("click", () => {
    on = !on;
    scene.toggle(on);
    knob.setAttribute("aria-label", on ? words.hide : words.show);
  });

  const sections = all("main > section");
  const follow = () => scene.go(reading(sections, calm));
  addEventListener("scroll", follow, { passive: true });
  addEventListener("resize", follow);
  follow();

  const tip = one("#tip");
  const find = (event: PointerEvent) => {
    const box = canvas.getBoundingClientRect();
    const [x, y] = [event.clientX - box.left, event.clientY - box.top];
    const inside = x >= 0 && y >= 0 && x <= box.width && y <= box.height && !(event.target as Element).closest("a, button, header, section > div");
    const hit = inside ? scene.point(x, y) : null;
    if (!inside) scene.leave();
    tip.hidden = !hit;
    if (hit) {
      tip.textContent = `${words[hit.piece.kind]}, ${clock(hit.piece.from)} ${words.to} ${clock(hit.piece.to)}`;
      tip.style.transform = `translate(${Math.min(hit.x, box.width - 110)}px, ${hit.y}px) translate(-50%, calc(-100% - 18px))`;
    }
  };
  addEventListener("pointermove", find, { passive: true });
  addEventListener("pointerdown", find, { passive: true });
  addEventListener("scroll", () => (tip.hidden = true), { passive: true });
}
void show();
