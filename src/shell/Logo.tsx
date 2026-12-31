import { SYMBOL } from "./symbol";

/** The symbol of the app, in the colours of the theme. */
export function Logo() {
  return (
    <svg width="40" height="40" viewBox="0 0 64 64" aria-hidden="true">
      <defs>
        <linearGradient id="logo" x1="0" y1="0" x2="1" y2="1">
          <stop offset="0" stopColor="var(--logo-from)" />
          <stop offset=".55" stopColor="var(--logo-middle)" />
          <stop offset="1" stopColor="var(--logo-to)" />
        </linearGradient>
      </defs>
      <path
        fill="none"
        stroke="url(#logo)"
        strokeWidth="6"
        strokeLinecap="round"
        strokeLinejoin="round"
        d={SYMBOL}
      />
    </svg>
  );
}
