#pragma once
#include <algorithm>
#include <cstddef>
#include <cstdint>
#include <optional>
#include <string>

namespace abw::transition {
enum class Kind { Cut, Fade };
enum class View { Audience, StageCurrent, StageNext, OperatorLive, Preview };
enum class Mode { Normal, Clear, Black, Logo };
struct Setting { Kind kind=Kind::Cut; std::uint32_t duration_ms=0; };
struct LiveKey { std::wstring item_id; std::size_t slide=0; };
inline bool operator==(const LiveKey& a,const LiveKey& b) noexcept {
    return a.slide==b.slide&&a.item_id==b.item_id;
}
struct RouteState {
    // Two independent facts read on the UI owner. Authoritative topology
    // latch / pending dominates even if the preview or stale HWND is valid.
    bool audience_explicitly_confirmed=false;
    bool audience_held_or_invalid=false;
    bool stage_valid=false;
};
struct LayerPlan {
    bool draw=false;                 // Never infer a destination from alpha.
    bool hard_black=false;
    bool hard_logo=false;
    bool background=false;
    bool foreground_media=false;
    bool slide_text=false;
    float foreground_alpha=1.f;    // No old frame blended.
    bool request_fast_repaint=false;
};
class Scheduler {
    std::optional<LiveKey> key_;
    std::uint64_t start_=0;
    std::uint32_t ms_=0;
public:
    // Rust parity key is resource ID + slide index, NOT queue occurrence.
    // Remote revisions intentionally use occurrence identity separately.
    void observe(std::optional<LiveKey> key,Setting setting,std::uint64_t monotonic_ms) {
        if(key_==key) return;
        key_=std::move(key);
        start_=monotonic_ms;
        ms_=key_&&setting.kind==Kind::Fade ? std::min(5000u,setting.duration_ms) : 0;
    }
    float alpha(std::uint64_t monotonic_ms) const noexcept {
        if(!ms_)return 1.f;
        if(monotonic_ms<=start_)return 0.f;
        const auto diff=monotonic_ms-start_;
        if(diff>=ms_)return 1.f;
        return static_cast<float>(diff)/static_cast<float>(ms_);
    }
    LayerPlan layers(View view,Mode mode,const RouteState& route,std::uint64_t now,
                     bool has_content,bool media,bool text) const noexcept {
        const bool isStage=view==View::StageCurrent||view==View::StageNext;
        if(view==View::Audience&&(!route.audience_explicitly_confirmed||route.audience_held_or_invalid))return {};
        if(isStage&&!route.stage_valid)return {};
        LayerPlan out{};
        out.draw=true;
        // Stage intentionally renders independent of Audience Black/Logo.
        if(isStage||view==View::Preview)mode=Mode::Normal;
        if(mode==Mode::Black){out.hard_black=true;return out;}
        if(mode==Mode::Logo){out.hard_logo=true;return out;}
        out.background=true;
        out.foreground_media=has_content&&media;
        out.slide_text=has_content&&text&&mode==Mode::Normal;
        if(has_content&&view!=View::StageNext&&view!=View::Preview)out.foreground_alpha=alpha(now);
        out.request_fast_repaint=(out.foreground_media||out.slide_text)&&out.foreground_alpha<1.f;
        return out;
    }
};
// New safety gate, stronger than the earlier scratch Remote parity.
// Check both before accepting/advertising and again on owner before dequeue.
inline bool remote_navigation_allowed(const RouteState& route,bool owner_controls,
                                      bool has_live,Mode mode) noexcept {
    return owner_controls&&has_live&&mode==Mode::Normal&&!route.audience_held_or_invalid;
}
}

