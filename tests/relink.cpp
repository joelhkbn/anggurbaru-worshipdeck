#include "relink.hpp"
#include "live_queue.hpp"
#include <cassert>
#include <fstream>
#include <iostream>

int wmain(int argc,wchar_t** argv){
    assert(argc==2);
    namespace fs=std::filesystem;
    using namespace abw;
    using namespace abw::relink;
    const auto dir=fs::absolute(argv[1])/(L"relink-"+std::to_wstring(GetCurrentProcessId())+L"-"+std::to_wstring(GetTickCount64()));
    assert(!fs::exists(dir));
    fs::create_directories(dir/L"cache");
    auto file=[&](const wchar_t* n){auto p=dir/n;std::ofstream(p)<<"test fixture only";return p.wstring();};
    const auto accept=file(L"replacement.PNG"), other=file(L"candidate.jpg"), wrong=file(L"wrong.mp4"),
        locked=file(L"locked.png"), cache=file(L"cache\\managed.png");
    const auto missing=(dir/L"absent\\old.png").wstring();
    const std::vector<fs::path> denied{dir/L"cache"};
    const std::vector<fs::path> noDenials;
    assert(kind(accept)==Kind::Image&&kind(wrong)==Kind::Video);
    assert(status(missing,denied)==Status::Missing&&status(accept,denied)==Status::Readable);
    assert(status(cache,denied)==Status::Invalid&&status(cache,noDenials)==Status::Readable);
    assert(status(accept+L":stream",denied)==Status::Invalid&&status(L"\\\\server\\share\\image.png",denied)==Status::Invalid);
    assert(status((dir/L"sub\\..\\replacement.PNG").wstring(),denied)==Status::Invalid);
    assert(status((dir/L"cache\\missing.png").wstring(),denied)==Status::Invalid);
    assert(status(dir.wstring(),denied)==Status::Invalid);
    Engine eng;LiveQueue nav; std::vector<Item> queue;
    Item candidate{};candidate.title=L"Missing image";candidate.media=missing;candidate.background=(dir/L"latar.jpg").wstring();
    nav.append(queue,candidate);
    auto& working=queue.front();
    auto token=working.queueToken;
    eng.prepare(working);assert(eng.goLive());
    auto deniedApply=[&](const auto& src,const auto& dest){assert(!apply(working,Field::Media,src,dest,denied));assert(working.media==missing);};
    deniedApply(L"other",accept);deniedApply(missing,L"");deniedApply(missing,wrong);deniedApply(missing,cache);deniedApply(missing,missing);
    HANDLE held=CreateFileW(locked.c_str(),GENERIC_READ,0,nullptr,OPEN_EXISTING,0,nullptr);
    assert(held!=INVALID_HANDLE_VALUE);deniedApply(missing,locked);CloseHandle(held);
    assert(apply(working,Field::Media,missing,accept,denied));
    assert(working.queueToken==token&&working.media==accept);
    assert(eng.preview->media==missing&&eng.live->media==missing);
    assert(eligible(working,Field::Media,denied)==Kind::Unknown);
    const auto oldBackground=working.background;
    assert(apply(working,Field::Background,oldBackground,other,denied));
    assert(eng.preview->background==oldBackground&&eng.live->background==oldBackground);
    const auto duplicate=nav.duplicate(queue,0);
    assert(duplicate&&queue[*duplicate].queueToken!=token);
    std::wcout<<L"Missing/managed/locked/format/pin/duplicate: PASS\n";
}
