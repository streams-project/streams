/* The core's four ABI 2 functions, as ArkTS sees them: `abi`, `open`, `step`, `close`.
 * `open` takes a `contract.v1.CoreConfig` ArrayBuffer; `step` takes a `contract.v1.CoreIn`
 * ArrayBuffer and returns a `contract.v1.CoreOut` ArrayBuffer. Bytes go in and bytes come out,
 * and no rules live here. */
#include <stddef.h>
#include <stdint.h>
#include <string.h>

#include "napi/native_api.h"

#include "core.h"

static napi_value handle_of(napi_env env, CoreHandle *handle) {
    napi_value answer;
    if (napi_create_int64(env, (int64_t)(intptr_t)handle, &answer) != napi_ok) {
        return NULL;
    }
    return answer;
}

static CoreHandle *handle_in(napi_env env, napi_value given) {
    int64_t number = 0;
    napi_get_value_int64(env, given, &number);
    return (CoreHandle *)(intptr_t)number;
}

static napi_value nothing(napi_env env) {
    napi_value answer;
    if (napi_get_undefined(env, &answer) != napi_ok) {
        return NULL;
    }
    return answer;
}

static int bytes_in(napi_env env, napi_value given, const uint8_t **data, size_t *len) {
    void *at = NULL;
    size_t size = 0;
    if (napi_get_arraybuffer_info(env, given, &at, &size) != napi_ok) {
        return 0;
    }
    *data = (const uint8_t *)at;
    *len = size;
    return 1;
}

static napi_value abi(napi_env env, napi_callback_info info) {
    (void)info;
    napi_value answer;
    if (napi_create_int32(env, (int32_t)core_abi(), &answer) != napi_ok) {
        return NULL;
    }
    return answer;
}

static napi_value open_core(napi_env env, napi_callback_info info) {
    size_t count = 1;
    napi_value args[1];
    if (napi_get_cb_info(env, info, &count, args, NULL, NULL) != napi_ok || count < 1) {
        napi_throw_error(env, NULL, "open takes one config");
        return nothing(env);
    }
    const uint8_t *config = NULL;
    size_t len = 0;
    if (!bytes_in(env, args[0], &config, &len)) {
        napi_throw_error(env, NULL, "the config is not an ArrayBuffer");
        return nothing(env);
    }
    return handle_of(env, core_open(config, len));
}

static napi_value step(napi_env env, napi_callback_info info) {
    size_t count = 2;
    napi_value args[2];
    if (napi_get_cb_info(env, info, &count, args, NULL, NULL) != napi_ok || count < 2) {
        napi_throw_error(env, NULL, "step takes a handle and a message");
        return nothing(env);
    }
    const uint8_t *input = NULL;
    size_t len = 0;
    if (!bytes_in(env, args[1], &input, &len)) {
        napi_throw_error(env, NULL, "the message is not an ArrayBuffer");
        return nothing(env);
    }
    uint8_t *out = NULL;
    size_t out_len = 0;
    int32_t status = core_step(handle_in(env, args[0]), input, len, &out, &out_len);
    if (status != CORE_OK) {
        napi_throw_error(env, NULL, "the core refused a step");
        return nothing(env);
    }
    void *copy = NULL;
    napi_value answer;
    napi_status made = napi_create_arraybuffer(env, out_len, &copy, &answer);
    if (made == napi_ok && out_len > 0) {
        memcpy(copy, out, out_len);
    }
    core_free(out, out_len);
    if (made != napi_ok) {
        napi_throw_error(env, NULL, "the answer did not fit");
        return nothing(env);
    }
    return answer;
}

static napi_value close_core(napi_env env, napi_callback_info info) {
    size_t count = 1;
    napi_value args[1];
    if (napi_get_cb_info(env, info, &count, args, NULL, NULL) != napi_ok || count < 1) {
        napi_throw_error(env, NULL, "close takes a handle");
        return nothing(env);
    }
    core_close(handle_in(env, args[0]));
    return nothing(env);
}

static napi_value start(napi_env env, napi_value exports) {
    napi_property_descriptor four[] = {
        {"abi", NULL, abi, NULL, NULL, NULL, napi_default, NULL},
        {"open", NULL, open_core, NULL, NULL, NULL, napi_default, NULL},
        {"step", NULL, step, NULL, NULL, NULL, napi_default, NULL},
        {"close", NULL, close_core, NULL, NULL, NULL, napi_default, NULL},
    };
    napi_define_properties(env, exports, sizeof(four) / sizeof(four[0]), four);
    return exports;
}

static napi_module streamscore = {
    .nm_version = 1,
    .nm_flags = 0,
    .nm_filename = NULL,
    .nm_register_func = start,
    .nm_modname = "streamscore",
    .nm_priv = NULL,
    .reserved = {0},
};

__attribute__((constructor)) static void announce(void) {
    napi_module_register(&streamscore);
}
