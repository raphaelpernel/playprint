import { useEffect, useRef, useState } from "react";

/** One slow action at a time, that the player may stop waiting for. */
export function useTask() {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const current = useRef(0);

  // In development, React runs this twice: an action already started must live on.
  const gone = useRef(false);
  useEffect(() => {
    gone.current = false;
    return () => void (gone.current = true);
  }, []);

  /** Runs `action`, unless one is already running. `done` gets its answer,
   *  except when the player gave up in between. */
  async function run<T>(action: () => Promise<T>, done?: (answer: T) => void) {
    if (busy) return;
    const mine = ++current.current;
    const wanted = () => mine === current.current && !gone.current;
    setBusy(true);
    setError("");
    try {
      const answer = await action();
      if (wanted()) done?.(answer);
    } catch (reason) {
      if (wanted()) setError(String(reason));
    } finally {
      if (wanted()) setBusy(false);
    }
  }

  const cancel = () => {
    current.current++;
    setBusy(false);
    setError("");
  };

  return { busy, error, run, cancel };
}
