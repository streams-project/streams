/* ABI 2 Node-API bridge tests against a recording core (`fake_core.c`). */
#include <stdint.h>
#include <stdio.h>
#include <string.h>

#include "fake_core.h"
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

static void begin(void) {
    stub_reset();
    fake_core_reset();
    stub_start();
}

static int settled(void) {
    const struct FakeCore *core = fake_core();
    return core->outstanding == 0 && core->allocs == core->frees && core->freed_wrong_size == 0 &&
           core->freed_unknown == 0;
}

int main(void) {
    ok(stub_module() != NULL,
       "the module registers itself when the library loads, with no call from the runtime");
    if (stub_module() != NULL) {
        ok(stub_module()->nm_version == 1 && stub_module()->nm_flags == 0,
           "at module version 1 and no flags");
        ok(stub_module()->nm_modname != NULL && strcmp(stub_module()->nm_modname, "streamscore") == 0,
           "under the name the ArkTS side imports");
        ok(stub_module()->nm_register_func != NULL && stub_module()->nm_priv == NULL,
           "with a register function and nothing else");
    }

    begin();
    ok(stub_started(), "registering hands the exports object back");
    ok(stub_methods() == 4, "and defines four ABI 2 functions on it");
    ok(stub_method("abi") != NULL && stub_method("open") != NULL && stub_method("step") != NULL &&
               stub_method("close") != NULL,
       "named abi, open, step and close, and nothing else is on the boundary");

    /* abi */
    {
        begin();
        napi_value answer = stub_call(stub_method("abi"), NULL, 0);
        ok(stub_is_number(answer) && stub_number_of(answer) == CORE_ABI,
           "abi answers the number the core was built with");
        ok(stub_throws() == 0, "and throws nothing");
    }

    /* open */
    {
        begin();
        napi_value answer = stub_call(stub_method("open"), NULL, 0);
        ok(stub_throws() == 1 && strcmp(stub_thrown(), "open takes one config") == 0,
           "open with no config refuses");
        ok(!stub_is_number(answer) && fake_core()->opens == 0, "and never opens the core");
    }
    {
        begin();
        napi_value args[1];
        args[0] = stub_say("a string is not a buffer");
        stub_call(stub_method("open"), args, 1);
        ok(stub_throws() == 1 && fake_core()->opens == 0,
           "open refuses a string, and never reaches the core");
    }
    {
        static const uint8_t config[] = {0x0a, 0xff, 0x00, 0xfe, 0x80, 0x01};
        begin();
        napi_value args[1];
        args[0] = stub_buffer(config, sizeof(config));
        napi_value handle = stub_call(stub_method("open"), args, 1);
        const struct FakeCore *core = fake_core();
        ok(stub_is_number(handle) &&
                   (CoreHandle *)(intptr_t)stub_number_of(handle) == fake_core_handle() &&
                   core->opens == 1,
           "open hands the ArrayBuffer to core_open and answers the handle");
        ok(core->config_len == sizeof(config) && memcmp(core->config, config, sizeof(config)) == 0,
           "with every byte of the config, including zero and non-UTF-8 bytes");
        ok(settled() && stub_throws() == 0, "and takes nothing from the core's allocator");
    }
    {
        begin();
        fake_core()->refuse_open = 1;
        napi_value args[1];
        args[0] = stub_buffer((const uint8_t *)"\x0a\x00", 2);
        napi_value answer = stub_call(stub_method("open"), args, 1);
        ok(stub_is_number(answer) && stub_number_of(answer) == 0 && stub_throws() == 0 && settled(),
           "a core that refuses to open answers 0 without throwing");
    }

    /* step */
    {
        begin();
        napi_value args[1];
        args[0] = stub_number(1);
        stub_call(stub_method("step"), args, 1);
        ok(stub_throws() == 1 && fake_core()->steps == 0, "step with no message throws");
    }
    {
        begin();
        napi_value args[2];
        args[0] = stub_number(77);
        args[1] = stub_say("a string is not a buffer");
        stub_call(stub_method("step"), args, 2);
        ok(stub_throws() == 1 && fake_core()->steps == 0,
           "step refuses a string and never reaches the core");
    }
    {
        static const uint8_t in[] = {0x12, 0x00, 0xc3, 0x28, 0xff};
        static const uint8_t out[] = {0xff, 0x00, 0x7f, 0x80, 0xfe, 0x00};
        begin();
        fake_core_answers((const char *)out, sizeof(out));
        napi_value args[2];
        args[0] = stub_number((int64_t)(intptr_t)fake_core_handle());
        args[1] = stub_buffer(in, sizeof(in));
        napi_value answer = stub_call(stub_method("step"), args, 2);
        const struct FakeCore *core = fake_core();
        ok(core->steps == 1 && core->stepped == fake_core_handle() &&
                   core->given_len == sizeof(in) && memcmp(core->given, in, sizeof(in)) == 0,
           "step hands the core the handle and every byte of the message");
        ok(stub_is_buffer(answer) && stub_buffer_len(answer) == sizeof(out) &&
                   memcmp(stub_buffer_bytes(answer), out, sizeof(out)) == 0,
           "and answers the core's bytes as an ArrayBuffer, byte for byte");
        ok(settled() && stub_throws() == 0, "and gives the core's block back by its own size");
    }
    {
        begin();
        fake_core_answers("", 0);
        napi_value args[2];
        args[0] = stub_number(77);
        args[1] = stub_buffer((const uint8_t *)"", 0);
        napi_value answer = stub_call(stub_method("step"), args, 2);
        ok(stub_is_buffer(answer) && stub_buffer_len(answer) == 0 && settled(),
           "an empty message and an empty answer cross as empty buffers");
    }
    {
        begin();
        fake_core()->status = CORE_BAD_MESSAGE;
        napi_value args[2];
        args[0] = stub_number(77);
        args[1] = stub_buffer((const uint8_t *)"x", 1);
        napi_value answer = stub_call(stub_method("step"), args, 2);
        ok(stub_throws() == 1 && !stub_is_buffer(answer) && settled(),
           "a step the core refuses is thrown, not answered");
    }
    {
        begin();
        fake_core()->status = CORE_PANICKED;
        napi_value args[2];
        args[0] = stub_number(77);
        args[1] = stub_buffer((const uint8_t *)"x", 1);
        napi_value answer = stub_call(stub_method("step"), args, 2);
        ok(stub_throws() == 1 && !stub_is_buffer(answer) && settled(),
           "a core that panicked is thrown as well");
    }

    /* close */
    {
        begin();
        stub_call(stub_method("close"), NULL, 0);
        ok(stub_throws() == 1 && fake_core()->closes == 0, "close with no handle throws");
    }
    {
        begin();
        napi_value args[1];
        args[0] = stub_number((int64_t)(intptr_t)fake_core_handle());
        napi_value answer = stub_call(stub_method("close"), args, 1);
        ok(fake_core()->closes == 1 && fake_core()->closed == fake_core_handle() &&
                   stub_is_undefined(answer) && stub_throws() == 0,
           "a handle closes the core it came from");
    }
    {
        begin();
        const int64_t high = (int64_t)0x00007ffeefbff000;
        napi_value args[1];
        args[0] = stub_number(high);
        stub_call(stub_method("close"), args, 1);
        ok((int64_t)(intptr_t)fake_core()->closed == high,
           "a handle at a high address crosses both ways without losing a bit");
    }
    {
        begin();
        napi_value args[1];
        args[0] = stub_number(0);
        stub_call(stub_method("close"), args, 1);
        ok(fake_core()->closes == 1 && fake_core()->closed == NULL,
           "and a handle of 0 reaches the core as a null pointer");
    }

    if (failures > 0) {
        printf("%d of %d failed\n", failures, checks);
        return 1;
    }
    printf("%d of %d held\n", checks, checks);
    return 0;
}
