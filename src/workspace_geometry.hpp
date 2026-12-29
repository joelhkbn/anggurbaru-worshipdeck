#pragma once
#include <algorithm>
#include <cstdlib>

namespace abw::layout {
struct Rect { int x=0,y=0,w=0,h=0; };
constexpr int right(Rect r){return r.x+r.w;}
constexpr int bottom(Rect r){return r.y+r.h;}
constexpr int scale(int dip,unsigned dpi) {
    return static_cast<int>((static_cast<long long>(dip)*dpi+48)/96);
}
constexpr int minWidth(unsigned dpi){return scale(760,dpi);}
constexpr int minHeight(unsigned dpi){return scale(480,dpi);}
inline Rect fit16x9(Rect r){
    if(r.w<=0||r.h<=0)return {};
    const int w=static_cast<int>(std::min<long long>(r.w,static_cast<long long>(r.h)*16/9));
    const int h=static_cast<int>(std::min<long long>(r.h,static_cast<long long>(r.w)*9/16));
    return {r.x+(r.w-w)/2,r.y+(r.h-h)/2,w,h};
}
struct Geometry {
    bool supported=false;
    Rect client,toolbar,workspace,status;
    Rect left,preview,live;
    Rect schedule,scheduleHeader,scheduleRows,leftSplitter;
    Rect library,libraryTabs,libraryActions,libraryRows,librarySearch;
    Rect previewHeader,previewRows,previewCanvasSlot,previewCanvas;
    Rect liveTop,liveHeader,liveCanvasSlot,liveCanvas,transport,segments,notes;
    Rect media,mediaTabs,mediaSearch,mediaRows;
};
inline Geometry calculate(int width,int height,unsigned dpi=96,int leftSplitAdjustmentDip=0){
    Geometry g{};
    if(dpi<48||dpi>768||width<minWidth(dpi)||height<minHeight(dpi))return g;
    g.supported=true;
    g.client={0,0,width,height};
    const auto px=[dpi](int units){return scale(units,dpi);};
    const int margin=px(5), gap=px(6), pad=px(7);
    g.toolbar={0,0,width,px(46)};
    g.status={0,height-px(29),width,px(29)};
    g.workspace={margin,bottom(g.toolbar)+margin,width-2*margin,
                 g.status.y-bottom(g.toolbar)-2*margin};
    const int columns=g.workspace.w-2*gap;
    // Classic operator workspace: three stable columns, keeping Preview slightly wider.
    const int l=columns*33/100;
    const int liveWidth=(columns-l)/2;
    const int p=columns-l-liveWidth;
    g.left={g.workspace.x,g.workspace.y,l,g.workspace.h};
    g.preview={right(g.left)+gap,g.workspace.y,p,g.workspace.h};
    g.live={right(g.preview)+gap,g.workspace.y,columns-l-p,g.workspace.h};
    const auto inner=[pad](Rect r){return Rect{r.x+pad,r.y+pad,r.w-2*pad,r.h-2*pad};};
    const auto left=inner(g.left);
    const int available=left.h-gap;
    const int bias=px(std::min(8192,std::abs(std::clamp(leftSplitAdjustmentDip,-8192,8192))))*(leftSplitAdjustmentDip<0?-1:1);
    const int leftTop=std::clamp(available*37/100+bias,
                                 px(128),available-px(166));
    g.schedule={left.x,left.y,left.w,leftTop};
    g.leftSplitter={left.x,bottom(g.schedule),left.w,gap}; g.library={left.x,bottom(g.leftSplitter),left.w,left.h-leftTop-gap};
    g.scheduleHeader={g.schedule.x,g.schedule.y,g.schedule.w,px(28)};
    g.scheduleRows={g.schedule.x,bottom(g.scheduleHeader),g.schedule.w,g.schedule.h-g.scheduleHeader.h};
    g.libraryTabs={g.library.x,g.library.y,g.library.w,px(30)};
    g.libraryActions={g.library.x,bottom(g.libraryTabs),g.library.w,px(27)};
    g.librarySearch={g.library.x,bottom(g.library)-px(30),g.library.w,px(30)};
    g.libraryRows={g.library.x,bottom(g.libraryActions),g.library.w,g.librarySearch.y-bottom(g.libraryActions)};
    const auto preview=inner(g.preview);
    g.previewHeader={preview.x,preview.y,preview.w,px(46)};
    const int upper=(preview.h-gap)*56/100;
    const int lowerEdge=preview.y+upper+gap;
    g.previewCanvasSlot={preview.x,lowerEdge,preview.w,bottom(preview)-lowerEdge};
    g.previewCanvas=fit16x9(g.previewCanvasSlot);
    g.previewRows={preview.x,bottom(g.previewHeader),preview.w,
                   lowerEdge-bottom(g.previewHeader)-gap};
    const auto live=inner(g.live);
    g.liveTop={live.x,live.y,live.w,upper};
    g.media={live.x,lowerEdge,live.w,bottom(live)-lowerEdge};
    g.liveHeader={live.x,live.y,live.w,px(46)};
    g.transport={live.x,bottom(g.liveHeader),live.w,px(27)};
    const int liveCanvasH=std::min(upper*29/100,px(118));
    g.liveCanvasSlot={live.x,bottom(g.liveTop)-liveCanvasH,live.w,liveCanvasH};
    g.liveCanvas=fit16x9(g.liveCanvasSlot);
    g.notes={live.x,g.liveCanvasSlot.y-px(18),live.w,px(18)};
    g.segments={live.x,bottom(g.transport),live.w,g.notes.y-bottom(g.transport)};
    g.mediaTabs={live.x,g.media.y,live.w,px(30)};
    g.mediaSearch={live.x,bottom(g.mediaTabs),live.w,px(31)};
    g.mediaRows={live.x,bottom(g.mediaSearch),live.w,bottom(g.media)-bottom(g.mediaSearch)};
    return g;
}
}
