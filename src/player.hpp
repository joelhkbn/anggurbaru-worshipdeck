#pragma once
#include <windows.h>
#include <memory>
#include <string>

namespace abw {
class Player {
public:
    Player();
    ~Player();
    // Looping backgrounds are silent. Foreground media plays once with audio.
    void play(const std::wstring& path, bool loop, std::shared_ptr<const void> ownedPng = {});
    // Decode a still or the first video frame and release the decoder.
    void preview(const std::wstring& path, std::shared_ptr<const void> ownedPng = {});
    void pause(bool paused);
    void stop();
    void draw(HDC target, RECT area);
    // Ready means this request produced a frame or began audio output.
    bool ready() const;
    // Foreground playback reached EOF (or a still has loaded). The frame stays available.
    bool finished() const;
    HRESULT error() const;
private:
    struct Impl;
    std::unique_ptr<Impl> state;
};
}
