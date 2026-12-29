#include "transition_present.hpp"
#include <iostream>
using namespace abw::transition;
#define CHECK(x) do{if(!(x)){std::cerr<<__LINE__<<": " #x "\n";return 1;}}while(0)
bool rgb(Bgra p,int b,int g,int r){return p.b==b&&p.g==g&&p.r==r;}
int main(){
    MemoryDib target; CHECK(target.make(8,8)); RECT dest{1,1,7,7};
    PublicTextFade fade;
    const auto fill=[&](HDC dc,RECT r){auto h=CreateSolidBrush(RGB(80,60,40));FillRect(dc,&r,h);DeleteObject(h);};
    const auto glyph=[](HDC dc,RECT){RECT r{1,1,4,4};FillRect(dc,&r,static_cast<HBRUSH>(GetStockObject(WHITE_BRUSH)));};
    auto ok=[] {return true;};
    auto p=[&](unsigned x,unsigned y){GdiFlush();return target.pixels()[8*y+x];};
    CHECK(fade.draw(target.dc(),dest,0.f,fill,glyph,ok));
    CHECK(rgb(p(1,1),40,60,80)&&rgb(p(2,2),40,60,80));
    CHECK(fade.draw(target.dc(),dest,.5f,fill,glyph,ok));
    CHECK(rgb(p(1,1),40,60,80)&&rgb(p(2,2),148,158,168));
    CHECK(fade.draw(target.dc(),dest,1.f,fill,glyph,ok));
    CHECK(rgb(p(1,1),40,60,80)&&rgb(p(2,2),255,255,255));
    int calls=0;
    CHECK(fade.draw(target.dc(),dest,.9f,fill,glyph,[&]{return ++calls==1;}));
    CHECK(calls==2&&rgb(p(1,1),0,0,0)&&rgb(p(2,2),0,0,0));
    CHECK(!fade.draw(target.dc(),RECT{0,0,1921,1080},.5f,fill,glyph,ok));
    SafeTimeline clock; const Setting setting{Kind::Fade,350};
    const LiveKey a{L"a",0},b{L"a",1};
    CHECK(clock.observe(a,setting,100,{})==0.f);
    CHECK(clock.observe(a,setting,275,{})==.5f);
    CHECK(clock.observe(a,setting,300,{Mode::Black})==1.f);
    CHECK(clock.observe(a,setting,325,{})==1.f);
    CHECK(clock.observe(b,setting,400,{})==0.f);
    CHECK(clock.observe(b,setting,750,{})==1.f);
    std::cout<<"V5.2 production text presenter memory/timing PASS\n";
}

