#include "live_queue.hpp"
#include <array>
#include <iostream>
#include <random>
#include <set>
#include <stdexcept>
#include <tuple>
#define MUST(x) do{if(!(x))throw std::runtime_error(#x);}while(false)
using namespace abw;
using Step=LiveItemStep;
using Result=LiveQueueResult;
using Queue=std::vector<Item>;
using Token=std::uint64_t;
using Status=std::tuple<Result,int,bool>; // status, position, from archived queue
struct Model{
    Queue q,archived,saved;
    std::optional<Item> preview,live;
    std::size_t p=0,l=0;
    bool hold=false,clearOnStep=false;
    Mode mode=Mode::Normal;
    Token newToken=1;
    std::optional<Token> cursor;
    unsigned saves=0;
    int position(const Queue& rows,Token token)const{
        if(token!=0)for(std::size_t i=0;i<rows.size();++i)if(rows[i].queueToken==token)return static_cast<int>(i);
        return -1;
    }
    void finiteMove(std::size_t index){
        if(!live)return;
        const auto adjusted=std::min(index,live->slides.empty()?0:live->slides.size()-1);
        if(adjusted!=l&&clearOnStep&&mode==Mode::Clear)mode=Mode::Normal;
        l=adjusted;
    }
    void setPreview(std::optional<Item> row){preview=std::move(row);p=0;}
    void after(std::size_t index){setPreview(index+1<q.size()?std::optional<Item>{q[index+1]}:std::nullopt);}
    Status seek(Step step)const{
        if(hold)return {Result::Held,-1,false};
        if(!live)return {Result::NoLive,-1,false};
        int at=position(q,live->queueToken);
        const auto fromArchive=at<0;
        if(fromArchive)at=position(archived,live->queueToken);
        if(at<0)return {Result::NotInSchedule,-1,false};
        const auto wanted=at+(step==Step::Next?1:-1);
        const auto count=fromArchive?archived.size():q.size();
        if(wanted<0||static_cast<std::size_t>(wanted)>=count)return {Result::NoNeighbour,-1,false};
        return {Result::Changed,wanted,fromArchive};
    }
    Result publish(){
        if(hold)return Result::Held;
        if(!preview)return Result::NoPreview;
        const auto slot=position(q,preview->queueToken);
        if(preview->queueToken!=0&&slot<0)return Result::StalePreview;
        live=preview;l=p;mode=Mode::Normal;archived.clear();
        if(slot>=0)after(static_cast<std::size_t>(slot));
        return Result::Changed;
    }
    void replace(const Queue& input,bool clear){
        if(live&&position(q,live->queueToken)>=0)archived=q;
        else if(!live||live->queueToken==0)archived.clear();
        q=input;
        for(auto& row:q)row.queueToken=newToken++;
        if(clear)setPreview(std::nullopt);
        cursor.reset();
    }
};
bool equal(const Item& a,const Item& b){
    return std::tie(a.id,a.title,a.slides,a.media,a.background,a.notes,a.queueToken)==
           std::tie(b.id,b.title,b.slides,b.media,b.background,b.notes,b.queueToken);
}
bool equal(const std::optional<Item>& a,const std::optional<Item>& b){
    return a.has_value()==b.has_value()&&(!a||equal(*a,*b));
}
Item make(unsigned serial,unsigned n){
    const auto serialText=std::to_wstring(serial);
    Item x{L"res-"+std::to_wstring(serial%3),L"title-"+serialText,{},L"",L"",L"private-"+serialText};
    if(n==0)x.media=L"not-opened.mp4";
    for(unsigned i=0;i<n;++i)x.slides.push_back(L"visible-"+serialText+L"-"+std::to_wstring(i));
    return x;
}
enum Op{Append,Duplicate,Reorder,Erase,Cursor,Prepare,Resource,PreviewSlide,Publish,NextItem,PrevItem,
    NextSlide,PrevSlide,Jump,Toggle,ChangeClear,Hold,Recover,Stop,Save,Open,Replace,Count};
constexpr std::array<const char*,Count> labels{{"append","duplicate","reorder","erase","cursor","prepare",
    "resource","preview-slide","publish","next-item","prev-item","next-slide","prev-slide","jump","toggle",
    "clear-on-step","hold","recover","stop","save","open","replace"}};
void verify(const Engine& e,const LiveQueue& nav,const Queue& actual,const Model& ref){
    MUST(actual.size()==ref.q.size());
    std::set<Token> seen;
    for(std::size_t i=0;i<actual.size();++i){
        MUST(equal(actual[i],ref.q[i]));
        MUST(actual[i].queueToken!=0);
        MUST(seen.insert(actual[i].queueToken).second);
    }
    MUST(equal(e.preview,ref.preview));
    MUST(equal(e.live,ref.live));
    MUST(e.previewIndex==ref.p);
    MUST(e.liveIndex==ref.l);
    MUST(e.pending==ref.hold);
    MUST(e.mode==ref.mode);
    MUST(e.clearOnSlideChange==ref.clearOnStep);
    MUST(e.paused()==(ref.mode==Mode::Black||ref.mode==Mode::Logo));
    auto text=ref.live&&ref.mode==Mode::Normal&&ref.l<ref.live->slides.size()?ref.live->slides[ref.l]:L"";
    MUST(e.text()==text);
    MUST(e.text().find(L"private-")==std::wstring::npos);
    MUST(nav.availability(e,actual,Step::Next)==std::get<0>(ref.seek(Step::Next)));
    MUST(nav.availability(e,actual,Step::Previous)==std::get<0>(ref.seek(Step::Previous)));
}
void run(unsigned seed,unsigned steps,std::array<unsigned,Count>& operations,std::array<unsigned,7>& results,std::array<unsigned,2>& extra){
    std::mt19937 prng(seed);
    auto r=[&](unsigned upper){return prng()%upper;};
    Engine e;
    LiveQueue nav;
    Queue q,actualSaved;
    Model ref;
    unsigned created=0;
    auto fixture=[&](){return make(++created,r(6));};
    auto count=[&](Result status){++results[static_cast<unsigned>(status)];return status;};
    for(unsigned t=0;t<steps;++t){
        const auto op=static_cast<Op>(r(Count));
        ++operations[op];
        const auto at=static_cast<std::size_t>(r(static_cast<unsigned>(q.size()+2)));
        try{
            switch(op){
            case Append:{
                auto row=fixture();row.queueToken=ref.newToken++;
                MUST(nav.append(q,row)==ref.q.size());ref.q.push_back(row);break;
            }
            case Duplicate:
                if(at<ref.q.size()){
                    auto copy=ref.q[at];copy.queueToken=ref.newToken++;
                    MUST(nav.duplicate(q,at)==at+1);
                    ref.q.insert(ref.q.begin()+at+1,std::move(copy));
                }else MUST(!nav.duplicate(q,at));
                break;
            case Reorder:
                if(at+1<q.size()){std::swap(q[at],q[at+1]);std::swap(ref.q[at],ref.q[at+1]);}
                break;
            case Erase:
                if(at<q.size()){q.erase(q.begin()+at);ref.q.erase(ref.q.begin()+at);}
                break;
            case Cursor:
                ref.cursor=at<q.size()?std::optional<Token>{q[at].queueToken}:std::nullopt;break;
            case Prepare:{
                const auto slot=ref.cursor?ref.position(ref.q,*ref.cursor):-1;
                if(slot>=0){e.prepare(q[static_cast<std::size_t>(slot)]);ref.setPreview(ref.q[slot]);}
                break;
            }
            case Resource:{auto resource=fixture();e.prepare(resource);ref.setPreview(resource);break;}
            case PreviewSlide:{
                const auto wanted=static_cast<std::size_t>(r(10));
                e.previewJump(wanted);
                if(ref.preview)ref.p=std::min(wanted,ref.preview->slides.empty()?0:ref.preview->slides.size()-1);
                break;
            }
            case Publish:MUST(nav.goLive(e,q)==count(ref.publish()));break;
            case NextItem: case PrevItem:{
                const auto step=op==NextItem?Step::Next:Step::Previous;
                const auto [status,index,old]=ref.seek(step);
                MUST(nav.move(e,q,step)==count(status));
                if(status==Result::Changed){
                    if(old)++extra[0];
                    ref.live=old?ref.archived[index]:ref.q[index];ref.l=0;ref.mode=Mode::Normal;
                    if(!old)ref.after(static_cast<std::size_t>(index));
                }
                break;
            }
            case NextSlide:e.next();ref.finiteMove(ref.l+1);break;
            case PrevSlide:e.previous();if(ref.l>0)ref.finiteMove(ref.l-1);break;
            case Jump:{const auto slide=r(12);e.jump(slide);ref.finiteMove(slide);break;}
            case Toggle:{
                const auto kind=static_cast<Mode>(1+r(3));e.toggle(kind);
                if(ref.live)ref.mode=ref.mode==kind?Mode::Normal:kind;
                break;
            }
            case ChangeClear:e.clearOnSlideChange=ref.clearOnStep=!ref.clearOnStep;break;
            case Hold:e.disconnect();ref.hold=true;break;
            case Recover:{
                const bool ordinaryRecovery=r(3)==0;
                const bool opMonitor=!ordinaryRecovery&&r(2)!=0,stage=!ordinaryRecovery&&r(2)!=0,primary=r(2)!=0,ack=ordinaryRecovery||r(2)!=0;
                const bool allowed=ref.hold&&!opMonitor&&!stage&&(!primary||ack);
                MUST(e.recover(opMonitor,stage,primary,ack)==allowed);
                if(allowed)ref.hold=false;
                break;
            }
            case Stop:e.stop();ref.live.reset();ref.l=0;ref.mode=Mode::Normal;break;
            case Save:
                actualSaved=q;ref.saved=ref.q;++ref.saves;break;
            case Open:
                if(ref.saves){
                    ++extra[1];
                    const bool clear=r(2)!=0;
                    nav.replace(e,q,actualSaved,clear);ref.replace(ref.saved,clear);
                    for(const auto& item:q)MUST(std::none_of(actualSaved.begin(),actualSaved.end(),
                       [&](const Item& old){return item.queueToken==old.queueToken;}));
                }
                break;
            case Replace:{
                const bool clear=r(2)!=0;
                const auto n=r(8);
                Queue incoming;for(unsigned i=0;i<n;++i)incoming.push_back(fixture());
                nav.replace(e,q,incoming,clear);ref.replace(incoming,clear);
                break;
            }
            default:throw std::runtime_error("unknown operation");
            }
            verify(e,nav,q,ref);
        }catch(const std::exception& why){
            std::cerr<<"seed="<<seed<<" step="<<t<<" operation="<<labels[op]<<" assertion="<<why.what()
                <<" rows="<<q.size()<<" held="<<e.pending<<'\n';
            throw;
        }
    }
}
int main(){
    std::array<unsigned,Count> operations{};
    std::array<unsigned,7> results{};
    std::array<unsigned,2> extra{};
    constexpr unsigned seedRoot=0xDEC18,seedCount=64,steps=4000;
    std::cout<<"seedRoot="<<seedRoot<<", seeds="<<seedCount<<", steps="<<steps<<'\n';
    try{
        for(unsigned i=0;i<seedCount;++i)run(seedRoot+i*7919u,steps,operations,results,extra);
        for(unsigned i=0;i<operations.size();++i)MUST(operations[i]>0);
        for(auto hits:results)MUST(hits>0);
        for(auto hits:extra)MUST(hits>0);
    }catch(...){return 1;}
    std::cout<<"randomized Live queue passed "<<seedCount*steps<<" transitions. Result hits:";
    for(auto hits:results)std::cout<<' '<<hits;
    std::cout<<" | stale-schedule Live navigation "<<extra[0]<<"; memory schedule reopens "<<extra[1]<<"\n";
}
