/* The functions of the core. They carry bytes and hold no rules. A handle from core_open carries
 * UTF-8 JSON; a handle from core_open_proto carries contract.v1 protobuf (CoreConfig to open,
 * CoreIn in, CoreOut out). core_open_proto is only in builds with the proto feature, off by
 * default in both bridges until a host switches.
 */
#ifndef CORE_H
#define CORE_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

#define CORE_ABI 1

#define CORE_OK 0
#define CORE_BAD_MESSAGE 1
#define CORE_PANICKED 2
#define CORE_BAD_CALL 3

typedef struct CoreHandle CoreHandle;

uint32_t core_abi(void);
uint8_t *core_alloc(size_t len);
void core_free(uint8_t *ptr, size_t len);
CoreHandle *core_open(const uint8_t *cfg_ptr, size_t cfg_len);
CoreHandle *core_open_proto(const uint8_t *cfg_ptr, size_t cfg_len);
int32_t core_step(CoreHandle *handle, const uint8_t *in_ptr, size_t in_len, uint8_t **out_ptr_out, size_t *out_len_out);
void core_close(CoreHandle *handle);

#ifdef __cplusplus
}
#endif

#endif
