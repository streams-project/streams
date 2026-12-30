// Host-side tests for the device adapters.
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { GivenLaunch, NoLaunch, NoPlayer, RegistryStore, ServerPictures, StandingStore } from "../adapters";
import { serverFrom } from "../door";
import { RokuNetwork } from "../adapters-network";
import type { BinaryRequest, ReadFetch, StartBinaryTask } from "../adapters-network";
import type { Answer, Call, Clock, Stop } from "../ports";

class FakeClock implements Clock {
  waiting: { ms: number; run: () => void; stopped: boolean }[] = [];

  after(ms: number, run: () => void): Stop {
    const one = { ms, run, stopped: false };
    this.waiting.push(one);
    return {
      stop(): void {
        one.stopped = true;
      },
    };
  }

  pass(): void {
    const due = this.waiting;
    this.waiting = [];
    for (const one of due) if (!one.stopped) one.run();
  }
}

/** A `fetch` a test drives: it hands back a promise and the two ways to settle it. */
function waitingFetch(): {
  ask: ReadFetch;
  answer: (status: number, body: Uint8Array, type?: string | null) => void;
  fail: (reason: string) => void;
  seen: { url: string; options: Parameters<ReadFetch>[1] }[];
} {
  type Reply = {
    status: number;
    arrayBuffer(): Promise<ArrayBuffer>;
    headers?: { get(name: string): string | null };
  };
  const seen: {
    url: string;
    options: Parameters<ReadFetch>[1];
  }[] = [];
  let settle: (answer: Reply) => void = () => {};
  let refuse: (reason: unknown) => void = () => {};
  const ask: ReadFetch = (url, options) => {
    seen.push({ url, options });
    return new Promise<Reply>((keep, drop) => {
      settle = keep;
      refuse = drop;
    });
  };
  return {
    ask,
    seen,
    // `type` is the answer's content type; `null` is an answer that has no such header at all.
    answer: (status: number, body: Uint8Array, type: string | null = "application/x-protobuf") =>
      settle({
        status,
        arrayBuffer: () => Promise.resolve(body.buffer.slice(body.byteOffset, body.byteOffset + body.byteLength) as ArrayBuffer),
        headers: { get: (name: string) => (name === "content-type" ? type : null) },
      }),
    fail: (reason: string) => refuse(new Error(reason)),
  };
}

const CALL: Call = {
  method: "GET",
  url: "https://streams.example/v1/nav",
  headers: {},
  body: null,
  deadlineMs: 10000,
};

/** A promise's `then` runs on the microtask queue, so a case that reads the answer waits for it. */
function settled(check: () => void): Promise<void> {
  return Promise.resolve()
    .then(() => undefined)
    .then(() => undefined)
    .then(check);
}

const unexpectedTask: StartBinaryTask = () => { throw new Error("unexpected binary Task"); };

describe("the network, over fetch", () => {
  it("sends the address, method and headers without a body for a read", () => {
    const asked = waitingFetch();
    new RokuNetwork(new FakeClock(), unexpectedTask, asked.ask).send({
      ...CALL, headers: { accept: "application/x-protobuf" },
    }, () => {});
    expect(asked.seen).toHaveLength(1);
    expect(asked.seen[0]?.url).toBe(CALL.url);
    expect(asked.seen[0]?.options.method).toBe("GET");
    expect(asked.seen[0]?.options.headers).toEqual({ accept: "application/x-protobuf" });
    expect(Object.keys(asked.seen[0]?.options ?? {})).not.toContain("body");
  });

  it("starts the deadline the call carried, and not one of its own", () => {
    const clock = new FakeClock();
    new RokuNetwork(clock, unexpectedTask, waitingFetch().ask).send({ ...CALL, deadlineMs: 1234 }, () => {});
    expect(clock.waiting.map((one) => one.ms)).toEqual([1234]);
  });

  it("answers once the server has answered, and stops the deadline", () => {
    const clock = new FakeClock();
    const asked = waitingFetch();
    const got: Answer[] = [];
    new RokuNetwork(clock, unexpectedTask, asked.ask).send(CALL, (answer) => got.push(answer));
    asked.answer(200, new Uint8Array([7, 8]));
    return settled(() => {
      expect(got).toEqual([{ kind: "reply", status: 200, body: new Uint8Array([7, 8]) }]);
      expect(clock.waiting[0]?.stopped).toBe(true);
    });
  });

  it("answers with no answer when a success is not protobuf, rather than hand JSON to the decoder", () => {
    const asked = waitingFetch();
    const got: Answer[] = [];
    new RokuNetwork(new FakeClock(), unexpectedTask, asked.ask).send(CALL, (answer) => got.push(answer));
    asked.answer(200, new Uint8Array([123, 125]), "application/json");
    return settled(() => {
      expect(got.map((one) => one.kind)).toEqual(["none"]);
    });
  });

  it("lets an answer through that carries no content type, since it cannot be told from one", () => {
    const asked = waitingFetch();
    const got: Answer[] = [];
    new RokuNetwork(new FakeClock(), unexpectedTask, asked.ask).send(CALL, (answer) => got.push(answer));
    asked.answer(200, new Uint8Array([1]), null);
    return settled(() => {
      expect(got.map((one) => one.kind)).toEqual(["reply"]);
    });
  });

  it("passes an error status through whatever its type, for the host to read", () => {
    const asked = waitingFetch();
    const got: Answer[] = [];
    new RokuNetwork(new FakeClock(), unexpectedTask, asked.ask).send(CALL, (answer) => got.push(answer));
    asked.answer(503, new Uint8Array([]), "text/html");
    return settled(() => {
      expect(got.map((one) => one.kind)).toEqual(["reply"]);
    });
  });

  it("answers with no answer when the deadline comes first", () => {
    const clock = new FakeClock();
    const got: Answer[] = [];
    new RokuNetwork(clock, unexpectedTask, waitingFetch().ask).send(CALL, (answer) => got.push(answer));
    clock.pass();
    expect(got).toHaveLength(1);
    expect(got[0]?.kind).toBe("none");
  });

  it("answers once and not twice when the server answers after the deadline", () => {
    const clock = new FakeClock();
    const asked = waitingFetch();
    const got: Answer[] = [];
    new RokuNetwork(clock, unexpectedTask, asked.ask).send(CALL, (answer) => got.push(answer));
    clock.pass();
    expect(asked.seen[0]?.options.signal?.aborted).toBe(true);
    asked.answer(200, new Uint8Array([1]));
    return settled(() => {
      expect(got).toHaveLength(1);
      expect(got[0]?.kind).toBe("none");
    });
  });

  it("answers with no answer when the read itself failed", () => {
    const clock = new FakeClock();
    const asked = waitingFetch();
    const got: Answer[] = [];
    new RokuNetwork(clock, unexpectedTask, asked.ask).send(CALL, (answer) => got.push(answer));
    asked.fail("refused");
    return settled(() => {
      expect(got).toHaveLength(1);
      expect(got[0]?.kind).toBe("none");
    });
  });
});

describe("the network, over the binary Task", () => {
  function task() {
    const seen: BinaryRequest[] = [];
    const answers: Answer[] = [];
    const clock = new FakeClock();
    let result: (reply: unknown) => void = () => {};
    let cancels = 0;
    const fetch = waitingFetch();
    const network = new RokuNetwork(clock, (request, done) => {
      seen.push(request);
      result = done;
      return { stop: () => {
        cancels++;
        result({ status: 200, contentType: "", bodyHex: "" });
      } };
    }, fetch.ask);
    const headers = { "content-type": "application/x-protobuf", authorization: "Bearer fixture" };
    const send = (body: Uint8Array, method = "POST") => network.send(
      { ...CALL, method, body, headers }, (answer) => answers.push(answer),
    );
    return {
      send, seen, answers, clock, headers, reads: fetch.seen,
      reply: (reply: unknown) => result(reply),
      cancels: () => cancels,
    };
  }

  it("hands the Task the exact view bytes, method, deadline and headers", () => {
    const request = task();
    request.send(new Uint8Array([1, 0, 0x80, 0xc3, 0xff, 2]).subarray(1, 5), "PUT");
    expect(request.reads).toHaveLength(0);
    expect(request.seen).toEqual([{
      method: "PUT", url: CALL.url, headers: request.headers, deadlineMs: CALL.deadlineMs, bodyHex: "0080c3ff",
    }]);
    request.reply({ status: 401, contentType: "application/x-protobuf", bodyHex: "FF8000" });
    expect(request.answers).toEqual([{ kind: "reply", status: 401, body: new Uint8Array([255, 128, 0]) }]);
    expect(request.clock.waiting[0]?.stopped).toBe(true);
  });

  it("sends an empty protobuf mutation through the Task", () => {
    const request = task();
    request.send(new Uint8Array());
    expect(request.seen[0]?.bodyHex).toBe("");
    expect(request.reads).toHaveLength(0);
    request.reply({ status: 204, contentType: "", bodyHex: "" });
    expect(request.answers).toEqual([{ kind: "reply", status: 204, body: new Uint8Array() }]);
  });

  it("maps malformed or failed Task responses to no answer", () => {
    const failures = [
      { status: 200, contentType: "application/json", bodyHex: "7b7d" },
      { status: 200, contentType: "", bodyHex: "x0" },
      { status: -7, contentType: "", bodyHex: "" },
      { reason: "could not stage the binary request" },
    ];
    for (const failure of failures) {
      const request = task();
      request.send(new Uint8Array([1]));
      request.reply(failure);
      expect(request.answers.map((answer) => answer.kind)).toEqual(["none"]);
    }
  });

  it("cancels on deadline and ignores a reply during or after cancellation", () => {
    const request = task();
    request.send(new Uint8Array([1]));
    request.clock.pass();
    request.reply({ status: 200, contentType: "", bodyHex: "00" });
    expect(request.cancels()).toBe(1);
    expect(request.answers).toEqual([{ kind: "none", reason: "the server did not answer in time" }]);
  });
});

describe("what this app keeps", () => {
  it("holds a value and hands it back", () => {
    const store = new StandingStore();
    expect(store.get("app:server")).toBeNull();
    store.put("app:server", "https://streams.example");
    expect(store.get("app:server")).toBe("https://streams.example");
    store.delete("app:server");
    expect(store.get("app:server")).toBeNull();
  });

  it("hands back nothing for a name nothing was ever written under", () => {
    // `constructor` and `toString` are on every plain object in this language, and a store that
    // answered with one of them would hand `src/door.ts` a function where an address should be.
    const store = new StandingStore();
    expect(store.get("constructor")).toBeNull();
    expect(store.get("toString")).toBeNull();
    expect(serverFrom({}, store.get("toString")).from).toBe("none");
  });

  it("skips redundant firmware registry writes and flushes when the stored value is unchanged", () => {
    const backing: Record<string, string> = { "app:server": "https://streams.example" };
    let writes = 0;
    let flushes = 0;
    const store = new RegistryStore({
      create: () => ({
        read: (key) => backing[key] ?? null,
        write: (key, value) => {
          writes += 1;
          backing[key] = value;
          return true;
        },
        delete: (key) => {
          delete backing[key];
          return true;
        },
      }),
      flush: () => {
        flushes += 1;
        return true;
      },
    });
    store.put("app:server", "https://streams.example");
    expect(writes).toBe(0);
    expect(flushes).toBe(0);
    store.put("app:server", "https://other.example");
    expect(writes).toBe(1);
    expect(flushes).toBe(1);
    store.put("app:server", "https://other.example");
    expect(writes).toBe(1);
    expect(flushes).toBe(1);
  });
});

describe("where a screen's pictures come from", () => {
  const pictures = new ServerPictures(() => "https://streams.example");

  it("leaves a whole address alone, which is what the catalogue sends", () => {
    expect(pictures.of("https://images.example/p/1001.jpg")).toBe(
      "https://images.example/p/1001.jpg",
    );
  });

  it("resolves a path against the server, so no screen joins two halves of an address", () => {
    expect(pictures.of("/mark.png")).toBe("https://streams.example/mark.png");
    expect(pictures.of("mark.png")).toBe("https://streams.example/mark.png");
  });

  it("answers nothing for a title with no art of that shape", () => {
    expect(pictures.of(null)).toBeNull();
    expect(pictures.of(undefined)).toBeNull();
    expect(pictures.of("")).toBeNull();
  });
});

describe("the ports nobody has plugged anything into", () => {
  it("say what was asked of them rather than swallowing it", () => {
    const player = new NoPlayer();
    const heard: string[] = [];
    player.listen((event) => heard.push(event));
    player.command({ op: "play" });
    expect(player.asked).toEqual(["play"]);
    expect(heard).toHaveLength(1);
  });

  it("and a launch with no parameters falls through to the kept address", () => {
    expect(new NoLaunch().parameters()).toEqual({});
    expect(serverFrom(new NoLaunch().parameters(), "https://kept.example").from).toBe("kept");
    expect(new GivenLaunch({ server: "https://one.example" }).parameters()).toEqual({
      server: "https://one.example",
    });
  });

  it("enables gzip decompression on the binary roUrlTransfer worker before sending", () => {
    const brs = readFileSync(
      join("apps", "roku", "pkg", "components", "ChannelBinaryRequest.brs"),
      "utf8",
    );
    const enableAt = brs.indexOf("transfer.EnableEncodings(true)");
    const sendAt = brs.indexOf("transfer.AsyncPostFromFileToFile(");
    expect(enableAt).toBeGreaterThan(-1);
    expect(sendAt).toBeGreaterThan(enableAt);
    expect(brs.toLowerCase()).not.toContain("accept-encoding");
  });
});
