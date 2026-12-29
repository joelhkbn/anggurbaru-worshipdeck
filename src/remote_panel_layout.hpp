#pragma once
#include <algorithm>

namespace abw::remote {
struct PanelRect { int x=0,y=0,w=0,h=0; };
struct PanelLayout {
    PanelRect heading, hint, list, certify, actions, monitor, oper, navigation, preview_selection;
    int content_height=0;
    bool scroll=false;
};
// Pixel grid for native control hosts. Heights grow for wrapped Indonesian text;
// pair QR cards only when both have at least 200 DIP of usable width. Dialog
// host provides scrolling at the returned content height, not clipped controls.
inline PanelLayout remote_panel_layout(int width,int height,unsigned dpi,bool active,bool show_preview_selection=false) noexcept {
    dpi=std::min(384u,std::max(96u,dpi));
    const auto p=[dpi](int n) { return (n*static_cast<int>(dpi)+48)/96; };
    PanelLayout g;
    const auto pad=p(20), gap=p(12), row=p(44);
    const auto w=std::max(0,std::max(0,width)-2*pad);
    const auto stacked=w<2*p(200)+gap;
    int y=pad;
    const auto slot=[&](int h) { const PanelRect r{pad,y,w,h}; y+=h+gap; return r; };
    g.heading=slot(p(32));
    g.hint=slot(p(stacked?78:52));
    if (!active) {
        g.list=slot(p(stacked?184:144));
        g.certify=slot(p(stacked?64:44));
        g.actions=slot(row);
    } else {
        if (stacked) {
            g.monitor=slot(p(100)); g.oper=slot(p(100));
        } else {
            const auto cards=slot(p(116));
            const auto left=(w-gap)/2;
            g.monitor={pad,cards.y,left,cards.h};
            g.oper={pad+left+gap,cards.y,w-gap-left,cards.h};
        }
        g.navigation=slot(p(stacked?64:44));
        if(show_preview_selection) g.preview_selection=slot(p(stacked?64:44));
        g.actions=slot(row);
    }
    g.content_height=y-gap+pad;
    g.scroll=g.content_height>height;
    return g;
}
}

