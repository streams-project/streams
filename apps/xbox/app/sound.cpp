// Procedural 48 kHz mono 16-bit PCM synthesis for Xbox navigation sounds.
#include "sound.h"

#include <algorithm>
#include <cmath>
#include <cstddef>

namespace streams::app {
namespace {

constexpr double kPi = 3.14159265358979323846;
constexpr double kTwoPi = 2.0 * kPi;

// Renders a smooth frequency-gliding tone with fast raised-cosine attack/release so start and end
// samples are strictly zero (click-free) and peak level stays gentle for a living-room TV.
PcmClip renderTone(double duration_ms, double freq_start_hz, double freq_end_hz, double peak_amp,
                   double harmonic_ratio, double harmonic_mix, double decay_rate) {
    PcmClip clip;
    clip.sample_rate = kSoundSampleRate;
    const std::size_t n = static_cast<std::size_t>(
        std::llround(duration_ms * static_cast<double>(kSoundSampleRate) / 1000.0));
    if (n < 4) return clip;
    clip.samples.resize(n, 0);

    const double sr = static_cast<double>(kSoundSampleRate);
    const double attack_s = 0.0025;  // 2.5 ms raised-cosine fade-in
    const double release_s = 0.0050; // 5.0 ms raised-cosine fade-out
    const double total_s = static_cast<double>(n - 1) / sr;

    double phase1 = 0.0;
    double phase2 = 0.0;
    double sum = 0.0;
    std::vector<double> raw(n, 0.0);

    for (std::size_t i = 0; i < n; ++i) {
        const double t = static_cast<double>(i) / sr;
        const double u = (n > 1) ? static_cast<double>(i) / static_cast<double>(n - 1) : 1.0;
        const double freq = freq_start_hz + (freq_end_hz - freq_start_hz) * u;
        phase1 += kTwoPi * freq / sr;
        phase2 += kTwoPi * (freq * harmonic_ratio) / sr;

        double env = std::exp(-decay_rate * u);
        if (t < attack_s) {
            env *= 0.5 * (1.0 - std::cos(kPi * (t / attack_s)));
        }
        const double rem = total_s - t;
        if (rem < release_s) {
            env *= 0.5 * (1.0 - std::cos(kPi * std::max(0.0, rem / release_s)));
        }

        const double wave = (1.0 - harmonic_mix) * std::sin(phase1) +
                            harmonic_mix * std::sin(phase2);
        raw[i] = wave * env;
        sum += raw[i];
    }

    // Remove tiny residual DC offset inside the interior while preserving exact 0 endpoints.
    const double dc = sum / static_cast<double>(n);
    double max_abs = 0.0;
    for (std::size_t i = 1; i + 1 < n; ++i) {
        const double u = static_cast<double>(i) / static_cast<double>(n - 1);
        const double window = std::sin(kPi * u);
        raw[i] -= dc * window;
        max_abs = std::max(max_abs, std::abs(raw[i]));
    }
    raw.front() = 0.0;
    raw.back() = 0.0;

    const double scale = (max_abs > 1e-9) ? (peak_amp * 32767.0 / max_abs) : 0.0;
    for (std::size_t i = 0; i < n; ++i) {
        const double v = std::clamp(raw[i] * scale, -32767.0, 32767.0);
        clip.samples[i] = static_cast<std::int16_t>(std::llround(v));
    }
    clip.samples.front() = 0;
    clip.samples.back() = 0;
    return clip;
}

} // namespace

PcmClip synthesizeCue(SoundCue cue) {
    switch (cue) {
    case SoundCue::None:
        return PcmClip{};
    case SoundCue::Move:
        // Soft, ultra-short living-room focus tick (~16 ms, ~-18 dBFS).
        return renderTone(16.0, 740.0, 620.0, 0.12, 1.5, 0.15, 4.2);
    case SoundCue::Choose:
        // Crisp confirm tap with gentle fifth harmonic (~28 ms, ~-16 dBFS).
        return renderTone(28.0, 560.0, 680.0, 0.16, 1.5, 0.25, 3.2);
    case SoundCue::Back:
        // Subtle descending step-back tone (~32 ms, ~-17 dBFS).
        return renderTone(32.0, 520.0, 360.0, 0.14, 1.25, 0.15, 3.0);
    case SoundCue::Open:
        // Quiet rising panel/overlay chime (~42 ms, ~-17 dBFS).
        return renderTone(42.0, 460.0, 690.0, 0.14, 1.5, 0.22, 2.5);
    case SoundCue::Close:
        // Quiet falling panel/overlay chime (~38 ms, ~-18 dBFS).
        return renderTone(38.0, 640.0, 430.0, 0.13, 1.5, 0.18, 2.8);
    }
    return PcmClip{};
}

} // namespace streams::app
