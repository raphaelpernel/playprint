import { lengthOf, LONGEST } from "../nickname";

/** Long enough to finish a word, short enough to be "at once". */
export const PAUSE_MS = 400;

export interface Written {
  /** What the field shows instead of the saved nickname. */
  draft: string | undefined;
  /** Why `draft` is not the nickname. Both stay until the player acts. */
  error: string;
  saved: boolean;
}

const NOTHING: Written = { draft: undefined, error: "", saved: false };

/** The nickname while it is written: saved after a pause, or refused with its
 *  text and its reason kept, wherever the focus is. */
export class Writing {
  private state = NOTHING;
  private readonly listeners = new Set<() => void>();
  private timer: ReturnType<typeof setTimeout> | undefined;
  private waiting: string | undefined;
  /** Could not be saved: Enter tries it again. */
  private failed: string | undefined;
  /** Changes with each act of the player: older answers no longer matter. */
  private turn = 0;
  private queue = Promise.resolve();

  constructor(private readonly keep: (name: string) => Promise<unknown>) {}

  subscribe = (listener: () => void) => {
    this.listeners.add(listener);
    return () => void this.listeners.delete(listener);
  };

  read = () => this.state;

  write(draft: string, composing = false) {
    this.forget();
    const long = lengthOf(draft) > LONGEST;
    this.show({
      draft,
      error: long ? `${LONGEST} caractères au maximum. Rien n’est changé pour l’instant.` : "",
      saved: false,
    });
    if (long || composing) return;
    this.waiting = draft;
    this.timer = setTimeout(() => this.flush(), PAUSE_MS);
  }

  /** Saves now what was waiting for the pause. */
  flush() {
    clearTimeout(this.timer);
    const name = this.waiting;
    if (name === undefined) return;
    this.waiting = undefined;
    const mine = this.turn;
    this.queue = this.queue.then(() =>
      this.keep(name).then(
        () => {
          if (mine === this.turn) this.show({ ...this.state, error: "", saved: true });
        },
        (reason: unknown) => {
          if (mine !== this.turn) return;
          this.failed = name;
          this.show({ ...this.state, error: String(reason), saved: false });
        },
      ),
    );
  }

  enter() {
    this.waiting ??= this.failed;
    this.failed = undefined;
    this.flush();
  }

  /** The field lost the focus. A refused text stays, with its reason. */
  async leave() {
    this.flush();
    const mine = this.turn;
    await this.queue;
    if (mine === this.turn && !this.state.error) this.show({ ...this.state, draft: undefined });
  }

  /** Back to the saved nickname. */
  cancel() {
    this.forget();
    this.show(NOTHING);
  }

  private forget() {
    clearTimeout(this.timer);
    this.waiting = undefined;
    this.failed = undefined;
    this.turn++;
  }

  private show(state: Written) {
    this.state = state;
    for (const listener of this.listeners) listener();
  }
}
