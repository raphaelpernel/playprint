import { expect, test } from "vitest";
import {
  barLabel,
  barName,
  clock,
  dayRange,
  exactDuration,
  fullDay,
  hourText,
  initials,
  lastDay,
  nameFromPath,
  percentText,
  shortDuration,
} from "./format";

test("the file name is proposed as the game name", () => {
  expect(nameFromPath("C:\\Jeux\\Mon.Jeu\\Hollow Quest.EXE")).toBe(
    "Hollow Quest",
  );
});

const plain = (text: string) => text.replaceAll("\u00a0", " ");

test.each([
  [0, "0 h", "0 s"],
  [45_999, "45 s", "45 s"],
  [2_100_000, "35 min", "35 min"],
  [3_600_000, "1 h 00", "1 h"],
  [6_192_000, "1 h 43", "1 h 43 min 12 s"],
  [3_984_420_000, "1 106 h 47", "1 106 h 47 min"],
])("%i ms is %s in short and %s exactly", (ms, short, exact) => {
  expect(plain(shortDuration(ms))).toBe(short);
  expect(plain(exactDuration(ms))).toBe(exact);
});

test("the time of a session has hours, minutes and seconds", () => {
  expect(clock(4_200_000)).toBe("01:10:00");
  expect(clock(360_061_000)).toBe("100:01:01");
});

test("a share that rounds to nothing is not nothing", () => {
  expect(plain(percentText(0))).toBe("< 1 %");
  expect(plain(percentText(50))).toBe("50 %");
});

test.each([
  ["2026-12-07", "2026-12-13", "7 – 13 décembre 2026"],
  ["2026-11-28", "2026-12-04", "28 novembre – 4 décembre 2026"],
  ["2026-12-28", "2027-01-03", "28 décembre 2026 – 3 janvier 2027"],
  ["2026-12-01", "2026-12-31", "1er – 31 décembre 2026"],
])("from %s to %s is %s", (from, to, text) => {
  expect(dayRange(from, to)).toBe(text);
});

test("bars are named for the eye and in full", () => {
  expect(barLabel("2026-12-07", "day", 7)).toBe("Lun.");
  expect(barLabel("2026-12-07", "day", 31)).toBe("");
  expect(barLabel("2026-12-10", "day", 31)).toBe("10");
  expect(barLabel("2026-07-01", "month", 12)).toBe("Juil");
  expect(barName("2026-12-07", "day")).toBe("Lundi 7 décembre");
  expect(barName("2026-12-01", "month")).toBe("Décembre 2026");
});

test.each([
  ["Comète Zéro", "CZ"],
  ["écho", "ÉC"],
  ["X", "X"],
  ["7 Îles", "7Î"],
  ["…", "?"],
])("the letters of %s are %s", (title, letters) => {
  expect(initials(title)).toBe(letters);
});

const moment = (day: number, hour: number, minute: number) =>
  new Date(2026, 11, day, hour, minute).getTime();

test("a session is dated on the clock of the PC", () => {
  expect(hourText(moment(12, 21, 0))).toBe("21\u00a0h\u00a000");
  expect(hourText(moment(12, 0, 5))).toBe("00\u00a0h\u00a005");
  expect(fullDay(moment(12, 21, 0))).toBe("Samedi 12 décembre 2026");
  expect(fullDay(moment(1, 0, 0))).toBe("Mardi 1er décembre 2026");
});

test("the last game played is said from today", () => {
  const said = (day: number) => lastDay(moment(day, 23, 59), "2026-12-13");
  expect(said(13)).toBe("Aujourd’hui");
  expect(said(12)).toBe("Hier");
  expect(said(11)).toBe("11 déc. 2026");
  expect(lastDay(new Date(2026, 4, 1).getTime(), "2026-12-13")).toBe("1er mai 2026");
});
