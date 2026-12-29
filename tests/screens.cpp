#include "screens.hpp"
#include <iostream>
namespace abw { void paintOutput(HDC,RECT,bool){} }
#define CHECK(expr) do {if(!(expr)){std::cerr<<__LINE__<<" "<<#expr;return 1;}}while(false)
int main(){
    using namespace abw;
    using namespace abw::screen_detail;
    TopologyEpoch topology;
    const auto chooserStarted=topology.snapshot();
    CHECK(topology.unchanged(chooserStarted));
    topology.advance(); // Unplug, followed by a replug to the same monitor.
    topology.advance();
    CHECK(!topology.unchanged(chooserStarted));
    CHECK(topology.unchanged(topology.snapshot()));
    const RECT operatorRect{0,0,900,720};
    std::vector<Display> monitors{
        {L"operator",{0,0,1280,720},false},
        {L"projector",{1280,0,2560,720},false},
        {L"stage",{-1280,0,0,720},false},
        {L"primary",{0,720,1280,1440},true}};
    monitors[1].interfaceId=L"monitor-projector";
    monitors[2].interfaceId=L"monitor-stage";
    auto projector=monitors[1];
    auto stage=monitors[2];
    const Display stageAlias{L"other-gdi-name",{-1536,0,0,864},false,L"",L"MONITOR-STAGE"};
    CHECK(reservedStage(stageAlias,&stage));
    CHECK(!reservedStage(stageAlias,nullptr)); // Explicitly released by operator.
    CHECK(!reservedStage(projector,&stage));
    Display unidentified{L"ambiguous-reconnect",{-1536,0,0,864},false};
    CHECK(reservedStage(unidentified,&stage)); // No reliable way to exclude the same hardware.
    const auto resizedStage=std::vector<Display>{monitors[0],projector,stageAlias};
    CHECK(requiresReselect(false,resizedStage,stage,operatorRect,stage.bounds,&projector));
    CHECK(safe(resizedStage,stageAlias,operatorRect,&projector,false)); // Fresh Stage selection allowed.
    CHECK(!safe(resizedStage,stageAlias,operatorRect,&stage,true)); // Never Audience on reserved Stage alias.
    auto sameIdAtAnotherBounds=stageAlias;
    sameIdAtAnotherBounds.key=stage.key;
    CHECK(!safe({stage,sameIdAtAnotherBounds},stage,operatorRect,&projector,true));
    CHECK(!safe({stage,stageAlias},stage,operatorRect,&projector,true));
    const RECT fullOperatorMonitor{0,0,1280,720};
    Display taskbarAlias{L"operator-taskbar-alias",{900,680,1280,720},false};
    CHECK(!safe({taskbarAlias},taskbarAlias,fullOperatorMonitor,nullptr,true));
    CHECK(!requiresReselect(false,monitors,projector,operatorRect,projector.bounds,&stage));
    CHECK(requiresReselect(true,monitors,projector,operatorRect,projector.bounds,&stage));
    CHECK(requiresReselect(false,monitors,projector,operatorRect,operatorRect,&stage));
    Display conflicting{L"different-interface",projector.bounds,false};
    CHECK(!safe(monitors,projector,operatorRect,&conflicting,true));
    monitors.push_back(conflicting);
    CHECK(!safe(monitors,projector,operatorRect,nullptr,true)); // clone/overlap with another physical ID
    monitors.pop_back();
    monitors.push_back(projector);
    CHECK(!safe(monitors,projector,operatorRect,&stage,true));
    monitors.pop_back();
    CHECK(safe(monitors,projector,operatorRect,&stage,false));
    CHECK(!safe(monitors,monitors[0],operatorRect,&stage,true));
    CHECK(!safe(monitors,monitors[2],operatorRect,&stage,true));
    CHECK(!safe(monitors,monitors[3],operatorRect,&stage,false));
    CHECK(safe(monitors,monitors[3],operatorRect,&stage,true));
    monitors[1].bounds.left++;
    CHECK(!safe(monitors,projector,operatorRect,&stage,false));
    monitors.erase(monitors.begin()+1);
    CHECK(!safe(monitors,projector,operatorRect,&stage,true));
    CHECK(!safe({},projector,operatorRect,nullptr,true));
    Engine e;
    e.prepare({L"x",L"A",{L"1",L"2"},L"",L"",L"private"});
    CHECK(e.goLive());
    e.next();
    e.disconnect();
    CHECK(e.liveIndex==1 && e.pending);
    e.prepare({L"y",L"Preview after disconnect",{L"Only Preview"},L"",L"",L"new notes"});
    CHECK(e.preview && e.preview->id==L"y");
    CHECK(!e.goLive() && e.live && e.live->id==L"x" && e.text()==L"2" && e.liveIndex==1);
    CHECK(!e.recover(true,false,false,false));
    CHECK(!e.recover(false,true,false,true));
    CHECK(!e.recover(false,false,true,false));
    CHECK(e.recover(false,false,false,false) && e.liveIndex==1 && e.text()==L"2");
    CHECK(e.preview && e.preview->slides[0]==L"Only Preview");
    // No Win32 messages/windows: simulate the output handler latching loss,
    // then the HWND disappearing before the operator's next refresh.
    AudienceLoss loss;
    loss.note(true);
    loss.apply(e);
    CHECK(!e.pending);
    HWND destroyed=nullptr;
    loss.note(false);
    CHECK(!e.pending && !destroyed);
    loss.apply(e); // Must execute before refresh's no-HWND early return.
    CHECK(e.pending && e.liveIndex==1 && !e.goLive() && e.text()==L"2");
    CHECK(e.recover(false,false,false,false));
    loss.apply(e);
    CHECK(!e.pending && e.liveIndex==1); // Previous notification consumed exactly once.
    // Memory DIB only: no HWND/paint notification or physical output.
    BITMAPINFO bitmap{};bitmap.bmiHeader.biSize=sizeof(BITMAPINFOHEADER);
    bitmap.bmiHeader.biWidth=4;bitmap.bmiHeader.biHeight=-4;
    bitmap.bmiHeader.biPlanes=1;bitmap.bmiHeader.biBitCount=32;
    void* pixels=nullptr;auto dc=CreateCompatibleDC(nullptr);
    auto surface=CreateDIBSection(nullptr,&bitmap,DIB_RGB_COLORS,&pixels,nullptr,0);
    CHECK(dc && surface && pixels);
    const auto original=SelectObject(dc,surface);const RECT tile{0,0,4,4};
    FillRect(dc,&tile,static_cast<HBRUSH>(GetStockObject(WHITE_BRUSH)));
    paintOrBlack(dc,tile,[&]{IntersectClipRect(dc,0,0,1,1);throw 1;});
    GdiFlush();
    for(int i=0;i<16;++i)CHECK((static_cast<DWORD*>(pixels)[i]&0x00ffffff)==0);
    SelectObject(dc,original);DeleteObject(surface);DeleteDC(dc);
    Screens windows;
    CHECK(!windows.audienceOpen() && !windows.stageOpen());
    std::cout<<"screens OK\n";
}
