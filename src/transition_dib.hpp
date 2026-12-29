#pragma once
#include "transition_schedule.hpp"
#include <windows.h>
#include <utility>

namespace abw::transition {
struct Override {
    Mode mode=Mode::Normal;
    bool paused=false, held=false, stopped=false;
};
class SafeTimeline {
    Scheduler scheduler_;
    std::optional<LiveKey> last_;
    bool aborted_=false;
public:
    // UI-owner only. Black/Clear/Logo, pause, hold and stop abort the active
    // fade rather than allowing an old fade to silently resume on recovery.
    float observe(const std::optional<LiveKey>& key,Setting setting,
                  std::uint64_t now,const Override& state) {
        if(!(key==last_)){
            scheduler_.observe(key,setting,now);
            last_=key; aborted_=false;
        }
        if(!key||state.paused||state.held||state.stopped||state.mode!=Mode::Normal)
            aborted_=true;
        return aborted_?1.f:scheduler_.alpha(now);
    }
};
struct Bgra { unsigned char b=0,g=0,r=0,a=0; };
static_assert(sizeof(Bgra)==4);
class MemoryDib {
    HDC dc_=nullptr;
    HBITMAP bmp_=nullptr;
    HGDIOBJ original_=nullptr;
    Bgra* pixels_=nullptr;
    int w_=0,h_=0;
public:
    MemoryDib()=default;
    MemoryDib(const MemoryDib&)=delete;
    MemoryDib& operator=(const MemoryDib&)=delete;
    ~MemoryDib(){ reset(); }
    void reset() noexcept {
        if(dc_&&original_)SelectObject(dc_,original_);
        if(bmp_)DeleteObject(bmp_);
        if(dc_)DeleteDC(dc_);
        dc_=nullptr; bmp_=nullptr; original_=nullptr; pixels_=nullptr; w_=0; h_=0;
    }
    bool make(int w,int h) noexcept {
        if(pixels_&&w==w_&&h==h_)return true;
        reset();
        // Input bounds before allocation and positive height before negation.
        if(w<=0||h<=0||w>4096||h>2160)return false;
        dc_=CreateCompatibleDC(nullptr);
        if(!dc_)return false;
        BITMAPINFO info{};
        info.bmiHeader.biSize=sizeof(BITMAPINFOHEADER);
        info.bmiHeader.biWidth=w;
        info.bmiHeader.biHeight=-h;
        info.bmiHeader.biPlanes=1;
        info.bmiHeader.biBitCount=32;
        info.bmiHeader.biCompression=BI_RGB;
        void* p=nullptr;
        bmp_=CreateDIBSection(dc_,&info,DIB_RGB_COLORS,&p,nullptr,0);
        if(!bmp_||!p){reset();return false;}
        const auto old=SelectObject(dc_,bmp_);
        if(!old||old==HGDI_ERROR){reset();return false;}
        original_=old;
        pixels_=static_cast<Bgra*>(p); w_=w; h_=h;
        return true;
    }
    int width() const noexcept{return w_;}
    int height() const noexcept{return h_;}
    std::size_t size() const noexcept{return static_cast<std::size_t>(w_)*static_cast<std::size_t>(h_);}
    HDC dc() const noexcept{return dc_;}
    Bgra* pixels() noexcept{return pixels_;}
    const Bgra* pixels() const noexcept{return pixels_;}
};
struct MatteLayer {
    const MemoryDib* rgb=nullptr;
    // Grayscale buffer; blue byte is coverage. GDI's DIB fourth byte is
    // unspecified and not read for coverage. Never use ClearType masks.
    const MemoryDib* coverage=nullptr;
};
struct PublicLayers {
    const MemoryDib* background=nullptr;
    MatteLayer foreground_media, foreground_glyphs, opaque_logo;
};
struct PrivateStageLayers {
    PublicLayers current;
    MatteLayer next, presenter_notes;
};
struct Composed {
    bool ready=false;
    bool animated=false;
    bool content_valid=false;
};
inline unsigned layer_alpha(float v) noexcept {
    // Invalid input fails closed to hidden foreground rather than UB cast.
    if(!(v>=0.f))return 0;
    return v>=1.f?255u:static_cast<unsigned>(v*255.f+.5f);
}
inline bool size_matches(const MemoryDib* candidate,const MemoryDib& target) noexcept {
    return candidate&&candidate!=&target&&candidate->pixels()&&
           candidate->width()==target.width()&&candidate->height()==target.height();
}
inline unsigned char color_over(unsigned dst,unsigned src,unsigned a) noexcept {
    return static_cast<unsigned char>((src*a+dst*(255u-a)+127u)/255u);
}
inline bool valid_matte(const MatteLayer& l,const MemoryDib& target) noexcept {
    return (!l.rgb&&!l.coverage)||(size_matches(l.rgb,target)&&size_matches(l.coverage,target));
}
inline void black(MemoryDib& target) noexcept {
    if(target.pixels())std::fill_n(target.pixels(),target.size(),Bgra{0,0,0,255});
}
inline void matte_into(MemoryDib& dst,const MatteLayer& src,unsigned global) noexcept {
    if(!src.rgb||!global)return;
    for(std::size_t i=0;i<dst.size();++i){
        const auto covered=src.coverage->pixels()[i].b;
        const unsigned a=(covered*global+127u)/255u;
        if(!a)continue;
        const auto& s=src.rgb->pixels()[i];
        auto& d=dst.pixels()[i];
        d={color_over(d.b,s.b,a),color_over(d.g,s.g,a),color_over(d.r,s.r,a),255};
    }
}
// Memory only. Caller must BitBlt this completed front buffer once, after
// rechecking routing epoch and authoritative held latch; no A/B screen reuse.
// Public compositor cannot be supplied a PrivateStageLayers value.
inline Composed compose_public(MemoryDib& dst,const PublicLayers& l,
                               const Override& state,float alpha) noexcept {
    if(!dst.pixels())return {};
    // Complete memory-DC producer commands before CPU accesses bits.
    if(!GdiFlush()){black(dst);return {true,false,false};}
    if(state.held||state.stopped||state.mode==Mode::Black){black(dst);return {true,false,false};}
    if(state.mode==Mode::Logo){
        black(dst);
        if(valid_matte(l.opaque_logo,dst))matte_into(dst,l.opaque_logo,255);
        return {true,false,false}; // opaque black backing, never stale media
    }
    const bool text=state.mode==Mode::Normal;
    if((l.background&&!size_matches(l.background,dst))||
        !valid_matte(l.foreground_media,dst)||(text&&!valid_matte(l.foreground_glyphs,dst))){
        black(dst); return {true,false,false}; // Immediate concealment on allocation/producer mismatch
    }
    if(l.background){
        for(std::size_t n=0;n<dst.size();++n){
            dst.pixels()[n]=l.background->pixels()[n]; dst.pixels()[n].a=255;
        }
    }else black(dst);
    const auto opacity=(!text||state.paused)?255u:layer_alpha(alpha);
    matte_into(dst,l.foreground_media,opacity);
    if(text)matte_into(dst,l.foreground_glyphs,opacity);
    return {true,text&&!state.paused&&opacity<255&&(l.foreground_media.rgb||l.foreground_glyphs.rgb),true};
}
inline Composed compose_stage(MemoryDib& dst,const PrivateStageLayers& stage,
                              bool stage_unsafe,float current_alpha) noexcept {
    if(!dst.pixels())return {};
    if(stage_unsafe||!valid_matte(stage.next,dst)||!valid_matte(stage.presenter_notes,dst)){
        black(dst);return {true,false,false};
    }
    // Owner has already chosen disjoint rectangles for these mats; notes
    // and next never inherit Audience's alpha or get passed to its compositor.
    auto result=compose_public(dst,stage.current,{},current_alpha);
    if(result.ready&&result.content_valid){
        matte_into(dst,stage.next,255);
        matte_into(dst,stage.presenter_notes,255);
    }
    return result;
}
}

