// Firmware fetch reads binary responses but accepts only string request bodies. Route every
// protobuf body through the file-to-file Task, including a zero-byte protobuf message.
import { WIRE_TYPE } from "./ports";
import type { Answer, Call, Clock, Network, Stop } from "./ports";

const METHODS = ["GET", "POST", "PUT", "DELETE", "PATCH", "HEAD"] as const;
type Method = (typeof METHODS)[number];
const isMethod = (method: string): method is Method => METHODS.some((allowed) => allowed === method);

export type ReadFetch = (
  url: string,
  options: { method: Method; headers: Record<string, string>; signal?: InstanceType<typeof AbortController>["signal"] },
) => Promise<{
  status: number;
  arrayBuffer(): Promise<ArrayBuffer>;
  headers?: { get(name: string): string | null | undefined };
}>;

export interface BinaryRequest {
  method: Method;
  url: string;
  headers: Record<string, string>;
  bodyHex: string;
  deadlineMs: number;
}

// Hex uses only ASCII in SceneGraph fields. The Task decodes it before making the HTTP request.
export type StartBinaryTask = (request: BinaryRequest, result: (reply: unknown) => void) => Stop;

const HEX_BYTE: readonly string[] = Array.from({ length: 256 }, (_unused, value) =>
  value.toString(16).padStart(2, "0"),
);

function hexNibble(code: number): number {
  if (code >= 48 && code <= 57) return code - 48;
  if (code >= 97 && code <= 102) return code - 87;
  if (code >= 65 && code <= 70) return code - 55;
  return -1;
}

function toHex(bytes: Uint8Array): string {
  const len = bytes.length;
  if (len === 0) return "";
  let out = "";
  for (let i = 0; i < len; i++) {
    out += HEX_BYTE[bytes[i]!]!;
  }
  return out;
}

function fromHex(hex: string): Uint8Array | null {
  const len = hex.length;
  if ((len & 1) !== 0) return null;
  const half = len >>> 1;
  const bytes = new Uint8Array(half);
  for (let i = 0, j = 0; i < half; i++, j += 2) {
    const hi = hexNibble(hex.charCodeAt(j));
    const lo = hexNibble(hex.charCodeAt(j + 1));
    if ((hi | lo) < 0) return null;
    bytes[i] = (hi << 4) | lo;
  }
  return bytes;
}

const timeout: Answer = { kind: "none", reason: "the server did not answer in time" };

function responseProblem(status: number, contentType?: string | null): string | null {
  if (!Number.isInteger(status) || status < 100 || status > 599) {
    return "the transfer did not return an HTTP status";
  }
  if (status >= 200 && status <= 299 && contentType) {
    const essence = contentType.split(";", 1)[0]?.trim().toLowerCase();
    if (essence !== WIRE_TYPE) return `the server answered ${contentType}, not ${WIRE_TYPE}`;
  }
  return null;
}

function binaryAnswer(value: unknown): Answer {
  if (typeof value === "object" && value !== null) {
    if ("reason" in value && typeof value.reason === "string") {
      return { kind: "none", reason: value.reason };
    }
    if ("status" in value && typeof value.status === "number" &&
        "contentType" in value && typeof value.contentType === "string" &&
        "bodyHex" in value && typeof value.bodyHex === "string") {
      const problem = responseProblem(value.status, value.contentType);
      if (problem !== null) return { kind: "none", reason: problem };
      const body = fromHex(value.bodyHex);
      if (body !== null) return { kind: "reply", status: value.status, body };
    }
  }
  return { kind: "none", reason: "the binary transfer response could not be read" };
}

export class RokuNetwork implements Network {
  constructor(
    private readonly clock: Clock,
    private readonly startBinary: StartBinaryTask,
    private readonly read: ReadFetch = fetch,
  ) {}

  send(call: Call, done: (answer: Answer) => void): void {
    const { method, url, headers, body, deadlineMs } = call;
    if (!isMethod(method) || (body !== null && (method === "GET" || method === "HEAD"))) {
      done({ kind: "none", reason: "unsupported HTTP request method" });
      return;
    }

    let answered = false;
    let transfer: Stop | undefined;
    const finish = (answer: Answer, cancel = false): void => {
      if (answered) return;
      answered = true;
      timer.stop();
      try {
        if (cancel) transfer?.stop();
      } finally {
        done(answer);
      }
    };
    const timer = this.clock.after(deadlineMs, () => finish(timeout, true));

    try {
      if (body !== null) {
        transfer = this.startBinary({ method, url, headers, bodyHex: toHex(body), deadlineMs }, (reply) => {
          finish(binaryAnswer(reply));
        });
      } else {
        const abort = typeof AbortController === "function" ? new AbortController() : undefined;
        const options = abort ? { method, headers, signal: abort.signal } : { method, headers };
        transfer = { stop: () => abort?.abort() };
        void this.read(url, options).then((answer) => {
          if (answered) return;
          const problem = responseProblem(answer.status, answer.headers?.get("content-type"));
          if (problem !== null) {
            finish({ kind: "none", reason: problem });
            return;
          }
          return answer.arrayBuffer().then(
            (buffer) => finish({ kind: "reply", status: answer.status, body: new Uint8Array(buffer) }),
            () => finish({ kind: "none", reason: "the answer could not be read" }),
          );
        }).catch(() => finish({ kind: "none", reason: "the request could not be sent" }));
      }
    } catch {
      finish({ kind: "none", reason: "the request could not be sent" });
    }
  }
}
