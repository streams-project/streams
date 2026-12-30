import { comingDayWords, dayWords, momentWords } from "../words";

describe("calendar days in viewer words", () => {
  it("writes English days day before month with full month and year", () => {
    expect(dayWords("2026-12-29", "en", "latn")).toBe("29 December 2026");
    expect(dayWords("2026-12-29", "", "latn")).toBe("29 December 2026");
  });

  it("writes days in other languages with their own order and digits", () => {
    const ar = dayWords("2026-12-29", "ar", "arab");
    expect(ar).toContain("ديسمبر");
    expect(ar).toContain("٢٩");
    expect(ar).not.toMatch(/[0-9]/);

    expect(dayWords("2026-12-29", "ja", "latn")).toBe("2026年12月29日");
    expect(dayWords("2026-12-29", "fa", "arabext")).toContain("۲۰۲۶");
  });

  it("omits the year for coming-soon dates unless strictly more than 11 months away", () => {
    const today = { year: 2026, month: 12, day: 29 };
    expect(comingDayWords("2027-01-14", "en", "latn", today)).toBe("14 January");
    expect(comingDayWords("2027-11-29", "en", "latn", today)).toBe("29 November");
    expect(comingDayWords("2027-11-30", "en", "latn", today)).toBe("30 November 2027");
    expect(comingDayWords("2028-01-14", "en", "latn", today)).toBe("14 January 2028");
  });

  it("keeps each language's order and digits for coming-soon dates", () => {
    const today = { year: 2026, month: 12, day: 29 };
    const ar = comingDayWords("2027-01-14", "ar", "arab", today);
    expect(ar).toContain("يناير");
    expect(ar).toContain("١٤");
    expect(ar).not.toMatch(/[0-9]/);
    expect(comingDayWords("2027-01-14", "ja", "latn", today)).toBe("1月14日");
    expect(comingDayWords("2027-01-14", "es", "latn", today)).toBe("14 de enero");
  });

  it("draws unreadable days as nothing, never as raw YYYY-MM-DD", () => {
    expect(dayWords("2026-13-45", "en", "latn")).toBe("");
    expect(dayWords("2026-02-29", "en", "latn")).toBe("");
    expect(dayWords("", "en", "latn")).toBe("");
    expect(dayWords(undefined, "en", "latn")).toBe("");
    expect(comingDayWords("2026-13-45", "en", "latn")).toBe("");
    expect(comingDayWords("not-a-date", "en", "latn")).toBe("");
  });

  it("formats epoch ms moments as day, full month, and year", () => {
    expect(momentWords(0, "en", "latn", true)).toBe("");
    expect(momentWords(-5, "en", "latn", true)).toBe("");
    expect(momentWords(1798000000000, "en", "latn", true)).toBe("23 December 2026");
  });
});
