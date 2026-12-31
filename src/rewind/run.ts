/** The only animation of the Rewind: from 0 to 1, once. No image of the screen is asked
 *  for before it starts, once it is over, nor in a window that nobody sees. */
export class Run {
  private step: ((part: number) => void) | undefined;
  private frame = 0;

  get running() {
    return this.step !== undefined;
  }

  /** Takes the place of the one before, which stays where it was. */
  start(duration: number, step: (part: number) => void) {
    this.stop();
    if (duration <= 0 || document.hidden) {
      step(1);
      return;
    }
    this.step = step;
    document.addEventListener("visibilitychange", this.leave);
    let begun: number | undefined;
    const next = (now: number) => {
      begun ??= now;
      const part = Math.min(1, (now - begun) / duration);
      if (part === 1) {
        this.finish();
        return;
      }
      step(part);
      this.frame = requestAnimationFrame(next);
    };
    step(0);
    this.frame = requestAnimationFrame(next);
  }

  /** Goes to the end at once. False when there was nothing to finish. */
  finish(): boolean {
    const { step } = this;
    this.stop();
    step?.(1);
    return step !== undefined;
  }

  stop() {
    cancelAnimationFrame(this.frame);
    document.removeEventListener("visibilitychange", this.leave);
    this.step = undefined;
  }

  private readonly leave = () => {
    if (document.hidden) this.finish();
  };
}
