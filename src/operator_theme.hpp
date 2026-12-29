#pragma once
#include <windows.h>
#include <algorithm>

namespace abw::operator_theme {
constexpr COLORREF rgb(unsigned hex) {
    return RGB((hex>>16)&255, (hex>>8)&255, hex&255);
}
// Historical Rust screenshot uses amber for Go Live. Light workspace uses Anggur
// accent for tabs and brand; the primary on-air action intentionally stays amber.
struct Theme {
    COLORREF bg{rgb(0xEBEDF1)}, panel{rgb(0xF7F8FA)}, panelAlt{rgb(0xEFF2F6)}, raised{rgb(0xE2E7EE)};
    COLORREF border{rgb(0xA9A4B5)}, softBorder{rgb(0xDBE0E7)};
    COLORREF text{rgb(0x1A2230)}, muted{rgb(0x546172)}, faint{rgb(0x6E7988)};
    COLORREF accent{rgb(0x884198)}, accentSoft{rgb(0xD6C6E3)};
    COLORREF preview{rgb(0x1F64CF)}, live{rgb(0xC52F43)}, ready{rgb(0x1F885E)};
    COLORREF warning{rgb(0x9A6700)}, danger{rgb(0xB7212C)}, canvas{rgb(0xCFD5DE)};
    COLORREF selection{rgb(0xE8DDF0)}, chromeFrom{rgb(0xF6F2FA)}, chromeTo{rgb(0xF8F2F6)};
    COLORREF goLive{rgb(0xF0A53C)}, onGoLive{rgb(0x1A2230)};
    bool highContrast{};
};
inline Theme systemTheme() {
    HIGHCONTRASTW hc{sizeof(HIGHCONTRASTW),0,nullptr};
    Theme t;
    if(!SystemParametersInfoW(SPI_GETHIGHCONTRAST,sizeof(hc),&hc,0) || !(hc.dwFlags&HCF_HIGHCONTRASTON))return t;
    t.highContrast=true;
    t.bg=t.panel=t.panelAlt=t.raised=t.chromeFrom=t.chromeTo=t.canvas=GetSysColor(COLOR_WINDOW);
    t.border=t.softBorder=t.text=t.preview=t.live=t.ready=t.warning=t.danger=t.accent=GetSysColor(COLOR_WINDOWTEXT);
    t.muted=t.faint=GetSysColor(COLOR_GRAYTEXT);
    t.selection=t.accentSoft=t.goLive=GetSysColor(COLOR_HIGHLIGHT);
    t.onGoLive=GetSysColor(COLOR_HIGHLIGHTTEXT);
    return t;
}
constexpr int px(int dip,UINT dpi) {return dip<=0?0:static_cast<int>((static_cast<long long>(dip)*(dpi?dpi:96)+48)/96);}
constexpr int pxHalf(int halfDip,UINT dpi) {return halfDip<=0?0:static_cast<int>((static_cast<long long>(halfDip)*(dpi?dpi:96)+96)/192);}
struct Metrics {
    int chrome, status, padding, gapX, gapY, button, radius;
    int leftDefault,leftMin,leftMax, liveMin, liveDefaultMin, liveDefaultMax;
};
constexpr Metrics metrics(UINT dpi) {
    return {px(82,dpi),px(27,dpi),px(10,dpi),px(8,dpi),px(6,dpi),px(26,dpi),px(4,dpi),
            px(290,dpi),px(270,dpi),px(420,dpi),px(300,dpi),px(340,dpi),px(560,dpi)};
}
enum class Type { Heading, Body, Button, Small, Mono };
constexpr int halfSize(Type type) {
    return type==Type::Heading?40:type==Type::Small?23:type==Type::Mono?25:27;
}
inline HFONT font(UINT dpi,Type type=Type::Body,int weight=FW_NORMAL) {
    return CreateFontW(-(std::max)(1,pxHalf(halfSize(type),dpi)),0,0,0,weight,FALSE,FALSE,FALSE,DEFAULT_CHARSET,
                       OUT_DEFAULT_PRECIS,CLIP_DEFAULT_PRECIS,CLEARTYPE_QUALITY,DEFAULT_PITCH | FF_DONTCARE,
                       type==Type::Mono?L"Consolas":L"Segoe UI");
}
inline HFONT font(UINT dpi,int size,int weight=FW_NORMAL) {
    return CreateFontW(-(std::max)(1,px(size,dpi)),0,0,0,weight,FALSE,FALSE,FALSE,DEFAULT_CHARSET,
                       OUT_DEFAULT_PRECIS,CLIP_DEFAULT_PRECIS,CLEARTYPE_QUALITY,DEFAULT_PITCH | FF_DONTCARE,L"Segoe UI");
}
inline bool valid(const RECT& r) {return r.right>r.left && r.bottom>r.top;}
inline void fill(HDC dc,const RECT& r,COLORREF color) {
    if(!valid(r))return;
    const auto old=SetDCBrushColor(dc,color);
    FillRect(dc,&r,static_cast<HBRUSH>(GetStockObject(DC_BRUSH)));
    SetDCBrushColor(dc,old);
}
inline void border(HDC dc,const RECT& r,COLORREF color) {
    if(!valid(r))return;
    const auto old=SetDCBrushColor(dc,color);
    FrameRect(dc,&r,static_cast<HBRUSH>(GetStockObject(DC_BRUSH)));
    SetDCBrushColor(dc,old);
}
inline void paintPanel(HDC dc,RECT r,const Theme& t,bool alternate=false) {
    fill(dc,r,alternate?t.panelAlt:t.panel);
    border(dc,r,t.softBorder);
}
inline void paintChrome(HDC dc,RECT r,const Theme& t,UINT /*dpi*/) {
    if(!valid(r))return;
    if(!t.highContrast) {
        const auto v=[](LONG x,LONG y,COLORREF rgb) {
            return TRIVERTEX{x,y,static_cast<COLOR16>(GetRValue(rgb)<<8),static_cast<COLOR16>(GetGValue(rgb)<<8),
                             static_cast<COLOR16>(GetBValue(rgb)<<8),0};
        };
        TRIVERTEX vertices[]{v(r.left,r.top,t.chromeFrom),v(r.right,r.bottom,t.chromeTo)};
        GRADIENT_RECT mesh{0,1};
        if(!GradientFill(dc,vertices,2,&mesh,1,GRADIENT_FILL_RECT_H))fill(dc,r,t.chromeFrom);
    }else fill(dc,r,t.chromeFrom);
    const RECT bottom{r.left,r.bottom-1,r.right,r.bottom};
    fill(dc,bottom,t.softBorder);
}
struct ButtonState {
    bool primary{}, selected{}, pressed{}, hot{}, disabled{}, focused{};
};
struct ButtonColors {COLORREF bg,text,border;};
constexpr ButtonColors buttonColors(const Theme& t,ButtonState s) {
    if(s.disabled)return {t.panelAlt,t.muted,t.softBorder};
    if(s.primary)return {t.highContrast?t.goLive:s.pressed?rgb(0xDC8E29):s.hot?rgb(0xF7B654):t.goLive,
                         t.onGoLive,t.highContrast?t.text:rgb(0xA05E15)};
    if(s.selected)return {t.selection,t.highContrast?t.onGoLive:t.text,t.accent};
    return {s.pressed?t.raised:s.hot?t.panelAlt:t.panel,t.text,t.border};
}
inline void paintButton(HDC dc,RECT r,const Theme& t,ButtonState s,UINT dpi) {
    if(!valid(r))return;
    const auto c=buttonColors(t,s);
    const auto saved=SaveDC(dc);
    if(saved) {
        SelectObject(dc,GetStockObject(DC_BRUSH)); SelectObject(dc,GetStockObject(DC_PEN));
        SetDCBrushColor(dc,c.bg); SetDCPenColor(dc,c.border);
        const int d=(std::max)(2,px(8,dpi));
        RoundRect(dc,r.left,r.top,r.right,r.bottom,d,d);
        RestoreDC(dc,saved);
    } else {fill(dc,r,c.bg);border(dc,r,c.border);}
    if(s.focused && r.right-r.left>10 && r.bottom-r.top>10) {
        InflateRect(&r,-(std::max)(1,px(3,dpi)),-(std::max)(1,px(3,dpi)));
        DrawFocusRect(dc,&r);
    }
}
} // namespace abw::operator_theme
