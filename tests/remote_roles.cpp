#include "remote_coordinator.hpp"
#include <iostream>
using namespace abw;
using namespace abw::remote;
#define CHECK(x) do {if(!(x)){std::cerr<<__LINE__<<": " #x "\n";return 1;}}while(false)
bool random_test(RandomBytes& b) noexcept {static unsigned char n=1; for(auto& x:b)x=n++; return true;}
int main(){
 const auto host="192.168.137.1:8765";
 const std::string origin=std::string("http://")+host;
 Engine e;
 RemoteEngineBridge b(e);
 CHECK(b.start(host,true,true,false,random_test));
 const std::string op="Bearer "+b.qr_token_for_local_ui(Role::Operator);
 const std::string mo="Bearer "+b.qr_token_for_local_ui(Role::Viewer);
 auto t=RemoteEngineBridge::Clock::time_point{}+std::chrono::seconds(90);
 const Request plain{{true,true},"GET","/api/catalog",host,op,"","",0};
 auto read=[&](std::string_view token){auto r=plain; r.authorization=token;return b.offer_preview(r,t);};
 auto write=[&](const std::string& id,std::string_view tok,std::string_view o,auto time){
    const auto target="/api/preview/"+id;
    const Request r{{true,true},"POST",target,host,tok,o,"",0};
    return b.offer_preview(r,time);
 };
 auto first=[](const PreviewReply& r) {
    const auto p=r.body.find("\"id\":\"")+6;
    return r.body.substr(p,r.body.find('"',p)-p);
 };
 CHECK(!b.preview_available(plain) && read(op).status==403);
 int applied=0;
 const auto apply=[&](std::size_t n,PreviewKind kind){
   if (n!=0 || kind!=PreviewKind::Song) return false;
   ++applied; e.prepare({L"local ID",L"Prepared only", {L"local line"},L"",L"",L"private notes"});
   return true;
 };
 CHECK(!b.set_preview_catalog({{PreviewKind::Background,"C:\\private\\bg.png"}},apply));
 CHECK(b.set_preview_catalog({{PreviewKind::Song,"Song \"One\""},{PreviewKind::Background,"Blue"}},apply));
 CHECK(b.preview_available(plain));
 CHECK(read(mo).status==403);
 const auto catalog=read(op);
 CHECK(catalog.status==200 && catalog.body.find("Song \\\"One\\\"")!=std::string::npos);
 CHECK(catalog.body.find("background")!=std::string::npos);
 CHECK(catalog.body.find("private")==std::string::npos && catalog.body.find(op)==std::string::npos);
 const auto id=first(catalog);
 CHECK(write(id,mo,origin,t).status==403);
 CHECK(write(id,op,"http://other",t).status==403);
 CHECK(write(id,op,origin,t+std::chrono::seconds(61)).status==409);
 CHECK(!b.preview_wakeup(t));
 const auto accepted=write(id,op,origin,t);
 CHECK(accepted.wake && accepted.body=="{\"requestId\":\"1\"}");
 const auto ack=[&](std::string_view n, std::string_view who,auto time) {
    const std::string target="/api/preview-status/"+std::string(n);
    const Request r{{true,true},"GET",target,host,who,"","",0};
    return b.offer_preview(r,time);
 };
 CHECK(ack("1",op,t).body=="{\"status\":\"pending\"}" && ack("1",mo,t).status==403);
 CHECK(write(id,op,origin,t).status==409);
 CHECK(!e.preview&&!e.live);
 CHECK(b.preview_wakeup(t)&&applied==1&&e.preview&&!e.live);
 CHECK(ack("1",op,t).body=="{\"status\":\"applied\"}" && ack("1",op,t+std::chrono::seconds(9)).status==409);
 const auto background=id.substr(0,id.rfind('/')+1)+"1";
 CHECK(write(background,op,origin,t).status==202);
 CHECK(!b.preview_wakeup(t));
 CHECK(ack("2",op,t).body=="{\"status\":\"rejected\"}");
 CHECK(write(id,op,origin,t).status==202);
 b.clear_preview_catalog();
 CHECK(!b.preview_wakeup(t)&&read(op).status==403);
 CHECK(b.set_preview_catalog({{PreviewKind::Song,"Different"}},apply));
 CHECK(write(id,op,origin,t).status==409);
 CHECK(write(first(read(op)),op,origin,t).status==202);
 CHECK(!b.preview_wakeup(t+std::chrono::seconds(1)));
 CHECK(write(first(read(op)),op,origin,t).status==202);
 CHECK(b.revoke()&&!b.preview_wakeup(t));
 CHECK(b.start(host,true,true,false,random_test));
 CHECK(read(op).status==403&&!b.preview_available(plain)&&applied==1);
 std::cout<<"Remote Preview queue, labels, roles, expiry and revocation PASS\n";
}
