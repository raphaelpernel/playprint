import { downloadUpdate, installUpdate, type Update } from "../api";

/** "Mettre à jour", then "Installer". It comes where "Annuler" was: `held` is that
 *  moment, see `useHeldAfter`. */
export function UpdateNow(props: {
  phase: Update["phase"];
  held: boolean;
  act: (action: () => Promise<unknown>) => void;
}) {
  const ready = props.phase.kind === "ready";
  return (
    <button
      type="button"
      id="update-now"
      className="button primary"
      inert={props.held}
      onClick={() => {
        if (!props.held) props.act(ready ? installUpdate : downloadUpdate);
      }}
    >
      {ready ? "Installer" : "Mettre à jour"}
    </button>
  );
}
