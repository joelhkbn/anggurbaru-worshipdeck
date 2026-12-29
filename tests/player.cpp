#include "player.hpp"
#include <cstdio>
#include <mmsystem.h>
#include <chrono>
using namespace std::chrono;
namespace {
constexpr const wchar_t* video=L"fixtures/media/worship-test-video.mp4";
constexpr const wchar_t* image=L"fixtures/media/worship-test-image.png";
constexpr const wchar_t* wav=L"fixtures/media/worship-test-audio.wav";
constexpr const wchar_t* mp3=L"fixtures/media/worship-test-audio.mp3";
template<class Predicate> bool until(Predicate predicate,int timeout=6000) {
    auto end=steady_clock::now()+milliseconds(timeout);
    do {if(predicate())return true; Sleep(10);}while(steady_clock::now()<end);
    return predicate();
}
bool await(abw::Player& player) {
    until([&]{return player.ready() || FAILED(player.error());});
    if(!player.ready())std::printf("media failure 0x%08lx\n",static_cast<unsigned long>(player.error()));
    return player.ready();
}
struct Surface {
    HDC dc=CreateCompatibleDC(nullptr);
    HBITMAP bitmap=CreateBitmap(160,90,1,32,nullptr);
    HGDIOBJ old=SelectObject(dc,bitmap);
    ~Surface(){SelectObject(dc,old);DeleteObject(bitmap);DeleteDC(dc);}
    COLORREF pixel(int x,int y){return GetPixel(dc,x,y);}
    bool populated(){
        for(int y=0;y<90;y+=8)for(int x=0;x<160;x+=8)
            if(pixel(x,y)!=0 && pixel(x,y)!=CLR_INVALID)return true;
        return false;
    }
    void clear(){PatBlt(dc,0,0,160,90,BLACKNESS);}
    void draw(abw::Player& p){p.draw(dc,{0,0,160,90});}
};
}
int main() {
    abw::Player player;
    Surface dest;
    dest.clear();
    player.preview(video);
    if (!await(player) || player.finished()) return 1;
    dest.draw(player);
    if(!dest.populated()) return 2;
    // The encoded fixture has a dark-red timestamp strip along the upper-left edge.
    const auto top=dest.pixel(5,2), bottom=dest.pixel(5,80);
    std::printf("orientation samples: top=%06lx bottom=%06lx\n",top,bottom);
    if(GetRValue(top)>=125 || GetRValue(bottom)<=210)return 12;
    player.play(video,true);
    if(!await(player)) return 3;
    player.pause(true);
    Sleep(80);
    if(!player.ready() || player.finished() || FAILED(player.error()))return 13;
    player.pause(false);
    for(int i=0;i<40;++i)player.play(video,true);
    player.preview(image);
    if(!await(player) || player.finished()) return 4;
    dest.clear();
    dest.draw(player);
    if(!dest.populated())return 14;
    // A failed replacement must neither display the old image nor report it as loaded.
    player.play(L"fixtures/media/nonexistent.mp4",true);
    dest.clear();dest.draw(player);
    if(dest.populated())return 15;
    if(!until([&]{return FAILED(player.error());}) || player.ready() || player.finished())return 6;
    player.stop();
    dest.clear();dest.draw(player);
    if(player.ready() || player.finished() || FAILED(player.error()) || dest.populated())return 5;
    wchar_t wrongFormat[MAX_PATH]{};
    if(!GetModuleFileNameW(nullptr,wrongFormat,MAX_PATH))return 19;
    player.preview(wrongFormat);
    if(!until([&]{return FAILED(player.error());}) || player.ready())return 20;
    player.preview(L"fixtures/media");
    if(!until([&]{return FAILED(player.error());}) || player.ready())return 7;
    player.preview(wav);
    if(!until([&]{return FAILED(player.error());}) || player.ready())return 8;
    player.play(image,false);
    if(!await(player) || !until([&]{return player.finished();}))return 9;
    // Opening the default output really plays audio. Keep ordinary CTest runs silent.
    wchar_t physicalAudio[2]{};
    if(GetEnvironmentVariableW(L"ABW_TEST_PHYSICAL_AUDIO",physicalAudio,2)!=1 || physicalAudio[0]!=L'1'){
        std::puts("SKIP physical audio playback: set ABW_TEST_PHYSICAL_AUDIO=1 to opt in");
        return 0;
    }
    // Some QA runners do not have a physical/audio endpoint.
    if(waveOutGetNumDevs()==0){std::puts("SKIP audio playback: no waveOut endpoint");return 0;}
    player.play(wav,false);
    if(!await(player))return 10;
    player.pause(true);
    Sleep(250);
    if(player.finished() || FAILED(player.error()))return 16;
    player.pause(false);
    if(!until([&]{return player.finished() || FAILED(player.error());}) || !player.finished())return 11;
    player.play(mp3,false);
    if(!await(player))return 17;
    player.stop();
    if(player.ready() || player.finished() || FAILED(player.error()))return 18;
    return 0;
}


