#pragma once
#include "engine.hpp"
#include <algorithm>
#include <stdexcept>

namespace abw {
enum class LiveItemStep { Previous, Next };
enum class LiveQueueResult { Changed, NoLive, NotInSchedule, NoNeighbour, Held, NoPreview, StalePreview };

// UI-owned session navigation. Schedule occurrence tokens are independent
// of SQLite song/item IDs, and survive reorder while distinguishing duplicates.
class LiveQueue {
    using Queue=std::vector<Item>;
    std::uint64_t serial=0;
    Queue previousLiveSchedule;
    std::uint64_t token(){
        if(serial==UINT64_MAX)throw std::overflow_error("schedule token space exhausted");
        return ++serial;
    }
    static auto find(const Queue& queue,std::uint64_t id){
        return std::find_if(queue.begin(),queue.end(),[id](const Item& x){
            return id!=0 && x.queueToken==id;
        });
    }
    static void installPreview(Engine& engine,const Queue& current,std::uint64_t installed){
        auto next=find(current,installed);
        if(next==current.end())return;
        engine.clearPreview();
        if(++next!=current.end())engine.prepare(*next);
    }
    static LiveQueueResult adjacent(const Engine& engine,const Queue& queue,
                                    LiveItemStep step,const Item*& result){
        if (engine.pending)return LiveQueueResult::Held;
        if (!engine.live)return LiveQueueResult::NoLive;
        auto at=find(queue,engine.live->queueToken);
        if(at==queue.end())return LiveQueueResult::NotInSchedule;
        if(step==LiveItemStep::Previous){
            if(at==queue.begin())return LiveQueueResult::NoNeighbour;
            --at;
        }else if(++at==queue.end())return LiveQueueResult::NoNeighbour;
        result=&*at;
        return LiveQueueResult::Changed;
    }
public:
    std::size_t append(Queue& current,Item item){
        item.queueToken=token();
        current.push_back(std::move(item));
        return current.size()-1;
    }
    std::optional<std::size_t> duplicate(Queue& current,std::size_t index){
        if(index>=current.size())return std::nullopt;
        Item item=current[index];
        item.queueToken=token();
        current.insert(current.begin()+index+1,std::move(item));
        return index+1;
    }
    void replace(Engine& engine,Queue& current,Queue incoming,bool clearPreviewOnReplace=false){
        for(auto& item:incoming)item.queueToken=token();
        if(engine.live && find(current,engine.live->queueToken)!=current.end())
            previousLiveSchedule=std::move(current);
        else if(!engine.live || engine.live->queueToken==0)
            previousLiveSchedule.clear();
        current=std::move(incoming);
        if(clearPreviewOnReplace)engine.clearPreview(); // Rust policy; C++ V2 preserves Preview by default.
    }
    LiveQueueResult goLive(Engine& engine,const Queue& current){
        if(engine.pending)return LiveQueueResult::Held;
        if(!engine.preview)return LiveQueueResult::NoPreview;
        const auto id=engine.preview->queueToken;
        if(id!=0 && find(current,id)==current.end())return LiveQueueResult::StalePreview;
        if(!engine.goLive())return LiveQueueResult::NoPreview;
        previousLiveSchedule.clear();
        if(id!=0)installPreview(engine,current,id);
        return LiveQueueResult::Changed;
    }
    LiveQueueResult availability(const Engine& engine,const Queue& current,LiveItemStep step)const{
        const Item* ignored=nullptr;
        auto status=adjacent(engine,current,step,ignored);
        if(status==LiveQueueResult::NotInSchedule)
            status=adjacent(engine,previousLiveSchedule,step,ignored);
        return status;
    }
    LiveQueueResult move(Engine& engine,const Queue& current,LiveItemStep step){
        const Item* target=nullptr;
        const auto here=adjacent(engine,current,step,target);
        const auto status=here==LiveQueueResult::NotInSchedule
            ?adjacent(engine,previousLiveSchedule,step,target):here;
        if(status!=LiveQueueResult::Changed)return status;
        const auto id=target->queueToken;
        if(!engine.goLiveItem(*target))return LiveQueueResult::Held;
        if(here==LiveQueueResult::Changed)installPreview(engine,current,id);
        return LiveQueueResult::Changed;
    }
};
}
