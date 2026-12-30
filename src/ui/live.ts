import { useSyncExternalStore } from "react";

/** A value that changes outside React: only what reads it is drawn again. */
export function live<T>(initial: T) {
  let value = initial;
  const listeners = new Set<() => void>();
  const subscribe = (listener: () => void) => {
    listeners.add(listener);
    return () => void listeners.delete(listener);
  };
  return {
    get: () => value,
    set(next: T) {
      if (Object.is(next, value)) return;
      value = next;
      for (const listener of listeners) listener();
    },
    /** `read` returns something that `===` can compare. */
    use: <R>(read: (value: T) => R) =>
      useSyncExternalStore(subscribe, () => read(value)),
  };
}
