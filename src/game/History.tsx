import { Fragment, useEffect, useRef, useState } from "react";
import {
  deleteSession,
  readHistory,
  type History as Data,
  type Overview,
  type Session,
  type Span,
} from "../api";
import { exactDuration, fullDay, hourText, shortDuration } from "../format";
import { Icon } from "../icons";
import { Dialog } from "../ui/Dialog";
import { Select } from "../ui/Select";
import { useTask } from "../ui/useTask";
import { endText, explain, partsOf, rangeText, sessionName } from "./sessionText";
import { usePageSize } from "./usePageSize";

const spanKey = (span: Span) => (span.kind === "year" ? String(span.year) : span.kind);
const spanOf = (key: string): Span =>
  key === "all" || key === "week" || key === "month"
    ? { kind: key }
    : { kind: "year", year: Number(key) };

export function History(props: {
  game: number;
  name: string;
  overview: Overview;
  /** Where the list starts in the window, without scrolling. */
  top: number;
  onDone: (message: string) => void;
}) {
  const { game, overview, onDone } = props;
  const limit = usePageSize(props.top);
  const [span, setSpan] = useState<Span>({ kind: "all" });
  const [start, setStart] = useState(0);
  const [data, setData] = useState<Data>();
  const [failure, setFailure] = useState("");
  const [open, setOpen] = useState<number>();
  const [removing, setRemoving] = useState<{ session: Session; index: number }>();
  const heading = useRef<HTMLHeadingElement>(null);
  /** The session just deleted: the one that takes its place takes the focus. */
  const removed = useRef<{ id: number; index: number }>(undefined);

  // Another window size keeps the page that shows the same sessions.
  const offset = Math.floor(start / limit) * limit;

  // Rust says when something changed, through a new `overview`.
  useEffect(() => {
    let expected = true;
    readHistory(game, span, offset, limit).then(
      (next) => {
        if (!expected) return;
        setData(next);
        setFailure("");
        if (next.offset !== offset) setStart(next.offset);
      },
      (reason: unknown) => {
        if (expected) setFailure(String(reason));
      },
    );
    return () => {
      expected = false;
    };
  }, [overview, game, span, offset, limit]);

  useEffect(() => {
    const gone = removed.current;
    if (!gone || !data || data.rows.some(({ id }) => id === gone.id)) return;
    removed.current = undefined;
    const rows = document.querySelectorAll<HTMLElement>(".delete-session");
    const next = rows[Math.min(gone.index, rows.length - 1)];
    (next ?? heading.current)?.focus({ preventScroll: true });
  }, [data]);

  const years = data?.years ?? [];
  const longest = Math.max(1, ...(data?.rows ?? []).map(({ durationMs }) => durationMs));
  const page = (to: number) => {
    setOpen(undefined);
    setStart(to);
  };

  return (
    <section className="history" aria-labelledby="history">
      <div className="history-top">
        <h2 id="history" ref={heading} tabIndex={-1}>
          Historique des sessions
        </h2>
        {data && (data.total > 0 || span.kind !== "all") && (
          <Select
            id="span"
            label="Période de l’historique"
            icon="calendar"
            value={spanKey(span)}
            options={[
              ["all", "Toutes les dates"],
              ["week", "7 derniers jours"],
              ["month", "Ce mois-ci"],
              ...years.map((year): [string, string] => [String(year), String(year)]),
            ]}
            onChange={(key) => {
              setSpan(spanOf(key));
              page(0);
            }}
          />
        )}
      </div>
      {failure ? (
        <p className="failure-text" role="alert">
          L’historique ne peut pas être lu. {failure}
        </p>
      ) : (
        data &&
        (data.total === 0 ? (
          <p className="quiet-text">
            {span.kind === "all"
              ? "Aucune session terminée pour l’instant. La première apparaîtra ici dès que tu auras joué."
              : "Aucune session sur cette période."}
          </p>
        ) : (
          <>
            <table>
              <thead>
                <tr>
                  <th scope="col">Date</th>
                  <th scope="col">Début</th>
                  <th scope="col">Fin</th>
                  <th scope="col">Durée</th>
                  <th scope="col">
                    <span className="sr-only">Proportion et remarque</span>
                  </th>
                  <th scope="col">
                    <span className="sr-only">Actions</span>
                  </th>
                </tr>
              </thead>
              <tbody>
                {data.rows.map((session, index) => (
                  <Row
                    key={session.id}
                    session={session}
                    ratio={session.durationMs / longest}
                    open={open === session.id}
                    onOpen={() => setOpen(open === session.id ? undefined : session.id)}
                    onRemove={() => setRemoving({ session, index })}
                  />
                ))}
              </tbody>
            </table>
            <div className="history-foot">
              <p role="status">{rangeText(data)}</p>
              {data.total > data.rows.length && (
                <div className="pages">
                  <button
                    type="button"
                    aria-label="Sessions plus récentes"
                    title="Plus récentes"
                    aria-disabled={data.offset === 0}
                    onClick={() => data.offset > 0 && page(Math.max(0, offset - limit))}
                  >
                    <Icon name="left" />
                  </button>
                  <button
                    type="button"
                    aria-label="Sessions plus anciennes"
                    title="Plus anciennes"
                    aria-disabled={data.offset + data.rows.length >= data.total}
                    onClick={() =>
                      data.offset + data.rows.length < data.total && page(offset + limit)
                    }
                  >
                    <Icon name="right" />
                  </button>
                </div>
              )}
            </div>
          </>
        ))
      )}
      {removing && (
        <DeleteSession
          name={props.name}
          session={removing.session}
          onClose={() => setRemoving(undefined)}
          onDone={() => {
            const { session, index } = removing;
            removed.current = { id: session.id, index };
            setRemoving(undefined);
            onDone(`Session supprimée : ${sessionName(session)}. Tes totaux sont à jour.`);
          }}
        />
      )}
    </section>
  );
}

function Row(props: {
  session: Session;
  /** Of the longest session in sight. */
  ratio: number;
  open: boolean;
  onOpen: () => void;
  onRemove: () => void;
}) {
  const { session, open } = props;
  const end = endText(session);
  const parted = session.segments.length > 1;
  const name = sessionName(session);
  return (
    <Fragment>
      <tr data-open={open || undefined}>
        <td>{fullDay(session.startUtcMs)}</td>
        <td>{hourText(session.startUtcMs)}</td>
        <td>
          {end.hour}
          {end.daysLater > 0 && (
            <small title={fullDay(session.endUtcMs)}> (+{end.daysLater} j)</small>
          )}
        </td>
        <td>
          <strong title={exactDuration(session.durationMs)}>
            {shortDuration(session.durationMs)}
          </strong>
        </td>
        <td>
          {session.counted ? (
            <div className="ratio" aria-hidden="true">
              <span style={{ width: `${props.ratio * 100}%` }} />
            </div>
          ) : (
            <span className="uncounted" title="Une session de moins de 30 secondes n’entre dans aucun total.">
              Non comptée, moins de 30 s
            </span>
          )}
        </td>
        <td>
          <div className="row-actions">
            {parted && (
              <button
                type="button"
                className="row-button why"
                aria-expanded={open}
                aria-label={`Pourquoi cette durée ? ${name}`}
                title="Pourquoi cette durée ?"
                onClick={props.onOpen}
              >
                <Icon name="down" size={18} />
              </button>
            )}
            <button
              type="button"
              className="row-button delete-session"
              aria-label={`Supprimer la session : ${name}`}
              title="Supprimer la session"
              onClick={props.onRemove}
            >
              <Icon name="trash" size={18} />
            </button>
          </div>
        </td>
      </tr>
      {parted && open && (
        <tr className="parts">
          <td colSpan={6}>
            <Parts session={session} />
          </td>
        </tr>
      )}
    </Fragment>
  );
}

function Parts({ session }: { session: Session }) {
  const parts = partsOf(session);
  return (
    <>
      <p>{explain(session)}</p>
      <div className="timeline" aria-hidden="true">
        {parts.map((part) => (
          <span
            key={part.startUtcMs}
            data-counted={part.counted}
            style={{ flexGrow: part.durationMs }}
          />
        ))}
      </div>
      <ul>
        {parts.map((part) => (
          <li key={part.startUtcMs} data-counted={part.counted}>
            <span>
              {hourText(part.startUtcMs)} à {hourText(part.endUtcMs)}
            </span>
            <span>
              {part.counted ? "Compté" : "Interruption"} : {exactDuration(part.durationMs)}
            </span>
          </li>
        ))}
      </ul>
    </>
  );
}

function DeleteSession(props: {
  name: string;
  session: Session;
  onClose: () => void;
  onDone: () => void;
}) {
  const { session } = props;
  const task = useTask();
  return (
    <Dialog title="Supprimer cette session ?" onClose={props.onClose}>
      <p>
        <strong>{props.name}</strong>
        <br />
        {sessionName(session)}
        <br />
        Durée{session.counted ? " comptée" : ""} : {exactDuration(session.durationMs)}
      </p>
      <p>
        Elle disparaîtra de l’historique et de tous tes totaux. C’est définitif : tu ne
        pourras pas la récupérer.
      </p>
      <p className="failure-text" role="alert">
        {task.error}
      </p>
      <div className="dialog-end">
        <button type="button" data-first className="button" onClick={props.onClose}>
          Garder la session
        </button>
        <button
          type="button"
          id="delete"
          className="button danger"
          aria-disabled={task.busy}
          onClick={() => void task.run(() => deleteSession(session.id), props.onDone)}
        >
          Supprimer la session
        </button>
      </div>
    </Dialog>
  );
}
