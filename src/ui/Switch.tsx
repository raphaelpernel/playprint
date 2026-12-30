/** On or off, applied at once. Its name and what it does are written beside it. */
export function Switch(props: {
  id: string;
  on: boolean;
  /** The element that explains it. */
  describedBy?: string;
  disabled?: boolean;
  onChange: (on: boolean) => void;
}) {
  return (
    <input
      type="checkbox"
      role="switch"
      className="switch"
      id={props.id}
      checked={props.on}
      disabled={props.disabled}
      aria-describedby={props.describedBy}
      onChange={(event) => props.onChange(event.target.checked)}
    />
  );
}
