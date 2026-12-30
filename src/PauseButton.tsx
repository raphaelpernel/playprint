import { useState } from "react";
import { setPaused } from "./api";

export function PauseButton({ paused }: { paused: boolean }) {
  const [error, setError] = useState("");

  const toggle = () => {
    setError("");
    setPaused(!paused).catch((reason: unknown) => setError(String(reason)));
  };

  return (
    <div className="pause">
      <button type="button" className={paused ? "primary" : ""} onClick={toggle}>
        {paused ? "Reprendre" : "Mettre en pause"}
      </button>
      <p className="error" role="alert">
        {error}
      </p>
    </div>
  );
}
