// Plain C++20 procedural navigation sound synthesizer for Xbox (zero Windows headers, zero audio
// file downloads).
//
// `Windows::UI::Xaml::ElementSoundPlayer` is XAML-only and unavailable in a pure Direct2D /
// CoreWindow UWP app (https://learn.microsoft.com/en-us/windows/apps/design/style/sound).
// Instead, this module synthesizes short (16-42 ms), quiet, click-free 48 kHz mono 16-bit PCM
// cues for navigation feedback (`Move`, `Choose`, `Back`, `Open`, `Close`). The thin Windows host
// plays these buffers through XAudio2 (`windows/sound_xaudio.*`), suppresses all cues in Watch,
// and stays silent when console UI sounds are off.
#ifndef STREAMS_XBOX_APP_SOUND_H
#define STREAMS_XBOX_APP_SOUND_H

#include <cstdint>
#include <vector>

namespace streams::app {

enum class SoundCue : std::uint8_t {
    None = 0,
    Move,   // focus moved to another item
    Choose, // OK / select activated an item
    Back,   // stepped back a level
    Open,   // opened an overlay, menu, or panel
    Close,  // closed an overlay, menu, or panel
};

inline constexpr std::uint32_t kSoundSampleRate = 48000;

struct PcmClip {
    std::uint32_t sample_rate = kSoundSampleRate;
    std::vector<std::int16_t> samples;
};

// Generates a quiet, click-free 48 kHz mono 16-bit PCM clip for `cue` (empty for `SoundCue::None`).
PcmClip synthesizeCue(SoundCue cue);

} // namespace streams::app

#endif // STREAMS_XBOX_APP_SOUND_H
