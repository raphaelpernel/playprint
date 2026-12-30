/** Follows the theme of the window, which Rust sets from the player's choice
 *  or leaves to Windows. A change is applied at once. */
export function followTheme() {
  const dark = matchMedia("(prefers-color-scheme: dark)");
  const apply = () => {
    document.documentElement.dataset.theme = dark.matches ? "dark" : "light";
  };
  apply();
  dark.addEventListener("change", apply);
}
