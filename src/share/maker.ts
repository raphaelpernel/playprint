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
  /** Rust takes too long: it may have left or not. `changed`: it is no longer the
   *  one of the card. */
  | { kind: "unanswered"; what: What; changed: boolean }
  /** The card changed, and nothing was copied or saved: Rust confirmed it. */
  | { kind: "changed"; what: What }
  | { kind: "copied"; partly: boolean }
  | { kind: "saved"; path: string }
  | { kind: "failed"; reason: string };

/** Something about an image from before a change, which stays true whatever changes
 *  next: it left all the same, or could not be cleaned up. */
export type Left =
  | { kind: "late"; what: "copy"; image: number }
  | { kind: "late"; what: "save"; image: number; path: string }
  | { kind: "failed"; reason: string };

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
  /** The card is another one since: it must stop. */
  changed: boolean;
  /** Rust was told so. */
  asked: boolean;
  /** It takes too long. */
  silent: boolean;
}

/** From there on, the player can act again. */
const PATIENCE_MS = 10_000;
const NOT_DRAWN = "L’image tarde à se préparer. Réessaie dans un instant.";

const IDLE: Making = { kind: "idle" };

let last = 0;
/** Above the ones before, those of an earlier page included: Rust remembers. */
export const nextNumber = () => (last = Math.max(last + 1, Date.now()));

/** Windows does not tell capitals apart. */
const sameFile = (path: string) => path.toLowerCase();

/** Makes the image of the card on the screen, one at a time. An image that is being
 *  made when the card changes is dropped: what was just hidden must not leave. Each
 *  one is followed until its real end is known, even when it was dropped. */
export class Maker {
  private state: State = { now: IDLE, left: [] };
  private readonly listeners = new Set<() => void>();
  private request: CardRequest | undefined;
  /** The one that is wanted. */
  private job: Job | undefined;
  /** Those that Rust has and did not answer yet, wanted or not. */
  private sent: readonly Job[] = [];
  /** The one that is said, when it is no longer `job`. */
  private shown: Job | undefined;
  /** The last image that the clipboard took. */
  private copied = 0;
  /** The last image that each file took. */
  private readonly files = new Map<string, number>();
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
    const wasSaid = this.shown;
    for (const one of this.sent) if (!one.changed) this.forget(one);
    if (job?.stage === "waiting") {
      if (request) void this.work(job, request);
    } else if (job && job.stage !== "asking") {
      this.job = undefined;
      this.sayChanged(job.what);
    } else if (!job) {
      if (wasSaid) this.sayChanged(wasSaid.what);
      // What was said was about the card before.
      else if (before) this.show(IDLE);
    }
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
      if (path === null) this.giveUp();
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
    if (this.job) this.giveUp();
  }

  /** The screen is left. */
  leave() {
    this.visit++;
    // Their end has nobody to tell any more.
    for (const one of this.sent) if (!one.changed) this.forget(one);
    this.sent = [];
    this.job = undefined;
    this.shown = undefined;
    this.show(IDLE, []);
  }

  private start(what: What): Job | undefined {
    if (this.job) return undefined;
    this.job = {
      what,
      stage: what === "save" ? "asking" : "waiting",
      image: nextNumber(),
      path: "",
      changed: false,
      asked: true,
      silent: false,
    };
    this.shown = undefined;
    // An old file stays one until another image takes its place.
    const isFile = (one: Left) => one.kind === "late" && one.what === "save";
    this.show({ kind: "making", what }, what === "save" ? this.state.left.filter(isFile) : []);
    return this.job;
  }

  private go(job: Job | undefined) {
    if (!job) return;
    if (this.request) void this.work(job, this.request);
    else job.stage = "waiting";
  }

  /** Rust must not let it out any more. */
  private forget(job: Job) {
    job.changed = true;
    this.cancel(job).catch(() => {
      job.asked = false;
      if (this.shown === job) this.say(job);
    });
  }

  /** One was dropped. Nothing left, unless Rust still has one like it. */
  private sayChanged(what: What) {
    const pending = this.sent.filter((one) => one.what === what).at(-1);
    if (pending) this.say(pending);
    else {
      this.shown = undefined;
      this.show({ kind: "changed", what });
    }
  }

  /** Where the one that Rust still has stands. */
  private say(job: Job, left = this.state.left) {
    const { what, changed, asked } = job;
    this.shown = job;
    this.show(
      job.silent ? { kind: "unanswered", what, changed } : { kind: "stopping", what, asked },
      left,
    );
  }

  /** The wanted one ends before it starts: what was said before it still holds. */
  private giveUp() {
    this.job = undefined;
    this.rest();
  }

  private rest(left = this.state.left) {
    const pending = this.sent.at(-1);
    if (pending) this.say(pending, left);
    else {
      this.shown = undefined;
      this.show(IDLE, left);
    }
  }

  private tooLong(job: Job) {
    job.silent = true;
    if (job === this.job) {
      this.job = undefined;
      if (job.stage === "sent") this.say(job);
      // Rust never heard of it, nor will.
      else this.show({ kind: "failed", reason: NOT_DRAWN });
    } else if (this.shown === job) this.say(job);
  }

  /** Twice, then the real end of the image says what happened. */
  private cancel({ image }: Job) {
    return this.tools.cancel(image).catch(() => this.tools.cancel(image));
  }

  private async work(job: Job, request: CardRequest) {
    const { visit } = this;
    job.stage = "drawing";
    const patience = setTimeout(() => visit === this.visit && this.tooLong(job), PATIENCE_MS);
    let end: Making;
    try {
      const png = await this.tools.file(request);
      if (job !== this.job) return;
      job.stage = "sent";
      this.sent = [...this.sent, job];
      end = await this.send(job, png);
    } catch (error) {
      end = { kind: "failed", reason: words(error) };
    } finally {
      clearTimeout(patience);
    }
    if (visit !== this.visit) return;
    this.sent = this.sent.filter((one) => one !== job);
    if (end.kind === "copied") this.copied = Math.max(this.copied, job.image);
    if (end.kind === "saved") {
      const file = sameFile(end.path);
      this.files.set(file, Math.max(this.files.get(file) ?? 0, job.image));
    }
    const left = this.state.left.filter((one) => !this.isReplaced(one));
    if (job === this.job) this.end(end, left);
    else if (job.stage === "sent") this.endOther(job, end, left);
  }

  /** A newer image is where this one was. */
  private isReplaced(one: Left) {
    if (one.kind !== "late") return false;
    const newest = one.what === "copy" ? this.copied : this.files.get(sameFile(one.path));
    return newest !== undefined && newest > one.image;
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

  /** The real end of an image that the player no longer waits for. */
  private endOther(job: Job, end: Making, left: Left[]) {
    const { image, changed } = job;
    const late: Left | undefined =
      end.kind === "copied"
        ? { kind: "late", what: "copy", image }
        : end.kind === "saved"
          ? { kind: "late", what: "save", image, path: end.path }
          : undefined;
    const isLate = changed && late !== undefined && !this.isReplaced(late);
    if (isLate) left = [...left, late];
    // Something of it may still be in the folder.
    const mayStay = end.kind === "failed" && job.what === "save" && (changed || this.shown !== job);
    if (mayStay) left = [...left, end];
    if (this.shown !== job) this.show(this.state.now, left);
    else if (mayStay || (changed && late)) this.rest(left);
    else if (end.kind === "changed") {
      this.show(this.state.now, left);
      this.sayChanged(job.what);
    } else {
      this.shown = undefined;
      this.show(end, left);
    }
  }

  private end(now: Making, left = this.state.left) {
    this.job = undefined;
    this.shown = undefined;
    this.show(now, left);
  }

  private show(now: Making, left: readonly Left[] = this.state.left) {
    // Never "nothing was copied" beside "the old one was copied".
    const isDenied = (one: Left) =>
      now.kind === "changed" && one.kind === "late" && one.what === now.what;
    if (left.some(isDenied)) now = IDLE;
    if (now === this.state.now && left === this.state.left) return;
    this.state = { now, left };
    for (const listener of this.listeners) listener();
  }
}

export const words = (error: unknown) =>
  error instanceof Error ? error.message : String(error);
