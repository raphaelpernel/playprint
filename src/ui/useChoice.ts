import { useRef, useState } from "react";

/** A choice shown and saved at once. If it cannot be saved, `reread` brings the
 *  real one back and the reason stays beside it. */
export function useChoice<T>(
  real: T | undefined,
  save: (value: T) => Promise<unknown>,
  reread: () => Promise<unknown>,
) {
  const [wanted, setWanted] = useState<{ value: T }>();
  const [error, setError] = useState("");
  const last = useRef(0);
  /** One after the other: the last choice is the last one saved. */
  const queue = useRef(Promise.resolve());

  const choose = (value: T) => {
    const mine = ++last.current;
    setWanted({ value });
    setError("");
    queue.current = queue.current.then(async () => {
      let failure = "";
      try {
        await save(value);
      } catch (reason) {
        failure = String(reason);
      }
      if (mine !== last.current) return;
      await reread();
      if (mine !== last.current) return;
      setError(failure);
      setWanted(undefined);
    });
  };

  return { value: wanted ? wanted.value : real, error, choose };
}
