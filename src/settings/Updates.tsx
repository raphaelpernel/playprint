import {
  cancelUpdate,
  checkUpdate,
  downloadUpdate,
  installUpdate,
  setUpdateCheck,
} from "../api";
import { Setting, SwitchSetting } from "../ui/Setting";
import { useChoice } from "../ui/useChoice";
import { useKeptFocus } from "../ui/useKeptFocus";
import { Notes, Progress } from "../update/Progress";
import { rereadUpdate, useUpdate } from "../update/updates";
import { checkedText, phaseText } from "../update/updateText";
import { Part } from "./Part";

/** Everything about new versions, whenever the player wants it. */
export function Updates({ version }: { version: string }) {
  const update = useUpdate();
  const automatic = useChoice(update?.automatic ?? false, setUpdateCheck, rereadUpdate);
  // "Mettre à jour" becomes "Annuler", which goes in its turn.
  useKeptFocus("[aria-labelledby=part-updates]", "#part-updates");

  if (!update) return null;
  const { phase, offer, checking } = update;
  const working = phase.kind === "downloading" || phase.kind === "installing";
  const failure = update.failure
    ? `${update.failure} Playprint ${version} continue de fonctionner.`
    : "";
  return (
    <Part id="part-updates" title="Mises à jour">
      <SwitchSetting
        id="update-check"
        title="Vérifier les mises à jour"
        on={automatic.value ?? false}
        error={automatic.error}
        onChange={automatic.choose}
      >
        Au démarrage, puis une fois par jour, Playprint demande à GitHub si une nouvelle
        version existe. Rien ne se télécharge ni ne s’installe sans ton clic. Désactivé, il
        ne demande plus rien de lui-même.
        {update.waiting &&
          " Il commencera quand tu activeras le suivi, ou après ta première vérification."}
      </SwitchSetting>
      <Setting
        title={`Tu utilises Playprint ${version}`}
        error={offer ? "" : failure}
        control={
          <button
            type="button"
            id="check-update"
            className="button"
            aria-disabled={checking || working}
            onClick={() => {
              if (!checking && !working) void checkUpdate();
            }}
          >
            Vérifier maintenant
          </button>
        }
      >
        <p className="setting-about">{checkedText(update.lastCheckUtcMs)}</p>
        <p className="saved" role="status">
          {(checking || phase.kind === "upToDate") && (
            <span className={checking ? "going" : undefined}>{phaseText(update)}</span>
          )}
        </p>
      </Setting>
      <p className="sr-only" role="status">
        {offer && !checking && phaseText(update)}
      </p>
      {offer && (
        <Setting
          title={<span id="update-title">{phaseText({ ...update, checking: false })}</span>}
          error={failure}
          control={
            phase.kind === "downloading" ? (
              <button type="button" id="update-cancel" className="button" onClick={() => void cancelUpdate()}>
                Annuler
              </button>
            ) : (
              phase.kind !== "installing" && (
                <button
                  type="button"
                  id="update-now"
                  className="button primary"
                  onClick={() =>
                    void (phase.kind === "ready" ? installUpdate() : downloadUpdate())
                  }
                >
                  {phase.kind === "ready" ? "Installer" : "Mettre à jour"}
                </button>
              )
            )
          }
        >
          {phase.kind === "downloading" && <Progress phase={phase} />}
          <div className="setting-about">
            <Notes notes={offer.notes} />
            <p>
              Playprint regarde si un de tes jeux est ouvert. Sinon, il se ferme un instant,
              puis se rouvre. Tes heures ne bougent pas.
            </p>
          </div>
          <p className="saved" role="status">
            {update.cancelled && (
              <span className="going">Téléchargement annulé. Rien n’a changé.</span>
            )}
          </p>
        </Setting>
      )}
    </Part>
  );
}
