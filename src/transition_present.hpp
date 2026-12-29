#pragma once
#include "transition_dib.hpp"

namespace abw::transition {
// UI-owned and reused serially for Audience or operator Live. Does not hold
// Stage surfaces, a HWND, or any route. All layers are overwritten every use.
class PublicTextFade {
    MemoryDib underlay_,mask_,white_,completed_;
public:
    template<class DrawUnderlay,class DrawGlyphMask,class SafeRoute>
    bool draw(HDC target,const RECT& area,float alpha,DrawUnderlay&& underlay,
              DrawGlyphMask&& glyph,SafeRoute&& safe) {
        if(!safe()){
            FillRect(target,&area,static_cast<HBRUSH>(GetStockObject(BLACK_BRUSH)));
            return true;
        }
        const auto w=area.right-area.left,h=area.bottom-area.top;
        // Four reused buffers, no more than ~32 MiB at 1080p.
        if(w<=0||h<=0||w>1920||h>1080||
           !underlay_.make(w,h)||!mask_.make(w,h)||!white_.make(w,h)||!completed_.make(w,h))
            return false;
        const RECT local{0,0,w,h};
        // Fill through GDI because the caller's frame routines draw via GDI.
        const auto blackBrush=static_cast<HBRUSH>(GetStockObject(BLACK_BRUSH));
        FillRect(underlay_.dc(),&local,blackBrush);
        FillRect(mask_.dc(),&local,blackBrush);
        FillRect(white_.dc(),&local,static_cast<HBRUSH>(GetStockObject(WHITE_BRUSH)));
        underlay(underlay_.dc(),local);
        glyph(mask_.dc(),local); // grayscale coverage, never ClearType
        const PublicLayers layers{&underlay_,{},{&white_,&mask_},{}};
        const auto result=compose_public(completed_,layers,{},alpha);
        // Recheck after all CPU/GDI work, with no intervening window callbacks.
        if(!safe()||!result.ready||!result.content_valid||
           !BitBlt(target,area.left,area.top,w,h,completed_.dc(),0,0,SRCCOPY))
            FillRect(target,&area,blackBrush);
        return true;
    }
};
}

