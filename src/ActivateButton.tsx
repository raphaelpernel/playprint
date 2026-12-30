import { useEffect, useRef, useState } from "react";
import { activate } from "./api";

/** The player agrees to the tracking, after having explored without it. The
 *  button then leaves the page: the focus goes to the pause control, which
 *  takes its place. */
export function ActivateButton(props: {
  className?: string;
  /** Where the failure is written, when it is not beside the button. */
  onError?: (error: string) => void;
}) {
  const [error, setError] = useState("");
  const pressed = useRef(false);
  const tell = props.onError ?? setError;

  useEffect(
    () => () => {
      if (!pressed.current) return;
      requestAnimationFrame(() => document.getElementById("pause")?.focus());
    },
    [],
  );

  const press = () => {
    if (pressed.current) return;
    pressed.current = true;
    tell("");
    activate().catch((reason: unknown) => {
      pressed.current = false;
      tell(String(reason));
    });
  };

  return (
    <>
      <button
        type="button"
        className={props.className ?? "button primary"}
        data-activate
        onClick={press}
      >
        Activer le suivi
      </button>
      {error && (
        <p className="failure-text" role="alert">
          {error}
        </p>
      )}
    </>
  );
}
