import { useState } from "react";
import { setPaused, type Overview, type Status } from "../api";
import { ActivateButton } from "../ActivateButton";
import { Cover } from "../Cover";
import { clock } from "../format";
import { Icon } from "../icons";
import { openSession, useSessionTime } from "../timer";
import { statusDetail } from "../status";
import { cardText } from "./trackingText";

export function TrackingCard(props: {
  status: Status;
  overview: Overview | undefined;
  /** The page already has the control that pauses or activates. */
  pausedElsewhere: boolean;
  onDetails: () => void;
}) {
  const [failure, setFailure] = useState("");
  const { status, overview } = props;
  const text = cardText(status);
  const counted = useSessionTime(overview);
  const time = text.state === "playing" ? counted : undefined;

  const toggle = (paused: boolean) => {
    setFailure("");
    setPaused(!paused).catch((reason: unknown) => setFailure(String(reason)));
  };

  return (
    <section
      className="tracking"
      data-state={text.state}
      aria-label="Suivi"
      title={statusDetail(status)}
    >
      {text.state === "playing" && (
        <Cover game={openSession(overview)?.gameId} title={text.title} wide />
      )}
      {/* The time is left out: it would be read out every second. */}
      <div role="status">
        <p className="badge">
          <Icon name={text.icon} size={18} />
          {text.badge}
        </p>
        <div className="tracking-text">
          <p className="tracking-title" title={text.title}>
            {text.title}
          </p>
          {text.detail && (text.state !== "inactive" || props.pausedElsewhere) && (
            <p>{text.detail}</p>
          )}
          {text.link && (
            <button type="button" className="link" onClick={props.onDetails}>
              {text.link}
            </button>
          )}
          {time !== undefined && (
            <p className="tracking-time" aria-live="off">
              {clock(time)}
            </p>
          )}
        </div>
      </div>
      {status.kind === "inactive" && !props.pausedElsewhere && (
        <ActivateButton className="button primary" onError={setFailure} />
      )}
      {overview?.active && !props.pausedElsewhere && (
        <button
          type="button"
          id="pause"
          className="round"
          aria-label={overview.paused ? "Reprendre le suivi" : "Mettre le suivi en pause"}
          title={overview.paused ? "Reprendre" : "Mettre en pause"}
          onClick={() => toggle(overview.paused)}
        >
          <Icon name={overview.paused ? "playFilled" : "pauseFilled"} size={18} />
        </button>
      )}
      {failure && (
        <p className="failure" role="alert">
          {failure}
        </p>
      )}
    </section>
  );
}
