#include "remote_dashboard.hpp"
#include "remote_owner_catalog.hpp"
#include <algorithm>
#include <iostream>
#include <fstream>
#include <future>
#include <stdexcept>
#include <thread>
#include <set>
using namespace abw;
using namespace abw::remote;

namespace {
constexpr auto host="192.168.137.1:8765"; // header literal only; no listener opened
constexpr auto ok_song="NKB & QA \"Verse\"";
constexpr auto ok_bg="<img src=x onerror=QA>";
constexpr auto pathcanary=R"(C:\PRIVATE_REMOTE_QA\asset.png)";
constexpr auto lyriccanary="LYRIC_REMOTE_QA_MUST_NOT_LEAK";
bool synthetic(RandomBytes& data) noexcept {
  static unsigned char seed=13;
  for(auto& b:data)b=seed++;
  return true;
}
void ensure(bool ok,const char* message) {
  if(!ok)throw std::runtime_error(message);
}
bool no(const DashboardReply& r) {return r.status>=400&&!r.wake_operator;}
bool contains(const std::string& s,std::string_view v){return s.find(v)!=std::string::npos;}
std::vector<std::string> ids(const std::string& body) {
  std::vector<std::string> found;
  std::size_t pos=0;
  while((pos=body.find("\"id\":\"",pos))!=body.npos) {
    pos+=6; auto end=body.find('"',pos);
    ensure(end!=body.npos,"unterminated catalog ID");
    const auto id=body.substr(pos,end-pos);
    ensure(!id.empty() && id.size()<50,"catalog ID empty/too long");
    ensure(id.find_first_not_of("0123456789-/")==id.npos && std::count(id.begin(),id.end(),'/')==1 && std::count(id.begin(),id.end(),'-')==1,"catalog ID not opaque generation/ordinal");
    found.push_back(id);pos=end+1;
  }
  std::set<std::string> unique(found.begin(),found.end());
  ensure(unique.size()==found.size(),"duplicate catalog IDs");
  return found;
}
std::string get(std::string_view target,std::string_view tok) {
  return "GET "+std::string(target)+" HTTP/1.1\r\nHost: "+host+
    (tok.empty()?"":"\r\nAuthorization: Bearer "+std::string(tok))+"\r\n\r\n";
}
std::string post(std::string_view target,std::string_view tok,std::string_view origin="http://192.168.137.1:8765",std::string_view body="") {
  return "POST "+std::string(target)+" HTTP/1.1\r\nHost: "+host+
    "\r\nOrigin: "+std::string(origin)+"\r\nAuthorization: Bearer "+std::string(tok)+
    "\r\nContent-Length: "+std::to_string(body.size())+"\r\n\r\n"+std::string(body);
}
struct Fixture {
  Engine engine;
  Item live{L"live-local-8801",L"LOCAL_LIVE_PRIVATE",{L"live-a",L"live-b"},L"",L"C:\\local-live.png",L"QA-NOTES-NOT-FOR-REMOTE",701};
  Item song{L"db-song-private-17",L"NKB & QA verse",{L"LYRIC_REMOTE_QA_MUST_NOT_LEAK",L"sample"},L"",L"",L"private-song-notes"};
  Item desktop{L"desktop",L"Local Preview",{L"Local authorization"}};
  std::wstring background=LR"(C:\PRIVATE_REMOTE_QA\asset.png)";
  const std::vector<std::wstring> scheduled{L"queue-occurrence-1",L"queue-occurrence-2"};
  std::vector<std::wstring> fixture_queue=scheduled;
  std::thread::id owner=std::this_thread::get_id();
  bool song_exists=true, background_exists=true;
  int calls=0;
  Fixture(){engine.globalBackground=L"#223344";engine.prepare(live);ensure(engine.goLive(),"seed Live");engine.next();engine.prepare(desktop);}
  bool apply(std::size_t i,PreviewKind kind) {
    ensure(std::this_thread::get_id()==owner,"cross-layer callback on transport worker");
    ++calls;
    if(kind==PreviewKind::Song && i==0 && song_exists){engine.prepare(song);return true;}
    if(kind==PreviewKind::Background && (i==0||i==1) && background_exists && engine.preview){engine.setPreviewBackground(background);return true;}
    return false;
  }
  void invariants() const {
    ensure(engine.live && engine.live->id==live.id && engine.live->queueToken==live.queueToken &&
      engine.liveIndex==1 && engine.text()==L"live-b" && engine.background()==live.background &&
      engine.mode==Mode::Normal && engine.globalBackground==L"#223344" && fixture_queue==scheduled,
      "Remote Preview changed Live, slide/index, mask, global background, or queue");
  }
};
}
int main(int argc,char** argv) try {
  Fixture f;
  RemoteEngineBridge bridge(f.engine);
  const auto now=RemoteEngineBridge::Clock::now();
  ensure(bridge.start(host,true,true,false,synthetic),"start in-memory session");
  RemoteDashboardAdapter server(bridge,host,true,true);
  const auto req=[&](std::string raw,bool peer=true,RemoteEngineBridge::Clock::time_point t={}) {
    if(t==RemoteEngineBridge::Clock::time_point{})t=now;
    auto in=std::async(std::launch::async,[&,raw=std::move(raw),peer,t]{return server.dispatch(raw,peer,t);});
    return in.get();
  };
  const auto monitor=bridge.qr_token_for_local_ui(Role::Viewer);
  const auto remote=bridge.qr_token_for_local_ui(Role::Operator);
  ensure(remote!=monitor && remote.size()==32 && monitor.size()==32,"roles/token separation");
  const auto publish=[&]{
    ensure(bridge.set_preview_catalog({{PreviewKind::Song,ok_song},{PreviewKind::Background,ok_bg}},
      [&](std::size_t i,PreviewKind kind){return f.apply(i,kind);}),"publish fixture catalog");
  };
  publish();
  if(argc==3 && std::string(argv[1])=="--dump-assets") {
    const std::string folder=argv[2];
    for(const auto& x:{std::pair{"/","remote.html"},std::pair{"/remote.js","remote.js"},std::pair{"/remote.css","remote.css"}}){
      auto rr=req(get(x.first,""));ensure(rr.status==200,"static asset failed");
      std::ofstream o(folder+"/"+x.second,std::ios::binary);o<<rr.body;ensure(bool(o),"static asset write failed");
    }
  }
  ensure(no(req(get("/api/catalog",""))),"anonymous catalog exposure");
  ensure(no(req(get("/api/catalog",std::string(32,'0')))),"bad token catalog exposure");
  ensure(no(req(get("/api/catalog",remote),false)),"untrusted peer catalog exposure");
  const auto watch=req(get("/api/state",monitor));
  ensure(watch.status==200 && !contains(watch.body,ok_bg) && !contains(watch.body,"LOCAL_LIVE_PRIVATE"),"Monitor state privacy");
  ensure(!contains(watch.body,"\"previewEnabled\":true"),"Monitor Preview advertisement");
  const auto operator_state=req(get("/api/state",remote));
  ensure(operator_state.status==200 && contains(operator_state.body,"\"previewEnabled\":true") &&
         contains(operator_state.body,"\"controlsEnabled\":false"),"Preview opt-in incorrectly coupled to Live navigation");
  const auto monitor_catalog=req(get("/api/catalog",monitor));
  ensure(no(monitor_catalog) && !contains(monitor_catalog.body,ok_bg),"Monitor catalog privacy");
  const auto catalog=req(get("/api/catalog",remote));
  ensure(catalog.status==200 && contains(std::string(catalog.content_type),"application/json"),"operator can't load JSON catalog");
  const auto options=ids(catalog.body);
  ensure(options.size()==2 && contains(catalog.body,"NKB & QA") && contains(catalog.body,"\\\"Verse\\\"") &&
         contains(catalog.body,"\"kind\":\"song\"")&&contains(catalog.body,"\"kind\":\"background\""),"malformed catalog / titles / kinds");
  for(auto body:{watch.body,monitor_catalog.body,catalog.body}){
    for(auto secret:{std::string(pathcanary),std::string("PRIVATE_REMOTE_QA"),std::string(lyriccanary),std::string("db-song-private-17"),
        std::string("QA-NOTES-NOT-FOR-REMOTE"),std::string("local-live-8801"),remote,monitor})ensure(!contains(body,secret),"bytestream private data leak");
  }
  const auto song=std::string("/api/preview/")+options.at(0),bg=std::string("/api/preview/")+options.at(1);
  ensure(no(req(post(song,monitor)))&&f.calls==0,"Monitor mutates preview");
  ensure(no(req(post(song,"NotAuthorized")))&&f.calls==0,"anonymous/invalid token mutates preview");
  ensure(no(req(post(song,remote,"http://192.168.137.2:8765"))),"Origin not checked");
  ensure(no(req(post(song,remote,"http://192.168.137.1:8765","x"))),"Nonempty POST body accepted");
  ensure(no(req(post("/api/preview/99999999999999999999/9999",remote))),"Unknown ID accepted");
  ensure(no(req(post("/api/preview/C:%5CPRIVATE_REMOTE_QA%5Casset.png",remote))),"Path-shaped ID accepted");
  ensure(no(req(post("/api/go-live",remote)))&&f.engine.preview->id==f.desktop.id,"Remote Go Live available");
  ensure(no(req(post(song,remote),true,now+std::chrono::seconds(65))),"expired catalog ID accepted");
  const auto offered=req(post(song,remote));
  ensure(offered.status==202 && offered.wake_operator && f.calls==0 && f.engine.preview->id==f.desktop.id,"not queued / applied on transport");
  ensure(no(req(post(bg,remote))),"queued command overwritten by second request");
  (void)bridge.preview_wakeup(now);
  ensure(f.calls==1 && f.engine.preview->id==f.song.id && f.engine.previewIndex==0,"song failed owner delivery");
  (void)bridge.preview_wakeup(now);
  ensure(f.calls==1,"owner wake replayed song");f.invariants();
  const auto reqbg=req(post(bg,remote));
  ensure(reqbg.status==202&&reqbg.wake_operator&&f.calls==1,"background not queued");
  (void)bridge.preview_wakeup(now);
  ensure(f.calls==2 && f.engine.preview->id==f.song.id && f.engine.previewBackground()==f.background,"background failed owner delivery");
  f.invariants();

  const auto before_expiry=f.calls;
  ensure(req(post(bg,remote)).status==202,"offer before queue expiry");
  (void)bridge.preview_wakeup(now+std::chrono::milliseconds(901));
  ensure(f.calls==before_expiry,"expired queued work reached owner");
  f.invariants();

  publish(); // Same row order but all previously issued choices must stale.
  ensure(no(req(post(song,remote))),"Old-generation ID survived catalog replacement");
  const auto update=ids(req(get("/api/catalog",remote)).body);
  ensure(update.size()==2 && update[0]!=options[0],"IDs not regenerated");
  const auto current_song=std::string("/api/preview/")+update[0];
  ensure(req(post(current_song,remote)).status==202,"latest-generation ID refused");
  f.song_exists=false; // Simulate queue/library change between request and UI delivery.
  (void)bridge.preview_wakeup(now);
  ensure(f.engine.preview->id==f.song.id && f.engine.previewBackground()==f.background,"unavailable synthetic item changed Preview");
  f.invariants();
  f.song_exists=true;
  ensure(req(post(current_song,remote)).status==202,"reoffer after failed apply");
  const auto callbacks=f.calls;
  bridge.clear_preview_catalog();
  (void)bridge.preview_wakeup(now);
  ensure(f.calls==callbacks,"catalog clear raced into owner callback");
  ensure(no(req(post(current_song,remote))),"cleared ID accepted");
  f.invariants();

  publish();
  const auto final=ids(req(get("/api/catalog",remote)).body);
  ensure(final.size()==2,"catalog backup");
  ensure(req(post("/api/preview/"+final[0],remote)).status==202,"offer before revoke");
  ensure(server.shutdown_on_owner(),"shutdown");
  (void)bridge.preview_wakeup(now);
  ensure(f.calls==callbacks && no(req(get("/api/catalog",remote))),"revoked command or catalog available");
  f.invariants();
  ensure(bridge.start(host,true,true,false,synthetic),"re-pair failed");
  RemoteDashboardAdapter re_paired(bridge,host,true,true);
  const auto new_operator=bridge.qr_token_for_local_ui(Role::Operator);
  ensure(new_operator!=remote && new_operator!=monitor,"token reused across sessions");
  ensure(no(re_paired.dispatch(get("/api/catalog",remote),true,now)),"old operator token survived re-pair");
  ensure(no(re_paired.dispatch(get("/api/catalog",new_operator),true,now)),"catalog auto-enabled after re-pair");
  f.invariants();
  {
    namespace own=abw::remote_owner;
    Item a{L"HIDDEN-ARR-A",L"QA Kembar",{L"PRIVATE-VERSE-A",L"PRIVATE-REFRAIN-A"},L"",L"",L"hidden",0,ItemKind::Song};
    a.slideSections={{L"verse",L"hidden-a"},{L"chorus",L"hidden-b"}};
    Item b{L"HIDDEN-ARR-B",L"QA Kembar",{L"PRIVATE-REFRAIN-B",L"PRIVATE-VERSE-B"},L"",L"",L"hidden",0,ItemKind::Song};
    b.slideSections={{L"chorus",L"hidden-c"},{L"verse",L"hidden-d"}};
    Item red{L"HIDDEN-BG-A",L"QA Latar",{},L"",L"C:\\QA_PRIVATE\\red.png",L"",0,ItemKind::Background};
    Item blue{L"HIDDEN-BG-B",L"QA Latar",{},L"",L"C:\\QA_PRIVATE\\blue.png",L"",0,ItemKind::Background};
    auto eligible=[&](const auto& path){return path==red.background||path==blue.background;};
    own::Catalog local;
    unsigned accepted=0;
    const auto current_monitor=bridge.qr_token_for_local_ui(Role::Viewer);
    auto call=[&](std::string raw){
      return std::async(std::launch::async,[&,raw=std::move(raw)]{return re_paired.dispatch(raw,true,now);}).get();
    };
    auto publishDuplicates=[&](bool reverse){
      auto labels=local.publish(reverse?std::vector<Item>{b,a}:std::vector<Item>{a,b},{red,blue},f.engine,eligible);
      std::vector<PreviewEntry> wire;
      for(const auto& label:labels)wire.push_back({label.kind==own::Kind::Song?PreviewKind::Song:PreviewKind::Background,label.title});
      ensure(bridge.set_preview_catalog(std::move(wire),[&](std::size_t index,PreviewKind kind){
        ensure(std::this_thread::get_id()==f.owner,"duplicate applied on worker");
        const auto applied=local.apply(index,kind==PreviewKind::Song?own::Kind::Song:own::Kind::Background,
          {blue,b,red,a},f.engine,eligible,[&](const Item& item){f.engine.prepare(item);},
          [&](const std::wstring& bg){f.engine.setPreviewBackground(bg);});
        if(applied)++accepted;
        return applied;
      }),"publish duplicate names");
    };
    publishDuplicates(false);
    ensure(no(call(get("/api/catalog",current_monitor))),"Monitor saw duplicate catalogue");
    const auto response=call(get("/api/catalog",new_operator));
    if(argc==2 && std::string(argv[1])=="--catalog-only"){std::cout<<response.body;return 0;}
    auto slots=ids(response.body);
    ensure(slots.size()==4 && contains(response.body,"Bait / Reff")&&contains(response.body,"Reff / Bait")&&
           contains(response.body,"Versi 1")&&contains(response.body,"Versi 2"),"duplicate display not distinguishable");
    for(auto secret:{"HIDDEN-", "PRIVATE-","QA_PRIVATE","hidden-a"})ensure(!contains(response.body,secret),"duplicate label leaked local content");
    auto choose=[&](std::size_t i,const std::wstring& nextId,const std::wstring& nextBg,const std::wstring& expectedFirst){
      const auto path="/api/preview/"+slots.at(i);
      ensure(no(call(post(path,current_monitor))),"Monitor can select duplicate");
      const auto before=accepted;
      const auto offer=call(post(path,new_operator));
      ensure(offer.status==202&&offer.wake_operator&&accepted==before,"selection applied before owner wake");
      const std::string key="\"requestId\":\"";
      auto pos=offer.body.find(key);ensure(pos!=std::string::npos,"no correlation ID");
      pos+=key.size();const auto end=offer.body.find('"',pos);ensure(end!=std::string::npos&&end>pos,"invalid correlation ID");
      const auto status="/api/preview-status/"+offer.body.substr(pos,end-pos);
      ensure(no(call(get(status,current_monitor))),"Monitor can read ACK");
      ensure(contains(call(get(status,new_operator)).body,"\"status\":\"pending\""),"expected queued state");
      (void)bridge.preview_wakeup(now);
      ensure(contains(call(get(status,new_operator)).body,"\"status\":\"applied\""),"owner application not acknowledged");
      ensure(accepted==before+1&&f.engine.preview&&f.engine.preview->id==nextId&&
             f.engine.preview->slides[0]==expectedFirst&&f.engine.previewBackground()==(nextBg.empty()?f.live.background:nextBg),"wrong same-title content or background in Preview");
      (void)bridge.preview_wakeup(now);
      ensure(accepted==before+1,"replayed owner action");
      f.invariants();
    };
    choose(1,b.id,L"",b.slides[0]);
    choose(3,b.id,blue.background,b.slides[0]);
    choose(0,a.id,L"",a.slides[0]);
    choose(2,a.id,red.background,a.slides[0]);
    const auto prior=slots[0];
    publishDuplicates(true);
    ensure(no(call(post("/api/preview/"+prior,new_operator))),"previous generation replay");
    slots=ids(call(get("/api/catalog",new_operator)).body);
    choose(0,b.id,L"",b.slides[0]);
  }
  std::cout<<"Remote Preview acceptance PASS: no sockets, no display, no audio\n";
  return 0;
} catch(const std::exception& e) {
  std::cerr<<"Remote Preview acceptance FAIL: "<<e.what()<<'\n';
  return 1;
}


