// The UTF-8 fallback against the native codec, over every string the fixtures hold, and then the
// whole decode path with the fallback installed: the case of a runtime with no `TextDecoder`.

import { readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";

import { convert } from "../decode";
import { FALLBACK, decodeUtf8, encodeUtf8 } from "../utf8";
import { configureTextEncoding } from "../../wire/runtime/wire/index.js";
import { StringsSchema } from "../../wire/contract/v1/hello_pb";

declare const TextEncoder: new () => { encode(text: string): Uint8Array };
declare const TextDecoder: new () => { decode(bytes: Uint8Array): string };

const ROOT = join(__dirname, "..", "..", "..", "..");
const VALID = join(ROOT, "platform", "contract", "fixtures", "2026-11-05", "valid");

function strings(value: unknown, out: string[]): string[] {
  if (typeof value === "string") out.push(value);
  else if (Array.isArray(value)) value.forEach((one) => strings(one, out));
  else if (value !== null && typeof value === "object") {
    for (const key of Object.keys(value as object)) {
      out.push(key);
      strings((value as { [key: string]: unknown })[key], out);
    }
  }
  return out;
}

const SAMPLES = [
  "", "a", "é", "تشغيل", "日本語", "😀", "a😀b", "\u{10ffff}", "\u0000", "\u007f", "\u0080", "߿", "ࠀ", "￿",
  "\ud800", "x\udc00y", "\ud83d",
];

describe("the utf-8 fallback", () => {
  const native = new TextEncoder();
  const decoder = new TextDecoder();
  const corpus: string[] = [...SAMPLES];
  for (const name of readdirSync(VALID).filter((one) => one.endsWith(".json"))) {
    strings(JSON.parse(readFileSync(join(VALID, name), "utf8")), corpus);
  }

  it("encodes every string of the corpus to the bytes the native encoder writes", () => {
    const wrong = corpus.filter((text) => Array.from(encodeUtf8(text)).join(",") !== Array.from(native.encode(text)).join(","));
    expect(wrong).toEqual([]);
    expect(corpus.length > 500).toBe(true);
  });

  it("decodes what it encodes, and what the native decoder would", () => {
    const wrong = corpus.filter((text) => decodeUtf8(native.encode(text)) !== decoder.decode(native.encode(text)));
    expect(wrong).toEqual([]);
  });

  it("reads bytes that are not utf-8 as the native decoder does, with the replacement character", () => {
    const bad = [[0xff], [0xc0, 0x80], [0xe0, 0x80, 0x80], [0xed, 0xa0, 0x80], [0xf4, 0x90, 0x80, 0x80], [0xe2, 0x82], [0xc3], [0x41, 0x80, 0x42]];
    const wrong = bad.filter((one) => decodeUtf8(Uint8Array.from(one)) !== decoder.decode(Uint8Array.from(one)));
    expect(wrong).toEqual([]);
  });

  it("carries a whole answer through the protobuf runtime with no native codec", () => {
    const bytes = readFileSync(join(ROOT, "platform", "contract-proto", "fixtures", "2026-12-05", "Strings.ar.pb"));
    const want = JSON.parse(readFileSync(join(VALID, "Strings.ar.json"), "utf8"));
    configureTextEncoding(FALLBACK);
    let got: unknown;
    try {
      got = convert(StringsSchema, bytes);
    } finally {
      configureTextEncoding(undefined as never);
    }
    expect(got).toEqual(want);
  });
});
