// The host of a session in a browser. It does what templates/terminal does, with the same tape:
// it holds the clock and the one wake, performs effects, and writes every message as hex protobuf.

import type { Core, CoreModule } from "../../../bridges/ts/core";

/** What one tape left behind. */
export interface Run {
  transcript: string;
  steps: number;
}

const UTF8_ENC = new TextEncoder();
const UTF8_DEC = new TextDecoder();

function fromHex(hex: string): Uint8Array {
  const out = new Uint8Array(hex.length / 2);
  for (let i = 0; i < out.length; i++) {
    out[i] = parseInt(hex.slice(i * 2, i * 2 + 2), 16);
  }
  return out;
}

function toHex(bytes: Uint8Array): string {
  const parts = new Array<string>(bytes.length);
  for (let i = 0; i < bytes.length; i++) {
    parts[i] = bytes[i].toString(16).padStart(2, "0");
  }
  return parts.join("");
}

function pushVarint(out: number[], value: number): void {
  let v = value;
  while (v >= 0x80) {
    out.push((v & 0x7f) | 0x80);
    v = Math.floor(v / 128);
  }
  out.push(v & 0x7f);
}

function pushTag(out: number[], field: number, wire: number): void {
  pushVarint(out, field * 8 + wire);
}

function pushLd(out: number[], field: number, bytes: Uint8Array): void {
  pushTag(out, field, 2);
  pushVarint(out, bytes.length);
  for (let i = 0; i < bytes.length; i++) {
    out.push(bytes[i]);
  }
}

class Reader {
  pos = 0;
  constructor(private readonly data: Uint8Array) {}
  done(): boolean {
    return this.pos >= this.data.length;
  }
  varint(): number {
    let result = 0;
    let mul = 1;
    while (this.pos < this.data.length) {
      const b = this.data[this.pos++];
      result += (b & 0x7f) * mul;
      if ((b & 0x80) === 0) return result;
      mul *= 128;
    }
    throw new Error("truncated varint");
  }
  bytes(): Uint8Array {
    const len = this.varint();
    const slice = this.data.subarray(this.pos, this.pos + len);
    this.pos += len;
    return slice;
  }
  skip(wire: number): void {
    if (wire === 0) {
      this.varint();
    } else if (wire === 1) {
      this.pos += 8;
    } else if (wire === 2) {
      const len = this.varint();
      this.pos += len;
    } else if (wire === 5) {
      this.pos += 4;
    } else {
      throw new Error(`unknown wire type ${wire}`);
    }
  }
}

function methodWord(code: number): string {
  switch (code) {
    case 1: return "GET";
    case 2: return "POST";
    case 3: return "PUT";
    case 4: return "PATCH";
    case 5: return "DELETE";
    default: throw new Error(`unknown http method ${code}`);
  }
}

class Host {
  private core: Core | null = null;
  private readonly store = new Map<string, Uint8Array>();
  private readonly secrets = new Map<string, Uint8Array>();
  private hasStore = false;
  private hasSecret = false;
  private contractYmd = 0;
  private wallStart = 0;
  private clock = 0;
  private monoBase = 0;
  private wake: number | null = null;
  private nextAnswer = 0;
  private readonly lines: string[];
  readonly run: Run = { transcript: "", steps: 0 };

  constructor(
    private readonly module: CoreModule,
    tape: string,
  ) {
    this.lines = tape.split("\n").filter((line) => line.length > 0);
  }

  play(): void {
    for (const line of this.lines) {
      const space = line.indexOf(" ");
      const word = space < 0 ? line : line.slice(0, space);
      const rest = space < 0 ? "" : line.slice(space + 1);
      if (word === "contract") {
        this.contractYmd = Number(rest);
      } else if (word === "wall") {
        this.wallStart = Number(rest);
      } else if (word === "device") {
        this.hasStore = rest[0] === "1";
        this.hasSecret = rest[2] === "1";
      } else if (word === "open") {
        this.open(rest);
      } else if (word === "at") {
        this.advanceTo(Number(rest));
      } else if (word === "forget") {
        this.secrets.clear();
      } else if (word === "step") {
        this.step(rest.length > 0 ? fromHex(rest) : new Uint8Array(0));
      } else if (!line.startsWith("http\t")) {
        throw new Error(`unknown line: ${line}`);
      }
    }
    this.core?.close();
  }

  private open(line: string): void {
    const hex = line.slice(2);
    if (line[0] === "1") {
      this.monoBase = this.clock;
    }
    this.core?.close();
    const cfg = fromHex(hex);
    this.core = this.module.open(cfg);
    this.wake = null;
    this.run.transcript += `open ${hex}\n`;
  }

  private advanceTo(at: number): void {
    while (this.wake !== null && this.wake + this.monoBase <= at) {
      this.clock = this.wake + this.monoBase;
      this.step(new Uint8Array(0));
    }
    this.clock = at;
  }

  private step(firstEvents: Uint8Array): void {
    let eventsField = firstEvents;
    for (;;) {
      const cdate: number[] = [];
      pushTag(cdate, 1, 0);
      pushVarint(cdate, this.contractYmd);

      const input: number[] = [];
      pushLd(input, 1, new Uint8Array(cdate));
      pushTag(input, 2, 0);
      pushVarint(input, this.wallStart + this.clock);
      pushTag(input, 3, 0);
      pushVarint(input, this.clock - this.monoBase);
      for (let i = 0; i < eventsField.length; i++) {
        input.push(eventsField[i]);
      }

      const inBytes = new Uint8Array(input);
      const outBytes = this.core!.step(inBytes);
      this.run.steps += 1;
      this.run.transcript += `in ${toHex(inBytes)}\nout ${toHex(outBytes)}\n`;

      this.wake = null;
      const nextEvents: number[] = [];
      const reader = new Reader(outBytes);
      while (!reader.done()) {
        const tag = reader.varint();
        const field = Math.floor(tag / 8);
        const wire = tag & 7;
        if (field === 2 && wire === 2) {
          this.performEffect(reader.bytes(), nextEvents);
        } else if (field === 4 && wire === 0) {
          this.wake = reader.varint();
        } else {
          reader.skip(wire);
        }
      }
      if (nextEvents.length === 0) {
        break;
      }
      eventsField = new Uint8Array(nextEvents);
    }
    if (this.wake !== null && this.wake + this.monoBase <= this.clock) {
      throw new Error("busy loop");
    }
  }

  private performEffect(effectBytes: Uint8Array, nextEvents: number[]): void {
    const reader = new Reader(effectBytes);
    let id = new Uint8Array(0);
    let kind = 0;
    let body = new Uint8Array(0);
    while (!reader.done()) {
      const tag = reader.varint();
      const field = Math.floor(tag / 8);
      const wire = tag & 7;
      if (field === 1 && wire === 2) {
        id = reader.bytes();
      } else if (field >= 2 && field <= 9 && wire === 2) {
        kind = field;
        body = reader.bytes();
      } else {
        reader.skip(wire);
      }
    }
    if (kind === 2) {
      const ev = this.performHttp(UTF8_DEC.decode(id), body);
      pushLd(nextEvents, 4, ev);
    } else if (kind === 3 && this.hasStore) {
      this.performTable(this.store, id, body, 4, nextEvents);
    } else if (kind === 4 && this.hasSecret) {
      this.performTable(this.secrets, id, body, 5, nextEvents);
    } else if (kind < 6 || kind > 9) {
      const ev: number[] = [];
      if (id.length > 0) pushLd(ev, 1, id);
      pushLd(ev, 7, new Uint8Array(0));
      pushLd(nextEvents, 4, new Uint8Array(ev));
    }
  }

  private performTable(
    table: Map<string, Uint8Array>,
    id: Uint8Array,
    body: Uint8Array,
    doneField: number,
    nextEvents: number[],
  ): void {
    const reader = new Reader(body);
    let op = 0;
    let key = "";
    let val = new Uint8Array(0);
    while (!reader.done()) {
      const tag = reader.varint();
      const field = Math.floor(tag / 8);
      const wire = tag & 7;
      if (field === 1 && wire === 0) {
        op = reader.varint();
      } else if (field === 2 && wire === 2) {
        key = UTF8_DEC.decode(reader.bytes());
      } else if (field === 3 && wire === 2) {
        val = new Uint8Array(reader.bytes());
      } else {
        reader.skip(wire);
      }
    }
    const inner: number[] = [];
    if (op === 1) {
      const held = table.get(key);
      if (held !== undefined) pushLd(inner, 1, held);
    } else if (op === 2) {
      table.set(key, val);
    } else if (op === 3) {
      table.delete(key);
    } else if (op === 4) {
      const names = [...table.keys()].filter((name) => name.startsWith(key)).sort();
      for (const name of names) {
        pushLd(inner, 2, UTF8_ENC.encode(name));
      }
    }
    const ev: number[] = [];
    if (id.length > 0) pushLd(ev, 1, id);
    pushLd(ev, doneField, new Uint8Array(inner));
    pushLd(nextEvents, 4, new Uint8Array(ev));
  }

  private performHttp(effectId: string, body: Uint8Array): Uint8Array {
    const reader = new Reader(body);
    let method = 0;
    let path = "";
    while (!reader.done()) {
      const tag = reader.varint();
      const field = Math.floor(tag / 8);
      const wire = tag & 7;
      if (field === 1 && wire === 0) {
        method = reader.varint();
      } else if (field === 2 && wire === 2) {
        path = UTF8_DEC.decode(reader.bytes());
      } else {
        reader.skip(wire);
      }
    }
    while (this.nextAnswer < this.lines.length && !this.lines[this.nextAnswer].startsWith("http\t")) {
      this.nextAnswer += 1;
    }
    const line = this.lines[this.nextAnswer];
    this.nextAnswer += 1;
    if (line === undefined) {
      throw new Error(`no answer left for ${effectId}`);
    }
    const [, id, m, p, hex] = line.split("\t");
    const asked = [effectId, methodWord(method), path].map((part) => JSON.stringify(part));
    if (id !== asked[0] || m !== asked[1] || p !== asked[2]) {
      throw new Error(`the tape does not fit ${asked.join(" ")}`);
    }
    return fromHex(hex);
  }
}

/** Run one tape through a module. */
export function playTape(module: CoreModule, tape: string): Run {
  const host = new Host(module, tape);
  host.play();
  return host.run;
}
