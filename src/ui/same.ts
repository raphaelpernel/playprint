/** `next` when it says something else than `before`, else `before` itself: what
 *  React compares stays equal, and is not drawn again. */
export const same = <T>(before: T | undefined, next: T): T =>
  before !== undefined && JSON.stringify(before) === JSON.stringify(next) ? before : next;
