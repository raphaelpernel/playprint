import { useEffect, useState } from "react";

const ROW = 43;
/** Under the list: its foot and the margin of the page. */
const FOOT = 66;

/** As many sessions as the window can show without scrolling, four at least. */
export function usePageSize(top: number): number {
  const read = () =>
    Math.min(50, Math.max(4, Math.floor((window.innerHeight - top - FOOT) / ROW)));
  const [size, setSize] = useState(read);
  useEffect(() => {
    const update = () => setSize(read());
    update();
    window.addEventListener("resize", update);
    return () => window.removeEventListener("resize", update);
  });
  return size;
}
