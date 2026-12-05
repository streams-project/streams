// What napi_bridge.c exports, as ArkTS reads it. Four functions for a JSON core, two more for a
// protobuf one (open_proto, step_proto, which carry ArrayBuffers), and no rules.
// `step` throws when the core refuses a message; the core's own statuses are in
// platform/bridges/c/core.h.
export const abi: () => number;
/** A handle, or 0 when the config did not read. */
export const open: (config: string) => number;
export const step: (handle: number, input: string) => string;
export const close: (handle: number) => void;
/** A handle for a core that speaks contract.v1 protobuf, or 0 when the CoreConfig did not read. */
export const open_proto: (config: ArrayBuffer) => number;
/** CoreIn in, CoreOut out. Throws when the core refuses the message. */
export const step_proto: (handle: number, input: ArrayBuffer) => ArrayBuffer;
