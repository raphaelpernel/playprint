import { useEffect, useRef, useState } from "react";

/** One slow action at a time, that the player may stop waiting for. */
export function useTask() {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const current = useRef(0);

  useEffect(() => () => void (current.current = -1), []);

  /** Runs `action`, unless one is already running. `done` gets its answer,
   *  except when the player gave up in between. */
  async function run<T>(action: () => Promise<T>, done?: (answer: T) => void) {
    if (busy) return;
    const mine = ++current.current;
    setBusy(true);
    setError("");
    try {
      const answer = await action();
      if (mine === current.current) done?.(answer);
    } catch (reason) {
      if (mine === current.current) setError(String(reason));
    } finally {
      if (mine === current.current) setBusy(false);
    }
  }

  const cancel = () => {
    current.current++;
    setBusy(false);
    setError("");
  };

  return { busy, error, run, cancel };
}
