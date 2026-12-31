import { eraseData } from "../api";
import { WindowBar } from "../shell/WindowBar";
import { Notice } from "../ui/Notice";
import { useTask } from "../ui/useTask";

/** The erasure started and a file resists. Nothing of the data is shown. */
export function Unfinished({ message, onErased }: { message: string; onErased: () => void }) {
  const task = useTask();
  return (
    <div className="first">
      <main className="content">
        <div className="first-page unfinished">
          <h1 id="title" tabIndex={-1}>
            Effacement à finir
          </h1>
          <Notice
            tone="error"
            action={
              <button
                type="button"
                className="button"
                aria-disabled={task.busy}
                onClick={() => void task.run(() => eraseData().then(onErased))}
              >
                Réessayer
              </button>
            }
          >
            {message}
          </Notice>
        </div>
      </main>
      <WindowBar />
    </div>
  );
}
