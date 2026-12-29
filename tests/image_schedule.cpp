#include "schedule_file.hpp"
#include <chrono>
#include <iostream>
#include <stdexcept>
void check(bool b){if(!b)throw std::runtime_error("ABW PNG regression");}
template<class F> void reject(F f){
    try{f();}catch(const std::exception&){return;}
    throw std::runtime_error("Unexpected successful operation");
}
int wmain(int argc,wchar_t** argv){
    if(argc!=2)return 2;
    try{
        std::filesystem::path fixtures(argv[1]);
        auto good=abw::readImageScheduleFile(fixtures/L"good.abw");
        auto emptyEditions=abw::readImageScheduleFile(fixtures/L"missing-editions.abw");
        check(emptyEditions.images.size()==1&&emptyEditions.schedule.items[0].kind==abw::ItemKind::Scripture&&
              emptyEditions.schedule.items[0].editionCode.empty()&&emptyEditions.schedule.items[0].editionName.empty()&&
              emptyEditions.schedule.items[2].kind==abw::ItemKind::Scripture&&emptyEditions.schedule.items[2].editionCode.empty()&&
              emptyEditions.schedule.items[2].editionName.empty());
        auto upper=abw::readImageScheduleFile(fixtures/L"upper-case.abw");
        check(upper.images.size()==1&&upper.images[0].png==good.images[0].png);
        check(good.schedule.items.size()==3&&good.images.size()==1&&good.images[0].itemIndex==1);
        check(good.schedule.items[1].title==L"Gambar PNG"&&good.schedule.items[1].notes==L"Panggung"&&good.schedule.items[1].media.empty());
        check(good.schedule.items[0].slides.front()==L"Lirik uji"&&good.schedule.items[2].slides.front()==L"Lirik uji");
        auto saved=fixtures/(L"image-saved-"+std::to_wstring(sizeof(void*))+L"-"+std::to_wstring(std::chrono::steady_clock::now().time_since_epoch().count())+L".abw");
        abw::saveImageScheduleFile(saved,good);
        auto reopened=abw::readImageScheduleFile(saved);
        check(reopened.schedule.items.size()==3&&reopened.images[0].itemIndex==1&&reopened.images[0].png==good.images[0].png);
        reject([&]{abw::saveImageScheduleFile(saved,good);});
        for(const auto* label:{L"unknown-asset",L"animated",L"bad-stream",L"bad-filter",L"too-big-dimensions",L"png-crc",L"checksum",L"size",L"unmanaged",
                               L"external",L"video",L"audio",L"attached-audio",L"attached-background",L"missing-external",L"traversal"})
            reject([&]{abw::readImageScheduleFile(fixtures/(std::wstring(label)+L".abw"));});
        good.schedule.items[1].media=L"https://untrusted.invalid/img.png";
        const auto no=fixtures/L"refused-output.abw";
        reject([&]{abw::saveImageScheduleFile(no,good);});check(!std::filesystem::exists(no));
        std::cout<<"Managed PNG round-trip, strict rejects, no-overwrite, and inert image bytes passed.\n";
    }catch(const std::exception& e){std::cerr<<e.what()<<'\n';return 1;}
    return 0;
}
