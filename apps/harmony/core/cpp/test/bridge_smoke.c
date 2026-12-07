/* Smoke test: real `napi_bridge.c` linked against real ABI 2 `libbridge_c.a`. */
#include <stdint.h>
#include <stdio.h>
#include <string.h>

#include "core.h"
#include "stub.h"

static int checks;
static int failures;

static void ok(int held, const char *what) {
    checks += 1;
    printf("%s %s\n", held ? "ok  " : "FAIL", what);
    if (!held) {
        failures += 1;
    }
}

static napi_value call(const char *name, napi_value *args, size_t count) {
    napi_callback method = stub_method(name);
    if (method == NULL) {
        return NULL;
    }
    return stub_call(method, args, count);
}

static napi_value file_buffer(const char *path) {
    FILE *file = fopen(path, "rb");
    if (file == NULL) {
        return NULL;
    }
    static uint8_t bytes[1 << 16];
    size_t len = fread(bytes, 1, sizeof(bytes), file);
    fclose(file);
    return len == 0 ? NULL : stub_buffer(bytes, len);
}

int main(int count, char **argv) {
    if (count < 2) {
        printf("usage: smoke <contract-proto fixtures folder>\n");
        return 2;
    }

    stub_reset();
    stub_start();
    ok(stub_started() && stub_methods() == 4, "the module registers its four ABI 2 functions");

    {
        napi_value answer = call("abi", NULL, 0);
        ok(stub_is_number(answer) && stub_number_of(answer) == CORE_ABI,
           "the linked core carries ABI 2");
    }

    {
        char path[512];
        snprintf(path, sizeof(path), "%s/CoreConfig.hosted_tv.pb", argv[1]);
        napi_value config = file_buffer(path);
        snprintf(path, sizeof(path), "%s/CoreIn.heartbeat_timer.pb", argv[1]);
        napi_value beat = file_buffer(path);
        ok(config != NULL && beat != NULL, "the protobuf fixtures read");

        napi_value args[2];
        args[0] = stub_say("not protobuf");
        int before = stub_throws();
        call("open", args, 1);
        ok(stub_throws() == before + 1, "a string is refused where an ArrayBuffer is wanted");

        args[0] = stub_buffer((const uint8_t *)"\xff\xff", 2);
        napi_value none = call("open", args, 1);
        ok(stub_is_number(none) && stub_number_of(none) == 0,
           "a config that is not protobuf gives no handle, and the host sees 0");

        args[0] = config;
        napi_value handle = call("open", args, 1);
        ok(stub_is_number(handle) && stub_number_of(handle) != 0,
           "a CoreConfig protobuf opens a real core");

        args[0] = handle;
        args[1] = beat;
        napi_value answer = call("step", args, 2);
        ok(stub_is_buffer(answer) && stub_buffer_len(answer) > 0 &&
                   stub_buffer_bytes(answer)[0] != '{',
           "a CoreIn runs and the CoreOut is a protobuf buffer, not JSON");

        before = stub_throws();
        args[1] = stub_buffer((const uint8_t *)"{", 1);
        call("step", args, 2);
        ok(stub_throws() == before + 1, "JSON is refused on ABI 2 core_step");

        args[1] = beat;
        napi_value again = call("step", args, 2);
        ok(stub_is_buffer(again) && stub_buffer_len(again) > 0,
           "and the core carries on after a refused message");

        args[0] = handle;
        napi_value closed = call("close", args, 1);
        ok(stub_is_undefined(closed), "closing answers nothing");
    }

    if (failures > 0) {
        printf("%d of %d failed\n", failures, checks);
        return 1;
    }
    printf("%d of %d held\n", checks, checks);
    return 0;
}
