import type { ReactNode } from "react";
import { Switch } from "./Switch";

/** One choice: its name, what it does, its control, and what went wrong. */
export function Setting(props: {
  title: ReactNode;
  children?: ReactNode;
  control?: ReactNode;
  error?: string | undefined;
}) {
  return (
    <div className="setting">
      <div className="setting-words">
        <p className="setting-title">{props.title}</p>
        {props.children}
        {props.error && (
          <p className="failure-text" role="alert">
            {props.error}
          </p>
        )}
      </div>
      {props.control}
    </div>
  );
}

export function SwitchSetting(props: {
  id: string;
  title: string;
  on: boolean;
  disabled?: boolean;
  error?: string | undefined;
  children: ReactNode;
  onChange: (on: boolean) => void;
}) {
  return (
    <Setting
      title={<label htmlFor={props.id}>{props.title}</label>}
      error={props.error}
      control={
        <Switch
          id={props.id}
          on={props.on}
          disabled={props.disabled ?? false}
          describedBy={`${props.id}-about`}
          onChange={props.onChange}
        />
      }
    >
      <div id={`${props.id}-about`} className="setting-about">
        {props.children}
      </div>
    </Setting>
  );
}
