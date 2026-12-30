import { tall, wide } from "../art";
import type { Image } from "../contract";

describe("right-sized picture selection", () => {
  const backdrops: Image[] = [
    { role: "backdrop", url: "https://img.example/w1280/a.jpg", width: 1280 },
    { role: "backdrop", url: "https://img.example/w780/a.jpg", width: 780 },
    { role: "backdrop", url: "https://img.example/w500/a.jpg", width: 500 },
  ];

  it("picks the narrowest width >= needed pixels and never upscales", () => {
    expect(wide(backdrops, 400)).toBe("https://img.example/w500/a.jpg");
    expect(wide(backdrops, 600)).toBe("https://img.example/w780/a.jpg");
    expect(wide(backdrops, 1000)).toBe("https://img.example/w1280/a.jpg");
    expect(wide(backdrops, 1600)).toBe("https://img.example/w1280/a.jpg");
  });

  it("returns the first matching role when no widths are given", () => {
    const unsized: Image[] = [
      { role: "backdrop", url: "https://img.example/first.jpg" },
      { role: "backdrop", url: "https://img.example/second.jpg" },
    ];
    expect(wide(unsized, 400)).toBe("https://img.example/first.jpg");
    expect(wide(unsized, 1600)).toBe("https://img.example/first.jpg");
  });

  it("returns the single picture when only one is offered", () => {
    const single: Image[] = [
      { role: "backdrop", url: "https://img.example/only.jpg", width: 780 },
    ];
    expect(wide(single, 400)).toBe("https://img.example/only.jpg");
    expect(wide(single, 1600)).toBe("https://img.example/only.jpg");
  });

  it("passes needed width through tall() fallback to wide()", () => {
    expect(tall(backdrops, 311)).toBe("https://img.example/w500/a.jpg");
    expect(tall(backdrops, 622)).toBe("https://img.example/w780/a.jpg");
    expect(tall(backdrops, 1000)).toBe("https://img.example/w1280/a.jpg");
  });
});
