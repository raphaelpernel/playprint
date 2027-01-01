import {
  useEffect,
  useId,
  useLayoutEffect,
  useRef,
  type ReactNode,
} from "react";
import { createPortal } from "react-dom";
import { swallowRestOfClick } from "./restOfClick";

const CONTROLS = "button, input, select, textarea, a[href], [tabindex='0']";

/** Over the page, which stops answering. The buttons of the window still answer
 *  the mouse: that is why this is not `showModal`, which would freeze them too.
 *  Tab turns inside the dialog.
 *
 *  The focus goes to the element with `data-first`, else to the first control,
 *  and back to where it was when the dialog leaves. The question about closing can
 *  come over another one: only the last one takes the keys. */
export function Dialog(props: {
  title: string;
  onClose: () => void;
  className?: string;
  /** The words that cannot wait for the player to look for them. */
  describedBy?: string;
  children: ReactNode;
}) {
  const id = useId();
  const box = useRef<HTMLDivElement>(null);
  const { onClose } = props;

  useLayoutEffect(() => {
    const before = document.activeElement;
    const own = box.current;
    const behind = [
      ...document.querySelectorAll<HTMLElement>(".sidebar, .content, .first-end, .dialog"),
    ].filter((element) => element !== own && !element.inert);
    for (const element of behind) element.inert = true;
    const first =
      box.current?.querySelector<HTMLElement>("[data-first]") ??
      box.current?.querySelector<HTMLElement>("button, input, select");
    first?.focus();
    return () => {
      swallowRestOfClick();
      for (const element of behind) element.inert = false;
      const last = [...document.querySelectorAll(".dialog")].filter((one) => one !== own).at(-1);
      if (last && !last.contains(before)) return;
      if (before instanceof HTMLElement && before.isConnected) {
        before.focus({ preventScroll: true });
      }
    };
  }, []);

  useEffect(() => {
    const leave = (event: KeyboardEvent) => {
      if ([...document.querySelectorAll(".dialog")].at(-1) !== box.current) return;
      if (event.key === "Escape" && !event.defaultPrevented) {
        event.preventDefault();
        onClose();
      }
      if (event.key !== "Tab" || event.defaultPrevented || !box.current) return;
      const inside = [...box.current.querySelectorAll<HTMLElement>(CONTROLS)].filter(
        (control) => !control.matches(":disabled, [tabindex='-1']"),
      );
      const now = inside.findIndex((control) => control === document.activeElement);
      const edge = event.shiftKey ? 0 : inside.length - 1;
      if (now !== edge && now !== -1) return;
      event.preventDefault();
      inside.at(event.shiftKey ? -1 : 0)?.focus();
    };
    document.addEventListener("keydown", leave);
    return () => document.removeEventListener("keydown", leave);
  }, [onClose]);

  return createPortal(
    <div className="dialog-place">
      <div
        ref={box}
        className={`dialog ${props.className ?? ""}`}
        role={props.describedBy ? "alertdialog" : "dialog"}
        aria-modal="true"
        aria-labelledby={id}
        aria-describedby={props.describedBy}
      >
        <h2 id={id}>{props.title}</h2>
        {props.children}
      </div>
    </div>,
    document.body,
  );
}
