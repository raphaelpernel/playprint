import { useEffect, useState } from "react";
import { SECOND_CLICK_MS, swallowRestOfClick } from "./restOfClick";

/** True for a moment once `going` is over: what takes the place of a button then
 *  must not get the end of a double click, or a key pressed twice, meant for it. */
export function useHeldAfter(going: boolean) {
  const [wasGoing, setWasGoing] = useState(going);
  const [isHeld, setIsHeld] = useState(false);
  if (wasGoing !== going) {
    setWasGoing(going);
    setIsHeld(!going);
  }
  useEffect(() => {
    if (!isHeld) return;
    swallowRestOfClick();
    const over = setTimeout(() => setIsHeld(false), SECOND_CLICK_MS);
    return () => clearTimeout(over);
  }, [isHeld]);
  return isHeld;
}
