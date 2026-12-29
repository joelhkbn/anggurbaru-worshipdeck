#include "remote_win32_panel.hpp"
#include "screens.hpp"
#include <iostream>

using namespace abw;
using namespace abw::remote;
#define CHECK(x) do { if (!(x)) { std::cerr << __LINE__ << ": " #x << '\n'; return 1; } } while (false)
namespace abw { void paintOutput(HDC,RECT,bool) { std::abort(); } } // No output window/render is permitted in this test.

namespace {
constexpr auto host="192.168.137.1:8765";
bool synthetic(RandomBytes& bytes) noexcept {
    static unsigned char next=1;
    for(auto& c:bytes)c=next++;
    return true;
}
Item sample() { return {L"qa",L"Synthetic", {L"A",L"B",L"C"},L"",L"",L"private"}; }
std::string get(const std::string& token) {
    return "GET /api/state HTTP/1.1\r\nHost: "+std::string(host)+
           "\r\nAuthorization: Bearer "+token+"\r\n\r\n";
}
std::string post(const std::string& token,const std::string& rev) {
    return "POST /api/forward HTTP/1.1\r\nHost: "+std::string(host)+
           "\r\nOrigin: http://"+host+"\r\nContent-Length: 0\r\nAuthorization: Bearer "+
           token+"\r\nX-Worship-Revision: "+rev+"\r\n\r\n";
}
struct Fake {
    inline static std::atomic<int> starts{0},status{0};
    inline static std::mutex mutex;
    inline static std::string pending,response;
    std::atomic<bool> stop{false};
    bool open(const ApprovedEndpoint& e,const AdapterIdentity& id){++starts;return e.still_matches(id);}
    void request_stop(){stop=true;}
    template<class A,class W> PollRemote poll_once(RemoteDashboardAdapter& d,A a,W wake) {
        Sleep(1);
        if(stop)return PollRemote::Stopped;
        if(!a())return PollRemote::AdapterLost;
        std::string in;
        {std::lock_guard<std::mutex> lk(mutex);in.swap(pending);}
        if(in.empty())return PollRemote::Waiting;
        auto reply=d.dispatch(in,true,RemoteEngineBridge::Clock::now());
        {std::lock_guard<std::mutex> lk(mutex);response=std::move(reply.body);}
        if(reply.wake_operator)wake();
        status=reply.status;
        return PollRemote::Completed;
    }
    static bool step(std::string raw,int target) {
        {std::lock_guard<std::mutex> lk(mutex);status=0;pending=std::move(raw);}
        for(int i=0;i<400&&status.load()==0;++i)Sleep(1);
        return status==target;
    }
    static std::string revision() {
        std::lock_guard<std::mutex> lk(mutex);
        const auto p=response.find("\"revision\":\"");
        return p==std::string::npos?std::string{}:response.substr(p+12,response.find('"',p+12)-p-12);
    }
    static bool no_controls() {
        std::lock_guard<std::mutex> lk(mutex);
        return response.find("\"controlsEnabled\":false")!=response.npos;
    }
};
}

int main() {
    Engine engine;
    engine.prepare(sample());
    CHECK(engine.goLive());
    const AdapterCandidate nic{7,0xc0a88901u,24,L"Synthetic QA only",AdapterKind::WiFi,true};
    screen_detail::AudienceLoss loss;
    int check_count=0,moved=0;
    std::string token; // Synthetic test only; no real token content.
    Win32RemotePanel<Fake> ui(nullptr,engine,[&]{return AdapterInventory{true,{nic}};},
        [&](std::string_view url,RemoteQrMatrix& m){
            token.assign(url.substr(url.find("/#")+2));return encode_remote_qr(url,m);
        },[&]{++moved;},synthetic,[&]{
            ++check_count; loss.apply(engine); return !engine.pending;
        });
    CHECK(ui.show(false) && Fake::starts==0 && check_count==0);
    const auto w=ui.hwnd();
    const auto ctrl=[&](int id){return GetDlgItem(w,id);};
    const auto click=[&](int id){
        SendMessageW(w,WM_COMMAND,MAKEWPARAM(id,BN_CLICKED),reinterpret_cast<LPARAM>(ctrl(id)));
    };
    const auto wake=[&] {SendMessageW(w,Win32RemotePanel<Fake>::msg_wake,0,0);};
    click(805);
    SendMessageW(ctrl(803),LB_SETCURSEL,0,0);
    SendMessageW(w,WM_COMMAND,MAKEWPARAM(803,LBN_SELCHANGE),reinterpret_cast<LPARAM>(ctrl(803)));
    SendMessageW(ctrl(804),BM_SETCHECK,BST_CHECKED,0);click(804);click(806);
    CHECK(Fake::starts==1 && check_count>0);
    click(808);CHECK(token.size()==32);
    SendMessageW(ctrl(809),BM_SETCHECK,BST_CHECKED,0);click(809);
    CHECK(Fake::step(get(token),200)&&!Fake::no_controls());
    const auto old=Fake::revision();
    CHECK(Fake::step(post(token,old),202));
    loss.note(false); // Real latch type, no monitor/window route created.
    CHECK(!engine.pending&&loss.latched);
    wake();
    CHECK(engine.pending&&!loss.latched&&engine.liveIndex==0&&moved==0);
    CHECK(!IsWindowEnabled(ctrl(809))&&SendMessageW(ctrl(809),BM_GETCHECK,0,0)==BST_UNCHECKED);
    CHECK(Fake::step(get(token),200)&&Fake::no_controls()&&Fake::revision()!=old);
    CHECK(Fake::step(post(token,Fake::revision()),403));
    CHECK(engine.recover(false,false,false,false));
    ui.sync();
    CHECK(IsWindowEnabled(ctrl(809))&&SendMessageW(ctrl(809),BM_GETCHECK,0,0)==BST_UNCHECKED);
    wake();
    CHECK(engine.liveIndex==0&&moved==0&&Fake::step(get(token),200)&&Fake::no_controls());
    CHECK(Fake::step(post(token,Fake::revision()),403));
    SendMessageW(ctrl(809),BM_SETCHECK,BST_CHECKED,0);click(809);
    CHECK(Fake::step(get(token),200)&&!Fake::no_controls());
    CHECK(Fake::step(post(token,Fake::revision()),202));wake();
    CHECK(engine.liveIndex==1&&moved==1);
    SendMessageW(w,WM_CLOSE,0,0);CHECK(!ui.hwnd());

    // Local bridge defense if a caller misses or omits the native route callback.
    RemoteEngineBridge bridge(engine);
    auto now=RemoteEngineBridge::Clock::now();
    CHECK(bridge.start(host,true,true,true,synthetic));
    const auto op=bridge.qr_token_for_local_ui(Role::Operator);
    const auto before=bridge.offer(get(op),true,now);
    CHECK(before.state&&before.state->controls_enabled);
    CHECK(bridge.offer(post(op,std::to_string(before.state->revision)),true,now).status==202);
    engine.disconnect();
    CHECK(!bridge.operator_wakeup(now,true,true)&&engine.liveIndex==1);
    const auto held=bridge.offer(get(op),true,now);
    CHECK(held.state&&!held.state->controls_enabled&&held.state->revision!=before.state->revision);
    CHECK(bridge.offer(post(op,std::to_string(held.state->revision)),true,now).status==403);
    std::cout<<"Remote Audience-hold Win32 fake PASS\n";
}

