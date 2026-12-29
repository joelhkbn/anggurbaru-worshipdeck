#include "remote_owner_catalog.hpp"
#include <iostream>
using namespace abw;
using namespace abw::remote_owner;
#define CHECK(expr) do { if(!(expr)){std::cerr<<__LINE__<<" "<<#expr<<'\n';return 1;} } while(false)
int main() {
    std::size_t fsCalls=0;
    const auto fixed=[](const std::wstring&){return DRIVE_FIXED;};
    const auto attrs=[&](const std::wstring& p){
        ++fsCalls;return p==L"C:\\Church"?static_cast<DWORD>(FILE_ATTRIBUTE_DIRECTORY):static_cast<DWORD>(FILE_ATTRIBUTE_ARCHIVE);
    };
    CHECK(!safeImagePath(L"\\\\host\\share\\secret.png",fixed,attrs)&&fsCalls==0);
    CHECK(!safeImagePath(L"C:\\..\\private.png",fixed,attrs)&&fsCalls==0);
    CHECK(!safeImagePath(L"C:\\Church\\file:secret.png",fixed,attrs)&&fsCalls==0);
    CHECK(!safeImagePath(L"C:\\Church\\video.mp4",fixed,attrs)&&fsCalls==0);
    CHECK(!safeImagePath(L"C:\\Church\\file.png",[](const auto&){return DRIVE_REMOTE;},attrs)&&fsCalls==0);
    CHECK(!safeImagePath(L"C:\\Church\\file.png",fixed,[](const auto&){return FILE_ATTRIBUTE_DIRECTORY|FILE_ATTRIBUTE_REPARSE_POINT;}));
    CHECK(!safeImagePath(L"C:\\Church\\file.png",fixed,[](const auto&){return FILE_ATTRIBUTE_OFFLINE;}));
    CHECK(safeImagePath(L"C:\\Church\\file.png",fixed,attrs)&&fsCalls==2);
    CHECK(wireLabel(L"\\\\server\\path.png").empty()&&wireLabel(L"C:\\Church\\private.png").empty());
    CHECK(wireLabel(L"Lagu\n  Coba")=="Lagu   Coba");
    CHECK(wireLabel(std::wstring(100,L'\u00e9')).size()==160);
    auto nearLimit=std::wstring(159,L'a')+L"\u00e9";
    CHECK(wireLabel(nearLimit)==std::string(159,'a'));
    Item song{L"secret-song-id",L"Synthetic song",{L"Private line one",L"Private line two"},L"",L"",L"private notes",0,ItemKind::Song};
    song.slideSections={{L"verse",L"Bait 1"},{L"chorus",L"Reff"}};
    Item background{L"private-bg-id",L"Backdrop",{},L"",L"C:\\Church\\file.png",L"private notes",0,ItemKind::Background};
    Item invalid=background;invalid.id=L"unc";invalid.background=L"\\\\host\\secret.png";
    Item blank=song;blank.id=L"blank";blank.slides={L"",L"  "};
    auto eligible=[&](const auto& path){return safeImagePath(path,fixed,attrs);};
    Catalog catalog;
    Engine engine;
    const auto list=catalog.publish({song,blank},{background,invalid},engine,eligible);
    CHECK(list.size()==2&&list[0].kind==Kind::Song&&list[0].title=="Synthetic song"&&
          list[1].kind==Kind::Background&&list[1].title=="Backdrop");
    CHECK(catalog.localId(0,Kind::Song)==song.id&&catalog.localId(1,Kind::Background)==background.id);
    CHECK(!catalog.localId(0,Kind::Background)&&!catalog.localId(999,Kind::Song));
    int calls=0;
    auto apply=[&](std::size_t index,Kind kind,const std::vector<Item>& current){
        return catalog.apply(index,kind,current,engine,eligible,[&](const Item& item){++calls;engine.prepare(item);},
            [&](const std::wstring& path){++calls;engine.setPreviewBackground(path);});
    };
    CHECK(!apply(1,Kind::Background,{background}));
    Item currentLive{L"on-air",L"Local Live",{L"Live 1",L"Live 2"},L"",L"C:\\Church\\live.png",L"sensitive notes",900,ItemKind::Song};
    engine.globalBackground=L"C:\\Church\\global.png";
    engine.prepare(currentLive);CHECK(engine.goLive());
    engine.next();
    const auto liveBackground=engine.background();const auto mode=engine.mode;
    auto stale=song;stale.slides[0]=L"changed";
    CHECK(!apply(0,Kind::Song,{stale}));
    CHECK(!apply(0,Kind::Background,{background}));
    CHECK(!apply(99,Kind::Song,{song}));
    CHECK(apply(0,Kind::Song,{song})&&calls==1&&engine.preview->title==L"Synthetic song"&&engine.previewIndex==0);
    auto replaced=background;replaced.background=L"C:\\Church\\new.png";
    CHECK(!apply(1,Kind::Background,{replaced}));
    CHECK(apply(1,Kind::Background,{background})&&calls==2&&engine.previewBackground()==background.background);
    auto moved=song;moved.id=L"local-prepared";engine.prepare(moved); // The PC overtook the phone's pending target.
    CHECK(!apply(1,Kind::Background,{background})&&calls==2&&engine.preview->id==L"local-prepared");
    CHECK(engine.live->id==L"on-air"&&engine.live->queueToken==900&&engine.live->notes==L"sensitive notes"&&
          engine.liveIndex==1&&engine.text()==L"Live 2"&&engine.background()==liveBackground&&engine.mode==mode&&
          engine.globalBackground==L"C:\\Church\\global.png");
    engine.disconnect();
    CHECK(!apply(0,Kind::Song,{song})&&calls==2); // Hold never resurrects the preview callback.
    catalog.clear();CHECK(!catalog.canSelect(1,Kind::Background)&&!catalog.localId(1,Kind::Background));
    std::vector<Item> abundant(200,song);
    const auto bounded=catalog.publish(abundant,{background},engine,eligible);
    CHECK(bounded.size()==128&&bounded.back().kind==Kind::Background);
    Engine arrangement;
    arrangement.globalBackground=L"C:\\Church\\global.png";
    arrangement.prepare(currentLive);CHECK(arrangement.goLive());
    arrangement.next();
    const auto unchangedBg=arrangement.background();
    Item a=song,b=song,collision=song; a.id=L"local-arrange-A";b.id=L"local-arrange-B";collision.id=L"local-arrange-C";
    a.title=b.title=L"Kasih";
    collision.title=L"Bait / Reff \u00b7 Kasih";
    a.slides={L"Private A",L"Private A2"};
    b.slides={L"Private B",L"Private B2"};
    b.slideSections={{L"chorus",L"PRIVATE-TAG"},{L"verse",L"PRIVATE-TAG"}};
    Item bg2=background; bg2.id=L"private-bg-alt";bg2.background=L"C:\\Church\\second.png";
    Catalog dup;
    const auto choices=dup.publish({b,a,collision},{background,bg2},arrangement,eligible);
    CHECK(choices.size()==5&&choices[0].title=="Reff / Bait \xC2\xB7 Kasih"&&
          choices[1].title=="Versi 1 \xC2\xB7 Kasih"&&choices[2].title=="Bait / Reff \xC2\xB7 Kasih");
    CHECK(choices[3].title!=choices[4].title);
    CHECK(dup.localId(0,Kind::Song)==b.id&&dup.localId(1,Kind::Song)==a.id&&
          dup.localId(3,Kind::Background)==background.id&&dup.localId(4,Kind::Background)==bg2.id);
    for(const auto& entry:choices)CHECK(entry.title.find("Private")==std::string::npos&&entry.title.find("local-arrange")==std::string::npos&&entry.title.find("Church")==std::string::npos&&entry.title.find("PRIVATE-TAG")==std::string::npos);
    auto pick=[&](std::size_t i,Kind kind,const std::vector<Item>& items) {
        return dup.apply(i,kind,items,arrangement,eligible,
          [&](const Item& item){arrangement.prepare(item);},[&](const std::wstring& bg){arrangement.setPreviewBackground(bg);});
    };
    // A desktop-list order change cannot retarget a published phone ordinal.
    CHECK(pick(0,Kind::Song,{a,b})&&arrangement.preview->id==b.id&&arrangement.preview->slides[0]==L"Private B");
    CHECK(pick(4,Kind::Background,{bg2,background})&&arrangement.previewBackground()==bg2.background);
    CHECK(pick(1,Kind::Song,{b,a})&&arrangement.preview->id==a.id&&arrangement.preview->slides[0]==L"Private A");
    CHECK(pick(3,Kind::Background,{bg2,background})&&arrangement.previewBackground()==background.background);
    auto staleB=b;staleB.slides[0]=L"Changed arrangement";
    CHECK(!pick(0,Kind::Song,{a,staleB}));
    arrangement.prepare(moved);
    CHECK(!pick(4,Kind::Background,{bg2,background}));
    CHECK(arrangement.live->id==L"on-air"&&arrangement.liveIndex==1&&arrangement.text()==L"Live 2"&&
          arrangement.background()==unchangedBg&&arrangement.globalBackground==L"C:\\Church\\global.png");
    a.title=b.title=std::wstring(100,L'\u00e9');
    const auto longLabels=dup.publish({a,b},{},arrangement,eligible);
    for(const auto& entry:longLabels)CHECK(entry.title.size()<=maxTitleBytes&&
        MultiByteToWideChar(CP_UTF8,MB_ERR_INVALID_CHARS,entry.title.data(),static_cast<int>(entry.title.size()),nullptr,0)>0);
    std::cout<<"Owner catalog title-only; path and stale rejects; Preview-only song/background; Live held.\n";
}
