#include "workspace_geometry.hpp"
#include "layout_geometry.hpp"
#include <array>
#include <utility>
using W=abw::layout::Rect;
constexpr layoutqa::Rect rect(W v){return {v.x,v.y,v.w,v.h};}
constexpr layoutqa::Box box(std::string_view name,W v){return {name,rect(v)};}
bool inspect(int w,int h,unsigned dpi,int bias=0){
    using namespace abw::layout;
    const auto g=calculate(w,h,dpi,bias);
    if(!g.supported){std::cerr<<"unexpected unsupported "<<w<<"x"<<h<<" dpi="<<dpi<<'\n';return false;}
    layoutqa::Check check(w,h,dpi*100/96);
    check.peers(rect(g.client),{box("Toolbar",g.toolbar),box("Workspace",g.workspace),box("Status",g.status)});
    check.peers(rect(g.workspace),{box("Schedule/libraries",g.left),box("Preview",g.preview),box("Live/media",g.live)});
    if(g.left.w<scale(238,dpi)||g.live.w<scale(244,dpi)||g.preview.w<scale(244,dpi)||g.preview.w<g.live.w||g.previewCanvasSlot.y!=g.media.y){std::cerr<<"pane width bounds drift\n";return false;}
    check.peers(rect(g.left),{box("Schedule",g.schedule),box("Grab strip",g.leftSplitter),box("Song/Bible",g.library)});
    check.peers(rect(g.schedule),{box("Schedule heading",g.scheduleHeader),box("Schedule rows",g.scheduleRows)});
    check.peers(rect(g.library),{box("Song/Bible tabs",g.libraryTabs),box("Library actions",g.libraryActions),
        box("Library content",g.libraryRows),box("Library search",g.librarySearch)});
    check.peers(rect(g.preview),{box("Preview header",g.previewHeader),box("Preview list",g.previewRows),
        box("Preview canvas slot",g.previewCanvasSlot)});
    check.canvas(box("Preview canvas",g.previewCanvas),rect(g.previewCanvasSlot));
    check.peers(rect(g.live),{box("Live top",g.liveTop),box("Media/Latar",g.media)});
    check.peers(rect(g.liveTop),{box("Live header",g.liveHeader),box("Live canvas slot",g.liveCanvasSlot),
        box("Transport",g.transport),box("Live segments",g.segments),box("Catatan Live",g.notes)});
    check.canvas(box("Live canvas",g.liveCanvas),rect(g.liveCanvasSlot));
    check.peers(rect(g.media),{box("Media/Latar tabs",g.mediaTabs),box("Media search",g.mediaSearch),
        box("Media content",g.mediaRows)});
    return check.pass();
}
int main(){
    using namespace abw::layout;
    const std::pair<int,int> logical[]={{760,480},{761,481},{760,1170},{1740,480},
        {1024,640},{1183,768},{1366,768},{1440,900},{1920,1080},{1931,1281}};
    int checked=0;
    for(unsigned dpi:{96u,120u,144u}){
        if(calculate(minWidth(dpi)-1,minHeight(dpi),dpi).supported ||
           calculate(minWidth(dpi),minHeight(dpi)-1,dpi).supported)return 2;
                for(int w=760;w<=1920;++w) {
            const auto rail=calculate(scale(w,dpi),scale(580,dpi),dpi);
            if(rail.left.w<scale(238,dpi)||rail.live.w<scale(244,dpi)||rail.preview.w<scale(244,dpi)||rail.previewCanvasSlot.y!=rail.media.y)return 5;
        }
        for(auto [w,h]:logical){
            for(int bias:{-8000,-24,0,24,8000}) { if(!inspect(scale(w,dpi),scale(h,dpi),dpi,bias)) return 3; ++checked; }
        }
        for(int dx=0;dx<=14;++dx)
            for(int dy=0;dy<=14;++dy) {
                if(!inspect(minWidth(dpi)+dx,minHeight(dpi)+dy,dpi))return 4;
                ++checked;
            }
    }
    std::cout<<checked<<" layout geometries passed; below-minimum rejection passed\n";
}
