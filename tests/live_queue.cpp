#include "live_queue.hpp"
#include <iostream>
using namespace abw;
using Step=LiveItemStep;
using Result=LiveQueueResult;
#define CHECK(x) do{if(!(x)){std::cerr<<"line "<<__LINE__<<" "<<#x<<'\n';return 1;}}while(0)
Item lyric(const wchar_t* id,const wchar_t* title,const wchar_t* text){
    return {id,title,{text,L"second"},L"",L"",L"stage-only"};
}
int main(){
    Engine engine;
    LiveQueue nav;
    std::vector<Item> queue;
    CHECK(nav.move(engine,queue,Step::Next)==Result::NoLive);
    CHECK(nav.goLive(engine,queue)==Result::NoPreview);
    nav.append(queue,lyric(L"same-resource",L"One",L"one"));
    nav.append(queue,lyric(L"same-resource",L"Two",L"two"));
    nav.append(queue,{L"media",L"Video",{},L"fixture.mp4",L"",L""});
    CHECK(queue[0].id==queue[1].id && queue[0].queueToken!=queue[1].queueToken);
    engine.prepare(queue[0]);
    engine.previewJump(1);
    engine.setPreviewBackground(L"preview-only.png");
    CHECK(nav.goLive(engine,queue)==Result::Changed);
    CHECK(engine.live->title==L"One" && engine.liveIndex==1 && engine.text()==L"second");
    CHECK(engine.background()==L"preview-only.png");
    CHECK(engine.preview->title==L"Two" && engine.previewIndex==0);
    engine.next();
    CHECK(engine.live->title==L"One" && engine.liveIndex==1); // Slide next never changes item.
    CHECK(nav.move(engine,queue,Step::Previous)==Result::NoNeighbour);
    engine.toggle(Mode::Black);
    engine.setPreviewBackground(L"unpublished-override.png");
    CHECK(nav.move(engine,queue,Step::Next)==Result::Changed);
    CHECK(engine.live->title==L"Two" && engine.liveIndex==0 && engine.mode==Mode::Normal);
    CHECK(engine.background()!=L"unpublished-override.png");
    CHECK(engine.preview->title==L"Video");
    CHECK(engine.text()==L"two" && engine.live->notes==L"stage-only");
    CHECK(engine.text().find(engine.live->notes)==std::wstring::npos);
    const auto duplicate=nav.duplicate(queue,1);
    CHECK(duplicate==std::size_t{2} && queue[1].queueToken!=queue[2].queueToken);
    std::swap(queue[0],queue[1]); // Live lookup follows stable token, not stale position.
    engine.disconnect();
    CHECK(nav.availability(engine,queue,Step::Next)==Result::Held);
    CHECK(nav.move(engine,queue,Step::Next)==Result::Held);
    CHECK(nav.goLive(engine,queue)==Result::Held);
    CHECK(engine.live->title==L"Two" && engine.preview->title==L"Video");
    engine.next(); // In-item slide/mode control remains available while output held.
    CHECK(engine.text()==L"second");
    CHECK(engine.recover(false,false,false,false));
    CHECK(nav.move(engine,queue,Step::Next)==Result::Changed);
    CHECK(engine.live->title==L"One");
    CHECK(nav.move(engine,queue,Step::Next)==Result::Changed);
    CHECK(engine.live->queueToken==queue[2].queueToken);
    CHECK(nav.move(engine,queue,Step::Next)==Result::Changed);
    CHECK(engine.live->media==L"fixture.mp4" && !engine.preview);
    CHECK(nav.move(engine,queue,Step::Next)==Result::NoNeighbour);
    CHECK(nav.move(engine,queue,Step::Previous)==Result::Changed);
    CHECK(engine.preview->title==L"Video");
    nav.replace(engine,queue,{lyric(L"new",L"New schedule",L"new")});
    CHECK(engine.live->title==L"Two" && engine.preview && engine.preview->title==L"Video");
    CHECK(nav.goLive(engine,queue)==Result::StalePreview); // Retain visible snapshot without blindly publishing stale row.
    engine.prepare(queue[0]);engine.setPreviewBackground(L"new-queue.png");
    CHECK(nav.move(engine,queue,Step::Next)==Result::Changed);
    CHECK(engine.live->media==L"fixture.mp4");
    CHECK(engine.preview->title==L"New schedule" && engine.previewBackground()==L"new-queue.png");
    CHECK(nav.goLive(engine,queue)==Result::Changed && engine.live->title==L"New schedule");
    CHECK(nav.move(engine,queue,Step::Previous)==Result::NoNeighbour);
    CHECK(!engine.preview);
    engine.prepare(queue[0]);
    queue.clear();
    CHECK(nav.goLive(engine,queue)==Result::StalePreview);
    CHECK(nav.move(engine,queue,Step::Next)==Result::NotInSchedule);
    engine.prepare(lyric(L"loose",L"Resource",L"previewed directly"));
    CHECK(nav.goLive(engine,queue)==Result::Changed && engine.preview->title==L"Resource");
    CHECK(nav.move(engine,queue,Step::Next)==Result::NotInSchedule);
    nav.replace(engine,queue,{lyric(L"again",L"Another",L"text")},true);
    CHECK(!engine.preview && engine.live->title==L"Resource"); // Rust exact Preview-clear policy remains available.
    Engine audio;
    audio.prepare(lyric(L"song",L"Song",L"text"));
    audio.setPreviewBackground(L"carry-through-audio.png");
    CHECK(audio.goLive());
    CHECK(audio.goLiveItem({L"audio",L"Audio",{},L"FILE.WAV",L"",L""}));
    CHECK(audio.background()==L"carry-through-audio.png");
    CHECK(audio.goLiveItem({L"clip",L"Clip",{},L"clip.mp4",L"hidden.png",L""}));
    CHECK(audio.goLiveItem(lyric(L"fresh",L"Fresh",L"text")));
    CHECK(audio.background().empty());
    std::cout<<"Live queue OK\n";
}
