import type { CardRequest } from "./file";

export type What = "copy" | "save";

export type Making =
  | { kind: "idle" }
  | { kind: "making"; what: What }
  | { kind: "copied" }
  | { kind: "saved"; path: string }
  | { kind: "failed"; reason: string }
  /** The card changed first: nothing was copied or saved. */
  | { kind: "changed"; what: What }
  /** The card changed a moment too late: the image is the one from before. */
  | { kind: "late"; what: What };

/** What the maker needs from outside. A test gives a false one. */
export interface Tools {
  file: (request: CardRequest) => Promise<Uint8Array>;
  copy: (image: number, png: Uint8Array) => Promise<unknown>;
  /** Null when the player closes the window without choosing. */
  place: (name: string) => Promise<string | null>;
  save: (image: number, path: string, png: Uint8Array) => Promise<string>;
  cancel: (image: number) => unknown;
}

interface Job {
  what: What;
  /** `waiting` for the figures, `asking` where to save. */
  stage: "asking" | "waiting" | "working";
  image: number;
  path: string;
}

const IDLE: Making = { kind: "idle" };

let last = 0;
/** Above the ones before, those of an earlier page included: Rust remembers. */
const nextImage = () => (last = Math.max(last + 1, Date.now()));

/** Makes the image of the card on the screen, one at a time. An image that is being
 *  made when the card changes is dropped: what was just hidden must not leave. */
export class Maker {
  private state = IDLE;
  private readonly listeners = new Set<() => void>();
  private request: CardRequest | undefined;
  private job: Job | undefined;

  constructor(private readonly tools: Tools) {}

  subscribe = (listener: () => void) => {
    this.listeners.add(listener);
    return () => void this.listeners.delete(listener);
  };

  read = () => this.state;

  /** The card on the screen, undefined while its figures are on their way. */
  follow(request: CardRequest | undefined) {
    if (request === this.request) return;
    const before = this.request;
    this.request = request;
    const { job } = this;
    if (!job) {
      // What was said was about the card before.
      if (before) this.show(IDLE);
    } else if (job.stage === "working") {
      this.tools.cancel(job.image);
      this.job = undefined;
      this.show({ kind: "changed", what: job.what });
    } else if (job.stage === "waiting" && request) void this.work(job, request);
  }

  copy() {
    const job = this.start("copy");
    if (job) this.go(job);
  }

  async save(name: string) {
    const job = this.start("save");
    if (!job) return;
    try {
      const path = await this.tools.place(name);
      if (job !== this.job) return;
      if (path === null) this.end(IDLE);
      else {
        job.path = path;
        this.go(job);
      }
    } catch (error) {
      if (job === this.job) this.end({ kind: "failed", reason: words(error) });
    }
  }

  /** There will be no card, or the screen is left. */
  stop() {
    if (!this.job) return;
    if (this.job.stage === "working") this.tools.cancel(this.job.image);
    this.end(IDLE);
  }

  private start(what: What): Job | undefined {
    if (this.job) return undefined;
    this.job = {
      what,
      stage: what === "save" ? "asking" : "waiting",
      image: nextImage(),
      path: "",
    };
    this.show({ kind: "making", what });
    return this.job;
  }

  private go(job: Job) {
    if (this.request) void this.work(job, this.request);
    else job.stage = "waiting";
  }

  private async work(job: Job, request: CardRequest) {
    job.stage = "working";
    try {
      const png = await this.tools.file(request);
      if (job !== this.job) return;
      let done: Making = { kind: "copied" };
      if (job.what === "copy") await this.tools.copy(job.image, png);
      else done = { kind: "saved", path: await this.tools.save(job.image, job.path, png) };
      if (job === this.job) this.end(done);
      // It was dropped, but Rust had just finished: never say that nothing left.
      else if (this.state.kind === "changed") this.show({ kind: "late", what: job.what });
    } catch (error) {
      if (job === this.job) this.end({ kind: "failed", reason: words(error) });
    }
  }

  private end(state: Making) {
    this.job = undefined;
    this.show(state);
  }

  private show(state: Making) {
    if (state === this.state) return;
    this.state = state;
    for (const listener of this.listeners) listener();
  }
}

export const words = (error: unknown) =>
  error instanceof Error ? error.message : String(error);
