// XAudio2 playback for procedurally synthesized Xbox UI navigation sounds.
#include "sound_xaudio.h"

#include <cstring>

namespace streams::xbox {

HRESULT SoundPlayer::initialize() {
    if (initialized_) return S_OK;

    HRESULT hr = XAudio2Create(&engine_, 0, XAUDIO2_DEFAULT_PROCESSOR);
    if (FAILED(hr)) return hr;

    hr = engine_->CreateMasteringVoice(&master_);
    if (FAILED(hr)) {
        shutdown();
        return hr;
    }

    clips_[0] = streams::app::synthesizeCue(streams::app::SoundCue::Move);
    clips_[1] = streams::app::synthesizeCue(streams::app::SoundCue::Choose);
    clips_[2] = streams::app::synthesizeCue(streams::app::SoundCue::Back);
    clips_[3] = streams::app::synthesizeCue(streams::app::SoundCue::Open);
    clips_[4] = streams::app::synthesizeCue(streams::app::SoundCue::Close);

    WAVEFORMATEX wfx{};
    wfx.wFormatTag = WAVE_FORMAT_PCM;
    wfx.nChannels = 1;
    wfx.nSamplesPerSec = streams::app::kSoundSampleRate;
    wfx.wBitsPerSample = 16;
    wfx.nBlockAlign = static_cast<WORD>(wfx.nChannels * (wfx.wBitsPerSample / 8));
    wfx.nAvgBytesPerSec = wfx.nSamplesPerSec * wfx.nBlockAlign;

    for (std::size_t i = 0; i < kVoicePool; ++i) {
        hr = engine_->CreateSourceVoice(&voices_[i], &wfx);
        if (FAILED(hr)) {
            shutdown();
            return hr;
        }
    }

    initialized_ = true;
    return S_OK;
}

void SoundPlayer::shutdown() {
    for (auto *&v : voices_) {
        if (v) {
            v->Stop();
            v->FlushSourceBuffers();
            v->DestroyVoice();
            v = nullptr;
        }
    }
    if (master_) {
        master_->DestroyVoice();
        master_ = nullptr;
    }
    engine_.Reset();
    initialized_ = false;
}

void SoundPlayer::play(streams::app::SoundCue cue) {
    if (!initialized_ || !enabled_ || cue == streams::app::SoundCue::None) return;
    const std::size_t idx = static_cast<std::size_t>(cue) - 1;
    if (idx >= kCueCount) return;

    const auto &clip = clips_[idx];
    if (clip.samples.empty()) return;

    IXAudio2SourceVoice *voice = voices_[next_voice_];
    next_voice_ = (next_voice_ + 1) % kVoicePool;
    if (!voice) return;

    voice->Stop();
    voice->FlushSourceBuffers();

    XAUDIO2_BUFFER buf{};
    buf.AudioBytes = static_cast<UINT32>(clip.samples.size() * sizeof(std::int16_t));
    buf.pAudioData = reinterpret_cast<const BYTE *>(clip.samples.data());
    buf.Flags = XAUDIO2_END_OF_STREAM;
    if (SUCCEEDED(voice->SubmitSourceBuffer(&buf))) {
        voice->Start();
    }
}

void SoundPlayer::onSuspend() {
    if (engine_) engine_->StopEngine();
}

void SoundPlayer::onResume() {
    if (engine_) (void)engine_->StartEngine();
}

} // namespace streams::xbox
