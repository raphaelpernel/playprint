import { onUpdateChanged, readUpdate, type Update } from "../api";
import { live } from "../ui/live";

const update = live<Update | undefined>(undefined);
let asked = 0;
let shown = 0;

/** Reads the state again. Answers may cross: an older one never replaces a newer
 *  one. Without readable data there is nothing to say. */
export async function rereadUpdate() {
  const mine = ++asked;
  const next = await readUpdate().catch(() => undefined);
  if (mine < shown) return;
  shown = mine;
  update.set(next ?? undefined);
}

export function followUpdate() {
  void rereadUpdate();
  return onUpdateChanged(() => void rereadUpdate());
}

export const useUpdate = () => update.use((now) => now);
