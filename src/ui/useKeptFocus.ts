import { useEffect, useRef } from "react";

/** When a change of the page removes the control that had the focus, inside
 *  `place`, the focus goes to the first of `next` that is there, instead of the
 *  top of the page. Never takes it from somewhere the player put it. */
export function useKeptFocus(place: string, ...next: string[]) {
  const last = useRef<Element>(null);

  useEffect(() => {
    const enter = ({ target }: FocusEvent) => {
      last.current = target instanceof Element && target.closest(place) ? target : null;
    };
    const leave = ({ target }: FocusEvent) =>
      queueMicrotask(() => {
        // Still in the page: the player left it.
        if (target === last.current && last.current?.isConnected) last.current = null;
      });
    document.addEventListener("focusin", enter);
    document.addEventListener("focusout", leave);
    return () => {
      document.removeEventListener("focusin", enter);
      document.removeEventListener("focusout", leave);
    };
  }, [place]);

  // After each drawing: only a control that is gone does something.
  useEffect(() => {
    if (!last.current || last.current.isConnected) return;
    last.current = null;
    if (document.activeElement !== document.body) return;
    for (const selector of next) {
      const target = document.querySelector<HTMLElement>(selector);
      if (target) return target.focus({ preventScroll: true });
    }
  });
}
