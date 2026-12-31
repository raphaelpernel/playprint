import {
  useEffect,
  useId,
  useLayoutEffect,
  useRef,
  type ReactNode,
} from "react";
import { createPortal } from "react-dom";
import { swallowRestOfClick } from "./restOfClick";

/** Over the page, which stops answering. The buttons of the window still do:
 *  that is why this is not `showModal`, which would freeze them too.
 *
 *  The focus goes to the element with `data-first`, else to the first control,
 *  and back to where it was when the dialog leaves. */
export function Dialog(props: {
  title: string;
  onClose: () => void;
  className?: string;
  children: ReactNode;
}) {
  const id = useId();
  const box = useRef<HTMLDivElement>(null);
  const { onClose } = props;

  useLayoutEffect(() => {
    const before = document.activeElement;
    const behind = [...document.querySelectorAll<HTMLElement>(".sidebar, .content, .first-end")];
    for (const element of behind) element.inert = true;
    const first =
      box.current?.querySelector<HTMLElement>("[data-first]") ??
      box.current?.querySelector<HTMLElement>("button, input, select");
    first?.focus();
    return () => {
      swallowRestOfClick();
      for (const element of behind) element.inert = false;
      if (before instanceof HTMLElement && before.isConnected) {
        before.focus({ preventScroll: true });
      }
    };
  }, []);

  useEffect(() => {
    const leave = (event: KeyboardEvent) => {
      if (event.key === "Escape" && !event.defaultPrevented) onClose();
    };
    document.addEventListener("keydown", leave);
    return () => document.removeEventListener("keydown", leave);
  }, [onClose]);

  return createPortal(
    <div className="dialog-place">
      <div
        ref={box}
        className={`dialog ${props.className ?? ""}`}
        role="dialog"
        aria-modal="true"
        aria-labelledby={id}
      >
        <h2 id={id}>{props.title}</h2>
        {props.children}
      </div>
    </div>,
    document.body,
  );
}
