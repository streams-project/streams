// What napi_bridge.c exports (ABI 2): four functions carrying contract.v1 protobuf ArrayBuffers.
// `step` throws when the core refuses a message; the core's statuses are in platform/bridges/c/core.h.
export const abi: () => number;
/** A handle for a core speaking contract.v1 protobuf, or 0 when the CoreConfig did not read. */
export const open: (config: ArrayBuffer) => number;
/** CoreIn in, CoreOut out. Throws when the core refuses the message. */
export const step: (handle: number, input: ArrayBuffer) => ArrayBuffer;
export const close: (handle: number) => void;
