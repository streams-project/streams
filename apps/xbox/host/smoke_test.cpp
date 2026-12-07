// Does the skeleton really drive the core? Open (ABI 2 protobuf), step, refuse a broken message,
// close.
#include <cstdio>
#include <fstream>
#include <sstream>
#include <string>

#include "core_host.h"

namespace {

int checks = 0;
int failures = 0;

void ok(bool held, const char *what) {
    checks += 1;
    std::printf("%s %s\n", held ? "ok  " : "FAIL", what);
    if (!held) {
        failures += 1;
    }
}

std::string slurp(const std::string &path) {
    std::ifstream file(path, std::ios::binary);
    std::ostringstream all;
    all << file.rdbuf();
    return all.str();
}

} // namespace

int main(int count, char **args) {
    if (count < 2) {
        std::printf("usage: smoke <contract-proto fixtures folder>\n");
        return 2;
    }
    ok(streams::Core::abi() == CORE_ABI, "the linked core carries the ABI this host was built for");

    const std::string folder = std::string(args[1]) + "/";
    const std::string config = slurp(folder + "CoreConfig.hosted_tv.pb");
    const std::string beat = slurp(folder + "CoreIn.heartbeat_timer.pb");
    ok(!config.empty() && !beat.empty(), "the protobuf fixtures read");

    streams::Core core;
    ok(!core.isOpen(), "a core that was never opened holds no handle");
    ok(core.step(beat).status == streams::Status::BadCall, "a step before open is refused");
    ok(!core.open("not protobuf \xff\xff"), "a protobuf config that does not read gives no handle");
    ok(!core.open("{\"app\":\"xbox\"}"), "JSON config is refused under ABI 2");

    ok(core.open(config), "a CoreConfig opens the core");
    const streams::Stepped first = core.step(beat);
    ok(first.status == streams::Status::Ok, "the first step runs");
    ok(!first.out.empty() && first.out.rfind("{", 0) != 0, "the CoreOut is protobuf, not JSON");

    const streams::Stepped broken = core.step("{");
    ok(broken.status == streams::Status::BadMessage, "JSON is refused on the protobuf boundary");
    ok(broken.out.empty(), "a refused step hands back nothing");

    const streams::Stepped second = core.step(beat);
    ok(second.status == streams::Status::Ok, "the core carries on after a refused message");

    core.close();
    ok(!core.isOpen(), "a closed core holds no handle");

    if (failures > 0) {
        std::printf("%d of %d failed\n", failures, checks);
        return 1;
    }
    std::printf("%d of %d held\n", checks, checks);
    return 0;
}
