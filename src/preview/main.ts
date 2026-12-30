/** The real page, with invented data in place of Rust. Never in the build:
 *  only `preview.html` leads here, and only the development server serves it.
 *
 *  /preview.html?state=playing&theme=dark&screen=games&period=year&bar=off */
import { emit } from "@tauri-apps/api/event";
import { mockIPC, mockWindows } from "@tauri-apps/api/mocks";
import { setTheme, type Period, type Theme } from "../api";
import { statsOf } from "./history";
import { STATES } from "./states";
import "./selector.css";

const address = new URLSearchParams(location.search);
const chosen = (name: string, fallback: string) => address.get(name) ?? fallback;
const state = STATES[chosen("state", "playing")] ?? STATES["playing"];
if (!state) throw new Error("No such state");
let overview = structuredClone(state.overview);
const active = overview.status;

/** Stands for the theme of the window: `theme.ts` reads and follows it. */
const windows = matchMedia("(prefers-color-scheme: dark)");
const theme = Object.assign(new EventTarget(), { matches: windows.matches });
let wanted: Theme = "system";
const applyTheme = () => {
  theme.matches = wanted === "system" ? windows.matches : wanted === "dark";
  theme.dispatchEvent(new Event("change"));
};
windows.addEventListener("change", applyTheme);
const realMatchMedia = window.matchMedia.bind(window);
window.matchMedia = (query) =>
  query.includes("prefers-color-scheme")
    ? (theme as unknown as MediaQueryList)
    : realMatchMedia(query);

let maximized = false;
const changed = () => void emit("overview-changed");

mockWindows("main");
mockIPC(
  (command, payload) => {
    const sent = (payload ?? {}) as Record<string, unknown>;
    switch (command) {
      case "set_theme":
        wanted = sent["theme"] as Theme;
        applyTheme();
        return;
      case "plugin:window|is_maximized":
        return maximized;
      case "plugin:window|toggle_maximize":
        maximized = !maximized;
        void emit("tauri://resize", { width: innerWidth, height: innerHeight });
        return;
    }
    if (command.startsWith("plugin:")) return null;
    if (state.unreadable) throw state.unreadable;
    switch (command) {
      case "overview":
        return structuredClone(overview);
      case "stats":
        return statsOf(state.history, sent["period"] as Period, state.since);
      case "set_paused": {
        const paused = sent["paused"] === true;
        overview = {
          ...overview,
          paused,
          status: paused
            ? { kind: "paused" }
            : active.kind === "paused"
              ? { kind: "waiting", suspended: null }
              : active,
        };
        changed();
        return;
      }
      case "set_ignored":
        overview = {
          ...overview,
          games: overview.games.map((game) =>
            game.id === sent["game"]
              ? { ...game, ignored: sent["ignored"] === true }
              : game,
          ),
        };
        changed();
        return;
      case "game_files":
        return ["jeu_dx11.exe", "jeu_dx12.exe"];
      case "open_windows":
        return {
          windows: [
            { title: "Lune Rousse", path: "D:\\Jeux\\Lune Rousse\\lune.exe", helper: false },
            { title: "Boutique", path: "D:\\Boutique\\boutique.exe", helper: true },
          ],
          refused: 1,
        };
      case "add_game":
        return false;
    }
    return null;
  },
  { shouldMockEvents: true },
);

await setTheme(chosen("theme", "system") as Theme);
await import("../main");

/** Once the page has drawn what it needs. */
function press(selector: string) {
  const target = document.querySelector<HTMLElement>(selector);
  if (target) target.click();
  else requestAnimationFrame(() => press(selector));
}
if (chosen("screen", "overview") === "games") press("#nav-games");
const period = ["week", "month", "year"].indexOf(chosen("period", "week"));
if (period > 0) press(`.picker label:nth-of-type(${period + 1}) input`);

if (chosen("bar", "on") !== "off") addSelector();

function addSelector() {
  const bar = document.createElement("form");
  bar.className = "preview-selector";
  const add = (name: string, options: [string, string][], fallback: string) => {
    const select = document.createElement("select");
    select.name = name;
    select.ariaLabel = name;
    for (const [value, text] of options) select.add(new Option(text, value));
    select.value = chosen(name, fallback);
    bar.append(select);
  };
  add("state", Object.entries(STATES).map(([key, { name }]) => [key, name]), "playing");
  add("theme", [["system", "Système"], ["light", "Clair"], ["dark", "Sombre"]], "system");
  add("screen", [["overview", "Aperçu"], ["games", "Jeux"]], "overview");
  bar.addEventListener("change", (event) => {
    const select = event.target as HTMLSelectElement;
    address.set(select.name, select.value);
    if (select.name === "theme") {
      history.replaceState(null, "", `?${address}`);
      void setTheme(select.value as Theme);
    } else {
      location.search = String(address);
    }
  });
  document.body.append(bar);
}
