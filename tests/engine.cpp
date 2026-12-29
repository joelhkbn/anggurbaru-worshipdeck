#include "engine.hpp"
#include <iostream>
#define CHECK(expr) do { if (!(expr)) { std::cerr << __LINE__ << ": " #expr << "\n"; return 1; } } while(false)
using namespace abw;
int main(){
    Engine e;
    const Item song{L"a",L"A",{L"1",L"2",L"3"},L"",L"blue",L"private"};
    const Item other{L"b",L"B",{L"4"},L"",L"",L""};
    e.globalBackground=L"default";
    CHECK(!e.goLive());
    e.prepare(song);
    e.previewJump(1);
    e.setPreviewBackground(L"green");
    CHECK(e.goLive() && e.text()==L"2" && e.background()==L"green");
    e.prepare(other);
    CHECK(e.live->id==L"a" && e.liveIndex==1);
    e.toggle(Mode::Clear);
    CHECK(e.text().empty() && e.background()==L"green");
    e.clearOnSlideChange=true;
    e.next();
    CHECK(e.text()==L"3");
    e.next();
    CHECK(e.liveIndex==2);
    e.toggle(Mode::Black);
    CHECK(e.paused() && e.text().empty());
    e.toggle(Mode::Black);
    CHECK(!e.paused() && e.text()==L"3");
    e.setVj(L"red");
    CHECK(e.background()==L"red");
    e.disconnect();
    CHECK(e.pending && !e.goLive() && e.liveIndex==2);
    e.previous();
    CHECK(e.liveIndex==1);
    CHECK(!e.recover(true,false,false,false));
    CHECK(!e.recover(false,true,false,false));
    CHECK(!e.recover(false,false,true,false));
    CHECK(e.recover(false,false,true,true));
    CHECK(e.goLive() && e.background()==L"red");
    e.stop();
    e.setVj(L"solo");
    CHECK(e.live && e.live->slides.empty() && e.background()==L"solo");
    e.resetVj();
    CHECK(!e.live && e.preview);
    e.prepare(song);
    CHECK(e.goLive() && e.background()==L"blue");
    e.setVj(L"override");
    e.resetVj();
    CHECK(e.background()==L"blue");
    e.disconnect();
    e.stop();
    CHECK(!e.live && e.pending);
    std::cout<<"engine OK\n";
}
