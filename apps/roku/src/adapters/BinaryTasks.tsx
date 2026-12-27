import type { DomNode } from "@roku-sdk/interfaces";
import { For, createSignal, onCleanup, onMount, setProp } from "@roku-sdk/solid";
import type { BinaryRequest, StartBinaryTask } from "../adapters-network";
import "../../pkg/components/ChannelBinaryRequest.xml";

interface Pending {
  request: BinaryRequest & { fileId: string };
  result: (reply: unknown) => void;
  node?: DomNode;
  cancelled: boolean;
  release?: ReturnType<typeof setTimeout>;
}

let nextFile = 0;

export function binaryTasks() {
  const [pending, setPending] = createSignal<Pending[]>([]);

  const remove = (entry: Pending): void => {
    if (entry.release !== undefined) clearTimeout(entry.release);
    setPending((entries) => entries.filter((candidate) => candidate !== entry));
  };

  const start: StartBinaryTask = (request, result) => {
    const entry: Pending = {
      request: { ...request, fileId: String(++nextFile) },
      result,
      cancelled: false,
    };
    setPending((entries) => [...entries, entry]);
    return {
      stop: () => {
        entry.cancelled = true;
        if (entry.node === undefined) {
          remove(entry);
        } else {
          setProp(entry.node, "cancelled", true);
          // Let the Task acknowledge the cancel after deleting its files. Release the node even
          // if a stopped or broken Task cannot publish a result.
          entry.release = setTimeout(() => remove(entry), 1000);
        }
      },
    };
  };

  function Tasks() {
    return <For each={pending()}>{(entry) => {
      const receive = (reply: unknown): void => {
        if (reply === null || reply === undefined) return;
        remove(entry);
        if (!entry.cancelled) entry.result(reply);
      };
      onMount(() => {
        if (entry.node === undefined) return;
        setProp(entry.node, "onResult", receive);
        setProp(entry.node, "control", "RUN");
      });
      onCleanup(() => {
        if (entry.release !== undefined) clearTimeout(entry.release);
      });
      return (
        <channelBinaryRequest
          ref={(node: DomNode) => { entry.node = node; }}
          request={{ ...entry.request }}
        />
      );
    }}</For>;
  }

  return { start, Tasks };
}
