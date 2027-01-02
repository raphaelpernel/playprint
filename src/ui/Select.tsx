import { Icon, type IconName } from "../icons";

/** The list of Windows, drawn like the rest where the web view can do it. */
export function Select<T extends string>(props: {
  id: string;
  label: string;
  icon: IconName;
  value: T;
  options: [T, string][];
  onChange: (value: T) => void;
}) {
  return (
    <span className="select">
      <Icon name={props.icon} />
      <select
        id={props.id}
        aria-label={props.label}
        value={props.value}
        onChange={(event) => props.onChange(event.target.value as T)}
      >
        {props.options.map(([value, name]) => (
          <option key={value} value={value}>
            {name}
          </option>
        ))}
      </select>
      <Icon name="down" size={16} />
    </span>
  );
}
