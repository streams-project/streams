import type { DomNode } from "@roku-sdk/interfaces";
import { onCleanup, onMount, setProp } from "@roku-sdk/solid";
import type { BinaryRequest, StartBinaryTask } from "../adapters-network";
import "../../pkg/components/ChannelBinaryRequest.xml";

interface Pending {
  id: string;
  request: BinaryRequest & { fileId: string };
  result: (reply: unknown) => void;
  cancelled: boolean;
}

let nextFile = 0;

/**
 * Keeps one persistent `<channelBinaryRequest>` worker Task alive for all binary protobuf HTTP
 * transfers instead of spawning and tearing down a SceneGraph Task thread per request.
 */
export function binaryTasks() {
  const inflight = new Map<string, Pending>();
  const queued: Pending[] = [];
  let workerNode: DomNode | undefined;
  let mounted = false;

  const dispatch = (entry: Pending): void => {
    if (workerNode === undefined || entry.cancelled) return;
    setProp(workerNode, "enqueue", { ...entry.request });
  };

  const receive = (reply: unknown): void => {
    if (reply === null || reply === undefined || typeof reply !== "object") return;
    const id = "id" in reply && typeof (reply as { id?: unknown }).id === "string"
      ? (reply as { id: string }).id
      : null;
    if (id === null) return;
    const entry = inflight.get(id);
    if (entry === undefined) return;
    inflight.delete(id);
    if (!entry.cancelled) entry.result(reply);
  };

  const start: StartBinaryTask = (request, result) => {
    const id = String(++nextFile);
    const entry: Pending = {
      id,
      request: { ...request, fileId: id },
      result,
      cancelled: false,
    };
    inflight.set(id, entry);
    if (mounted && workerNode !== undefined) {
      dispatch(entry);
    } else {
      queued.push(entry);
    }
    return {
      stop: () => {
        entry.cancelled = true;
        inflight.delete(id);
        if (mounted && workerNode !== undefined) {
          setProp(workerNode, "cancelId", id);
        }
      },
    };
  };

  function Tasks() {
    onMount(() => {
      if (workerNode === undefined) return;
      mounted = true;
      setProp(workerNode, "onResult", receive);
      setProp(workerNode, "control", "RUN");
      while (queued.length > 0) {
        const entry = queued.shift()!;
        if (!entry.cancelled) dispatch(entry);
      }
    });
    onCleanup(() => {
      mounted = false;
      inflight.clear();
      queued.length = 0;
    });
    return (
      <channelBinaryRequest
        ref={(node: DomNode) => { workerNode = node; }}
      />
    );
  }

  return { start, Tasks };
}
