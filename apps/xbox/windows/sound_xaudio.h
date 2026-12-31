// XAudio2 playback for procedurally synthesized Xbox UI navigation sounds.
//
// Why XAudio2 instead of `ElementSoundPlayer`:
// `Windows::UI::Xaml::ElementSoundPlayer` is XAML-only and unavailable in a CoreWindow / Direct2D
// UWP app (https://learn.microsoft.com/en-us/windows/apps/design/style/sound).
// XAudio2 is part of the UWP Windows SDK (`xaudio2.lib`), supports zero-latency PCM buffer
// playback, and suspends/resumes cleanly with the console audio engine:
// https://learn.microsoft.com/en-us/windows/win32/xaudio2/xaudio2-introduction
//
// NOTE: Written against Microsoft's UWP XAudio2 docs. Not compiled on macOS.
#ifndef STREAMS_XBOX_WINDOWS_SOUND_XAUDIO_H
#define STREAMS_XBOX_WINDOWS_SOUND_XAUDIO_H

#include <array>
#include <cstddef>

#include <wrl/client.h>
#include <xaudio2.h>

#include "../app/sound.h"

namespace streams::xbox {

class SoundPlayer {
public:
    SoundPlayer() = default;
    ~SoundPlayer() { shutdown(); }

    SoundPlayer(const SoundPlayer &) = delete;
    SoundPlayer &operator=(const SoundPlayer &) = delete;

    // Initializes XAudio2, synthesizes the 5 PCM cues in memory (no downloaded audio files), and
    // allocates a small pool of source voices for overlap-free low-latency playback.
    HRESULT initialize();
    void shutdown();

    // Respects console mute / UI-sound preference.
    void setEnabled(bool enabled) { enabled_ = enabled; }
    bool enabled() const { return enabled_; }

    void play(streams::app::SoundCue cue);
    void onSuspend();
    void onResume();

private:
    static constexpr std::size_t kCueCount = 5;  // Move, Choose, Back, Open, Close
    static constexpr std::size_t kVoicePool = 4; // allows rapid D-pad repeats to overlap smoothly

    Microsoft::WRL::ComPtr<IXAudio2> engine_;
    IXAudio2MasteringVoice *master_ = nullptr;
    std::array<IXAudio2SourceVoice *, kVoicePool> voices_{};
    std::array<streams::app::PcmClip, kCueCount> clips_{};
    std::size_t next_voice_ = 0;
    bool initialized_ = false;
    bool enabled_ = true;
};

} // namespace streams::xbox

#endif // STREAMS_XBOX_WINDOWS_SOUND_XAUDIO_H
