import type { CardRequest } from "./file";

export type What = "copy" | "save";

/** What the clipboard holds: all of it, one format of two, or nothing of it. */
export type Copied = "whole" | "partly" | "dropped";

/** What became of the last copy or save. */
export type Making =
  | { kind: "idle" }
  | { kind: "making"; what: What }
  /** The card changed. Whether the image left first is not known yet; without
   *  `asked`, Rust may not even know that it must stop. */
  | { kind: "stopping"; what: What; asked: boolean }
  /** The card changed, and nothing was copied or saved: Rust confirmed it. */
  | { kind: "changed"; what: What }
  | { kind: "copied"; partly: boolean }
  | { kind: "saved"; path: string }
  | { kind: "failed"; reason: string };

/** Something about an image from before a change, which stays true whatever changes
 *  next: it left all the same, or could not be cleaned up. */
export type Left = { kind: "late"; what: What } | { kind: "failed"; reason: string };

export interface State {
  now: Making;
  left: readonly Left[];
}

/** What the maker needs from outside. A test gives a false one. */
export interface Tools {
  file: (request: CardRequest) => Promise<Uint8Array>;
  copy: (image: number, png: Uint8Array) => Promise<Copied>;
  /** Null when the player closes the window without choosing. */
  place: (name: string) => Promise<string | null>;
  /** Null when it was dropped and nothing is left of it. */
  save: (image: number, path: string, png: Uint8Array) => Promise<string | null>;
  cancel: (image: number) => Promise<unknown>;
}

interface Job {
  what: What;
  /** `asking` where to save, `waiting` for the figures, `drawing` in the page, then
   *  `sent` to Rust: only from there can it leave. */
  stage: "asking" | "waiting" | "drawing" | "sent";
  image: number;
  path: string;
}

const IDLE: Making = { kind: "idle" };

let last = 0;
/** Above the ones before, those of an earlier page included: Rust remembers. */
export const nextNumber = () => (last = Math.max(last + 1, Date.now()));

/** Makes the image of the card on the screen, one at a time. An image that is being
 *  made when the card changes is dropped: what was just hidden must not leave. Each
 *  one is followed until its real end is known, even when it was dropped. */
export class Maker {
  private state: State = { now: IDLE, left: [] };
  private readonly listeners = new Set<() => void>();
  private request: CardRequest | undefined;
  /** The one that is wanted. */
  private job: Job | undefined;
  /** The one that `stopping` is about. */
  private stopping: Job | undefined;
  /** The last image that the clipboard took. */
  private copied = 0;
  /** Changes when the screen is left: what comes after has nobody to tell. */
  private visit = 0;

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
    if (job?.stage === "waiting") {
      if (request) void this.work(job, request);
    } else if (job && job.stage !== "asking") this.drop(job);
    // What was said was about the card before.
    else if (!job && before && !this.stopping) this.show(IDLE);
  }

  copy() {
    this.go(this.start("copy"));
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

  /** There will be no card: what waits for it does not start. */
  stop() {
    if (this.job) this.end(IDLE);
  }

  /** The screen is left. */
  leave() {
    this.visit++;
    if (this.job?.stage === "sent") {
      // Its end has nobody to tell any more.
      this.cancel(this.job).catch(() => undefined);
    }
    this.job = undefined;
    this.stopping = undefined;
    this.show(IDLE, []);
  }

  private start(what: What): Job | undefined {
    if (this.job) return undefined;
    this.job = {
      what,
      stage: what === "save" ? "asking" : "waiting",
      image: nextNumber(),
      path: "",
    };
    this.stopping = undefined;
    this.show({ kind: "making", what }, []);
    return this.job;
  }

  private go(job: Job | undefined) {
    if (!job) return;
    if (this.request) void this.work(job, this.request);
    else job.stage = "waiting";
  }

  private drop(job: Job) {
    const { what } = job;
    this.job = undefined;
    // Rust never heard of it.
    if (job.stage === "drawing") return this.show({ kind: "changed", what });
    this.stopping = job;
    this.show({ kind: "stopping", what, asked: true });
    this.cancel(job).catch(() => {
      if (this.stopping === job) this.show({ kind: "stopping", what, asked: false });
    });
  }

  /** Twice, then the real end of the image says what happened. */
  private cancel({ image }: Job) {
    return this.tools.cancel(image).catch(() => this.tools.cancel(image));
  }

  private async work(job: Job, request: CardRequest) {
    const { visit } = this;
    job.stage = "drawing";
    let end: Making;
    try {
      const png = await this.tools.file(request);
      if (job !== this.job) return;
      job.stage = "sent";
      end = await this.send(job, png);
    } catch (error) {
      end = { kind: "failed", reason: words(error) };
    }
    if (visit !== this.visit) return;
    if (end.kind === "copied" && job.image > this.copied) {
      this.copied = job.image;
      // The clipboard only has the newest: a late one from before is gone.
      const left = this.state.left.filter((one) => one.kind !== "late" || one.what !== "copy");
      this.show(this.state.now, left);
    }
    if (job === this.job) this.end(end);
    else if (job.stage === "sent") this.endDropped(job, end);
  }

  private async send(job: Job, png: Uint8Array): Promise<Making> {
    const { what } = job;
    if (what === "copy") {
      const copied = await this.tools.copy(job.image, png);
      if (copied !== "dropped") return { kind: "copied", partly: copied === "partly" };
    } else {
      const path = await this.tools.save(job.image, job.path, png);
      if (path !== null) return { kind: "saved", path };
    }
    return { kind: "changed", what };
  }

  /** The real end of an image that was no longer wanted. */
  private endDropped(job: Job, end: Making) {
    const isShown = this.stopping === job;
    if (isShown) this.stopping = undefined;
    let { left } = this.state;
    if (end.kind === "copied" || end.kind === "saved") {
      if (end.kind === "saved" || job.image === this.copied) {
        left = [...left, { kind: "late", what: job.what }];
      }
      end = IDLE;
    } else if (end.kind === "failed" && job.what === "save") {
      // Something of it may still be in the folder.
      left = [...left, end];
      end = IDLE;
    }
    this.show(isShown ? end : this.state.now, left);
  }

  private end(now: Making) {
    this.job = undefined;
    this.show(now);
  }

  private show(now: Making, left: readonly Left[] = this.state.left) {
    if (now === this.state.now && left === this.state.left) return;
    this.state = { now, left };
    for (const listener of this.listeners) listener();
  }
}

export const words = (error: unknown) =>
  error instanceof Error ? error.message : String(error);
