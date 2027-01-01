import { useEffect, useState } from "react";
import { SECOND_CLICK_MS, swallowRestOfClick } from "../ui/restOfClick";

/** "Annuler" comes right under "Mettre à jour": the end of a double click there, or
 *  a key pressed twice, must not stop the download that it has just started. */
export function CancelUpdate({ onCancel }: { onCancel: () => void }) {
  const [isHeld, setIsHeld] = useState(true);
  useEffect(() => {
    // The button takes nothing yet: what is behind it would take the focus.
    swallowRestOfClick();
    const over = setTimeout(() => setIsHeld(false), SECOND_CLICK_MS);
    return () => clearTimeout(over);
  }, []);
  return (
    <button
      type="button"
      id="update-cancel"
      className="button"
      inert={isHeld}
      onClick={() => {
        if (!isHeld) onCancel();
      }}
    >
      Annuler
    </button>
  );
}
