import { onSessionTime, type Overview } from "./api";
import { live } from "./ui/live";

interface Tick {
  gameId: number;
  durationMs: number;
}

const tick = live<Tick | undefined>(undefined);
let session: number | undefined;

/** The session in progress, suspended or not. */
export const openSession = (overview: Overview | undefined) =>
  overview?.recent.find(({ open }) => open);

/** The time to show. Between two observations, Rust has counted a little more
 *  than the overview says; once the game is left, the overview is right. */
export function sessionTime(
  overview: Overview | undefined,
  now: Tick | undefined,
): number | undefined {
  const running = openSession(overview);
  if (!running) return undefined;
  return overview?.status.kind === "inGame" && now?.gameId === running.gameId
    ? Math.max(now.durationMs, running.durationMs)
    : running.durationMs;
}

/** The last second told belongs to one session only. */
export function followSession(overview: Overview) {
  const next = openSession(overview)?.id;
  if (next === session && overview.status.kind === "inGame") return;
  session = next;
  tick.set(undefined);
}

export const followTimer = () => onSessionTime(tick.set);

export const useSessionTime = (overview: Overview | undefined) =>
  tick.use((now) => sessionTime(overview, now));
