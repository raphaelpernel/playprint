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
        d="M8 53V17C8 8.1 15.3 4.9 23 9L51 24.4C58.1 28.3 58.1 35.8 51 39.7L27 53C21.8 56 18 53.3 18 47.3V22.3C18 18.5 20.7 18 24.1 19.8L42.6 30C44.5 31.1 44.4 33 42.6 34L31.4 40.2C28.7 41.7 27.6 40.3 27.6 37.8V31.5"
      />
    </svg>
  );
}
