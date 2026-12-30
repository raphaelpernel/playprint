import { expect, test } from "vitest";
import type { Session } from "../api";
import { endText, explain, partsOf, rangeText, sessionName } from "./sessionText";

const at = (day: number, hour: number, minute: number) =>
  new Date(2026, 11, day, hour, minute).getTime();
const MINUTE = 60_000;
const segment = (startUtcMs: number, minutes: number) => ({
  startUtcMs,
  endUtcMs: startUtcMs + minutes * MINUTE,
  durationMs: minutes * MINUTE,
});
const session: Session = {
  id: 1,
  startUtcMs: at(12, 23, 0),
  endUtcMs: at(13, 0, 10),
  durationMs: 60 * MINUTE,
  counted: true,
  segments: [segment(at(12, 23, 0), 20), segment(at(12, 23, 22), 18), segment(at(12, 23, 48), 22)],
};
const spaces = (text: string) => text.replace(/\u00a0/g, " ");

test("a session is named by its day and its hours", () => {
  expect(spaces(sessionName(session))).toBe("Samedi 12 décembre 2026, de 23 h 00 à 00 h 10");
  expect(endText(session).daysLater).toBe(1);
  expect(endText({ ...session, endUtcMs: at(12, 23, 59) }).daysLater).toBe(0);
  expect(endText({ ...session, endUtcMs: at(14, 0, 0) }).daysLater).toBe(2);
});

test("what was not counted stands between the segments", () => {
  expect(partsOf(session).map(({ counted, durationMs }) => [counted, durationMs / MINUTE])).toEqual([
    [true, 20],
    [false, 2],
    [true, 18],
    [false, 8],
    [true, 22],
  ]);
  expect(spaces(explain(session))).toMatch(/^1 h de jeu\. 2 interruptions, 10 min en tout, ne sont pas comptées/);
});

test("the foot of the list says where it stands", () => {
  const said = (total: number, uncounted: number, offset: number, rows: number) =>
    spaces(rangeText({ total, uncounted, offset, rows: Array(rows).fill(0) }));
  expect(said(86, 0, 0, 4)).toBe("1 à 4 sur 86 sessions terminées");
  expect(said(86, 3, 84, 2)).toBe("85 à 86 sur 86 sessions terminées, dont 3 non comptées");
  expect(said(1, 1, 0, 1)).toBe("1 session terminée, dont 1 non comptée");
});
