// Falsifiable tests for procedural Xbox navigation sounds (`apps/xbox/app/sound.*`).
#include <cmath>
#include <cstdio>
#include <cstdlib>

#include "sound.h"

namespace {

int g_checks = 0;
int g_failures = 0;

void ok(bool held, const char *what) {
    g_checks += 1;
    if (!held) {
        g_failures += 1;
        std::printf("FAIL %s\n", what);
    } else {
        std::printf("ok   %s\n", what);
    }
}

} // namespace

int main() {
    using namespace streams::app;

    const PcmClip none = synthesizeCue(SoundCue::None);
    ok(none.samples.empty(), "SoundCue::None produces empty PCM");

    const SoundCue cues[] = {SoundCue::Move, SoundCue::Choose, SoundCue::Back, SoundCue::Open,
                             SoundCue::Close};
    const char *names[] = {"Move", "Choose", "Back", "Open", "Close"};
    PcmClip clips[5];

    for (int i = 0; i < 5; ++i) {
        clips[i] = synthesizeCue(cues[i]);
        const auto &s = clips[i].samples;
        const double dur_ms =
            1000.0 * static_cast<double>(s.size()) / static_cast<double>(clips[i].sample_rate);
        int peak = 0;
        double sum = 0.0;
        for (std::int16_t v : s) {
            const int av = std::abs(static_cast<int>(v));
            if (av > peak) peak = av;
            sum += static_cast<double>(v);
        }
        const double mean = s.empty() ? 0.0 : (sum / static_cast<double>(s.size()));
        const double peak_norm = static_cast<double>(peak) / 32767.0;

        char label[128];
        std::snprintf(label, sizeof(label), "%s duration 12..50 ms (%.1f ms)", names[i], dur_ms);
        ok(dur_ms >= 12.0 && dur_ms <= 50.0, label);

        std::snprintf(label, sizeof(label), "%s quiet peak in [0.05, 0.20] (%.3f)", names[i],
                      peak_norm);
        ok(peak_norm >= 0.05 && peak_norm <= 0.20, label);

        std::snprintf(label, sizeof(label), "%s click-free zero endpoints and low DC (mean %.1f)",
                      names[i], mean);
        ok(!s.empty() && s.front() == 0 && s.back() == 0 && std::abs(mean) < 25.0, label);
    }

    // All 5 cues must be distinct waveforms so Move / Choose / Back / Open / Close are distinguishable.
    bool all_distinct = true;
    for (int i = 0; i < 5; ++i) {
        for (int j = i + 1; j < 5; ++j) {
            if (clips[i].samples == clips[j].samples) all_distinct = false;
        }
    }
    ok(all_distinct, "all five navigation cues produce distinct PCM waveforms");

    if (g_failures > 0) {
        std::printf("%d of %d failed\n", g_failures, g_checks);
        return 1;
    }
    std::printf("%d of %d held\n", g_checks, g_checks);
    return 0;
}
