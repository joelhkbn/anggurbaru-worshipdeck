#pragma once
#include <cstddef>
#include <cstdint>
#include <optional>
#include <memory>
#include <string>
#include <utility>
#include <vector>
#include "slide_section.hpp"

namespace abw {
enum class ItemKind { Unknown, Song, Scripture, Media, Background, Blank, Logo };
inline ItemKind itemKind(const std::wstring& name){
    if(name==L"song")return ItemKind::Song;
    if(name==L"scripture")return ItemKind::Scripture;
    if(name==L"media")return ItemKind::Media;
    if(name==L"background")return ItemKind::Background;
    if(name==L"blank")return ItemKind::Blank;
    if(name==L"logo")return ItemKind::Logo;
    return ItemKind::Unknown;
}
class ScheduleImageLease;
struct Item {
    std::wstring id, title;
    std::vector<std::wstring> slides;
    std::wstring media, background, notes;
    std::uint64_t queueToken=0; // Working-schedule occurrence, never persisted as a resource ID.
    ItemKind kind=ItemKind::Unknown;
    std::wstring editionCode,editionName;
    // Runtime only: queue, preview and pinned/live item copies retain owned PNGs.
    std::shared_ptr<const ScheduleImageLease> imageOwner;
    // Index-aligned with lyrics; sparse/absent means no source section metadata.
    std::vector<SlideSection> slideSections;
    const SlideSection& slideSection(std::size_t index) const noexcept {
        static const SlideSection empty;
        return index<slideSections.size()?slideSections[index]:empty;
    }
};

enum class Mode { Normal, Black, Clear, Logo };

// Snapshot copies isolate Live from edits to Preview. All indices are zero-based.
class Engine {
    std::wstring previewOverride, liveOverride, carried, vj;
    bool standalone = false;

    static bool foregroundObscures(const Item& item) {
        if(item.media.empty())return false;
        const auto dot=item.media.rfind(L'.');
        if(dot==std::wstring::npos)return true;
        auto ext=item.media.substr(dot);
        for(auto& c:ext)if(c>=L'A'&&c<=L'Z')c+=L'a'-L'A';
        return ext!=L".mp3" && ext!=L".wav";
    }
    static std::size_t bounded(const Item& item, std::size_t index) {
        if (item.slides.empty()) return 0;
        return index < item.slides.size() ? index : item.slides.size() - 1;
    }

public:
    std::optional<Item> preview, live;
    std::size_t previewIndex = 0, liveIndex = 0;
    Mode mode = Mode::Normal;
    bool clearOnSlideChange = false;
    bool pending = false;
    std::wstring globalBackground;

    void prepare(Item item) {
        if (!preview || preview->id != item.id || preview->queueToken != item.queueToken) previewOverride.clear();
        preview = std::move(item);
        previewIndex = 0;
    }
    void clearPreview() {
        preview.reset();
        previewIndex=0;
        previewOverride.clear();
    }
    void previewJump(std::size_t index) {
        if (preview) previewIndex = bounded(*preview, index);
    }
    void setPreviewBackground(std::wstring path) {
        if (preview) previewOverride = std::move(path);
    }
    std::wstring previewBackground() const {
        if (!previewOverride.empty()) return previewOverride;
        if (preview && !preview->background.empty()) return preview->background;
        return live && !foregroundObscures(*live) ? background() : globalBackground;
    }
    bool goLive() {
        if (pending || !preview) return false;
        carried = live && !foregroundObscures(*live) ? background() : L"";
        live = preview;
        liveIndex = bounded(*live, previewIndex);
        liveOverride = previewOverride;
        vj.clear();
        standalone = false;
        mode = Mode::Normal;
        return true;
    }
    // Explicit item command, as opposed to a slide step or publishing Preview.
    // Does not borrow Preview's override, and does not change Preview itself.
    bool goLiveItem(Item item) {
        if (pending) return false;
        auto inherited=live && !foregroundObscures(*live) ? background() : L"";
        live=std::move(item);
        carried=std::move(inherited);
        liveIndex=0;
        liveOverride.clear();
        vj.clear();
        standalone=false;
        mode=Mode::Normal;
        return true;
    }
    void stop() {
        live.reset();
        liveIndex = 0;
        mode = Mode::Normal;
        standalone = false;
        vj.clear();
        liveOverride.clear();
        carried.clear();
    }
    void jump(std::size_t index) {
        if (!live) return;
        const auto target = bounded(*live, index);
        if (target == liveIndex) return;
        liveIndex = target;
        if (clearOnSlideChange && mode == Mode::Clear) mode = Mode::Normal;
    }
    void next() { jump(liveIndex + 1); }
    void previous() { if (liveIndex) jump(liveIndex - 1); }
    void toggle(Mode requested) {
        if (live) mode = mode == requested ? Mode::Normal : requested;
    }
    bool paused() const { return mode == Mode::Black || mode == Mode::Logo; }
    std::wstring text() const {
        if (!live || mode != Mode::Normal || liveIndex >= live->slides.size()) return {};
        return live->slides[liveIndex];
    }
    std::wstring background() const {
        if (!vj.empty()) return vj;
        if (!liveOverride.empty()) return liveOverride;
        if (live && !live->background.empty()) return live->background;
        return carried.empty() ? globalBackground : carried;
    }
    void setVj(std::wstring path) {
        if (pending || path.empty()) return;
        if (!live) {
            live.emplace();
            live->id = L"__resource_background__";
            live->title = L"Latar Live Mandiri";
            standalone = true;
        }
        vj = std::move(path);
    }
    void resetVj() {
        if (pending) return;
        if (standalone) stop();
        else vj.clear();
    }
    void disconnect() { pending = true; }
    // Caller checks that the selected monitor still exists before confirmation.
    bool recover(bool isOperator, bool isStage, bool primary, bool primaryAck) {
        if (!pending || isOperator || isStage || (primary && !primaryAck)) return false;
        pending = false;
        return true;
    }
};
}
