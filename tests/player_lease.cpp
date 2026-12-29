#include "player.hpp"
#include <windows.h>
#include <wincodec.h>
#include <cstdio>
bool done(abw::Player& player){
    for(int n=0;n<600;++n) {
        if(player.ready()||FAILED(player.error()))return true;
        Sleep(10);
    }
    return false;
}
bool released(std::weak_ptr<const void>& owner){
    for(int n=0;n<200&&!owner.expired();++n)Sleep(10);
    return owner.expired();
}
int wmain(int argc,wchar_t** argv){
    if(argc!=3)return 2;
    abw::Player player;
    auto owner=std::make_shared<const int>(42);
    std::weak_ptr<const void> probe=owner;
    player.preview(argv[1],owner);
    owner.reset();
    if(!done(player)||!player.ready()||probe.expired())return 3;
    player.stop();
    if(!released(probe))return 4;
    owner=std::make_shared<const int>(42);probe=owner;
    // A real image with the wrong container must fail in WIC, not go to MF.
    player.play(argv[2],false,owner);
    owner.reset();
    if(!done(player)||player.ready()||player.error()!=WINCODEC_ERR_UNKNOWNIMAGEFORMAT)return 5;
    player.stop();
    if(!released(probe))return 6;
    auto race=std::make_shared<const int>(1);probe=race;
    player.preview(argv[1],race);race.reset();player.stop();
    if(!released(probe))return 7;
    std::puts("Owned PNG WIC preview, wrong container rejection, stop and racing lease release verified");
}
