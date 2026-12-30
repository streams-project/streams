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

  it("needs nothing from the device: a Roku may have no Intl, and every date was then empty", () => {
    const held = globalThis as { Intl?: unknown };
    const intl = held.Intl;
    delete held.Intl;
    try {
      const wanted: Record<string, [string, string]> = {
        ar: ["٢٩ ديسمبر ٢٠٢٦", "١٤ يناير"],
        de: ["29. Dezember 2026", "14. Januar"],
        en: ["29 December 2026", "14 January"],
        es: ["29 de diciembre de 2026", "14 de enero"],
        fa: ["۲۹ دسامبر ۲۰۲۶", "۱۴ ژانویه"],
        fr: ["29 décembre 2026", "14 janvier"],
        he: ["29 בדצמבר 2026", "14 בינואר"],
        hi: ["29 दिसंबर 2026", "14 जनवरी"],
        it: ["29 dicembre 2026", "14 gennaio"],
        ja: ["2026年12月29日", "1月14日"],
        ko: ["2026년 12월 29일", "1월 14일"],
        nl: ["29 december 2026", "14 januari"],
        pl: ["29 grudnia 2026", "14 stycznia"],
        pt: ["29 de dezembro de 2026", "14 de janeiro"],
        ru: ["29 декабря 2026 г.", "14 января"],
        sv: ["29 december 2026", "14 januari"],
        tr: ["29 Aralık 2026", "14 Ocak"],
        zh: ["2026年12月29日", "1月14日"],
      };
      const today = { year: 2026, month: 12, day: 29 };
      for (const [lang, [full, coming]] of Object.entries(wanted)) {
        expect(dayWords("2026-12-29", lang)).toBe(full);
        expect(comingDayWords("2027-01-14", lang, undefined, today)).toBe(coming);
      }
      expect(momentWords(1798000000000, "en", "latn", true)).toBe("23 December 2026");
    } finally {
      held.Intl = intl;
    }
  });
});
