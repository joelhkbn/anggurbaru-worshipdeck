#pragma once
#include "engine.hpp"
#include <windows.h>
#include <algorithm>
#include <map>
#include <set>
#include <functional>
#include <string_view>

namespace abw::remote_owner {
enum class Kind { Song, Background };
struct Label { Kind kind; std::string title; };
constexpr std::size_t maxEntries=128, maxTitleBytes=160;

inline std::string wireLabel(const std::wstring& title) {
    // Labels are the only catalog strings serialized. Never send what looks
    // like a file location/URI, newlines, control chars, or a split UTF-8 rune.
    if(title.find(L'\0')!=std::wstring::npos || title.find(L":\\")!=std::wstring::npos ||
       title.find(L":/")!=std::wstring::npos ||
       title.find(L"\\\\")!=std::wstring::npos || title.find(L"//")!=std::wstring::npos)return {};
    auto text=title.substr(0,maxTitleBytes);
    if(title.size()>text.size()&&!text.empty()&&text.back()>=0xd800&&text.back()<=0xdbff)text.pop_back();
    for(auto& c:text)if(c<32||c==127)c=L' ';
    const auto first=text.find_first_not_of(L' ');
    if(first==std::wstring::npos)return {};
    text=text.substr(first,text.find_last_not_of(L' ')-first+1);
    const int need=WideCharToMultiByte(CP_UTF8,WC_ERR_INVALID_CHARS,text.data(),static_cast<int>(text.size()),nullptr,0,nullptr,nullptr);
    if(need<=0)return {};
    std::string out(need,'\0');
    if(WideCharToMultiByte(CP_UTF8,WC_ERR_INVALID_CHARS,text.data(),static_cast<int>(text.size()),out.data(),need,nullptr,nullptr)!=need)return {};
    if(out.size()>maxTitleBytes){
        auto end=maxTitleBytes;
        while(end&&((static_cast<unsigned char>(out[end])&0xc0)==0x80))--end;
        out.resize(end);
    }
    return out;
}
inline bool safeImagePath(std::wstring input,
                          const std::function<unsigned(const std::wstring&)>& drive,
                          const std::function<DWORD(const std::wstring&)>& attributes) {
    // Check the syntax before making any filesystem query. UNC, device paths,
    // mapped shares, ADS, traversals, junctions, and offline placeholders fail closed.
    if(input.size()<7||input.size()>240||input.find(L'\0')!=std::wstring::npos)return false;
    for(auto& c:input)if(c==L'/')c=L'\\';
    const auto letter=input[0];
    if(!((letter>=L'a'&&letter<=L'z')||(letter>=L'A'&&letter<=L'Z'))||input[1]!=L':'||input[2]!=L'\\')return false;
    auto lower=[](std::wstring v){for(auto& c:v)if(c>=L'A'&&c<=L'Z')c+=L'a'-L'A';return v;};
    const auto dot=input.rfind(L'.');
    if(dot==std::wstring::npos)return false;
    const auto ext=lower(input.substr(dot));
    if(ext!=L".png"&&ext!=L".jpg"&&ext!=L".jpeg"&&ext!=L".bmp"&&ext!=L".gif")return false;
    std::vector<std::wstring> parts;
    for(std::size_t pos=3;pos<input.size();){
        const auto slash=input.find(L'\\',pos);
        auto part=input.substr(pos,slash-pos);
        if(part.empty()||part.back()==L'.'||part.back()==L' '||part.find_first_of(L":<>|?*\"")!=std::wstring::npos||
           std::any_of(part.begin(),part.end(),[](wchar_t c){return c<32;}))return false;
        const auto stem=lower(part.substr(0,part.find(L'.')));
        if(stem==L"con"||stem==L"prn"||stem==L"aux"||stem==L"nul"||
           (stem.size()==4&&(stem.substr(0,3)==L"com"||stem.substr(0,3)==L"lpt")))return false;
        parts.push_back(std::move(part));
        if(slash==std::wstring::npos)break;
        pos=slash+1;
    }
    if(parts.empty())return false;
    auto current=input.substr(0,3);
    if(drive(current)!=DRIVE_FIXED)return false;
    for(std::size_t i=0;i<parts.size();++i){
        if(i)current+=L'\\';
        current+=parts[i];
        const auto flags=attributes(current);
        constexpr DWORD unsafe=FILE_ATTRIBUTE_REPARSE_POINT|FILE_ATTRIBUTE_OFFLINE|FILE_ATTRIBUTE_DEVICE|0x00040000|0x00400000;
        if(flags==INVALID_FILE_ATTRIBUTES||(flags&unsafe))return false;
        if(!!(flags&FILE_ATTRIBUTE_DIRECTORY)!=(i+1<parts.size()))return false;
    }
    return true;
}
inline bool safeLocalImage(const std::wstring& path) {
    return safeImagePath(path,[](const auto& p){return GetDriveTypeW(p.c_str());},
                         [](const auto& p){return GetFileAttributesW(p.c_str());});
}
inline std::string arrangementOrder(const Item& item) {
    if(item.kind!=ItemKind::Song)return {};
    std::string out;
    std::string_view last;
    std::size_t sections=0;
    for(std::size_t i=0;i<item.slides.size();++i){
        const auto& tag=item.slideSection(i);
        std::string_view token;
        if(tag.type==L"verse" && tag.label.find_first_not_of(L" \r\n\t")!=std::wstring::npos)token="Bait";
        else if(tag.type==L"chorus")token="Reff";
        else if(tag.type==L"pre_chorus")token="Pre-reff";
        else if(tag.type==L"bridge")token="Bridge";
        else if(tag.type==L"intro")token="Intro";
        else if(tag.type==L"ending")token="Ending";
        else if(tag.type==L"tag")token="Tag";
        else return {}; // Do not invent labels or send source tag text.
        if(last==token)continue;
        last=token;
        if(++sections==3){out+=" / ...";break;}
        if(!out.empty())out+=" / ";
        out.append(token.data(),token.size());
    }
    return out;
}
inline std::string prefixArrangementLabel(const std::string& distinction,const std::string& title) {
    const std::string prefix=distinction+" \xC2\xB7 ";
    if(prefix.size()>=maxTitleBytes)return {};
    auto end=std::min(title.size(),maxTitleBytes-prefix.size());
    if(end<title.size())while(end&&(static_cast<unsigned char>(title[end])&0xc0)==0x80)--end;
    return prefix+title.substr(0,end);
}
class Catalog {
    struct Slot { Kind kind; Item snapshot; };
    std::vector<Slot> slots_;
    struct Target { std::wstring id,title; std::uint64_t occurrence; };
    std::optional<Target> expectedPreview_;
    void bindPreview(const Engine& engine) {
        if(engine.preview)expectedPreview_=Target{engine.preview->id,engine.preview->title,engine.preview->queueToken};
        else expectedPreview_.reset();
    }
    bool samePreview(const Engine& engine) const noexcept {
        return expectedPreview_&&engine.preview&&engine.preview->id==expectedPreview_->id&&
            engine.preview->title==expectedPreview_->title&&engine.preview->queueToken==expectedPreview_->occurrence;
    }
    static bool validSong(const Item& item) {
        return item.kind==ItemKind::Song&&item.queueToken==0&&item.media.empty()&&item.background.empty()&&
            std::any_of(item.slides.begin(),item.slides.end(),[](const auto& text){
                return text.find_first_not_of(L" \r\n\t")!=std::wstring::npos;
            });
    }
public:
    using EligibleImage=std::function<bool(const std::wstring&)>;
    void clear() noexcept { slots_.clear();expectedPreview_.reset(); }
    bool canSelect(std::size_t index,Kind kind) const noexcept {
        return index<slots_.size()&&slots_[index].kind==kind;
    }
    // This ID stays entirely with the desktop UI owner. Phone tokens resolve
    // to a vetted slot first; there is no query binding from the wire.
    std::optional<std::wstring> localId(std::size_t index,Kind kind) const {
        if(!canSelect(index,kind))return std::nullopt;
        return slots_[index].snapshot.id;
    }
    std::vector<Label> publish(std::vector<Item> songs,std::vector<Item> backgrounds,const Engine& engine,
                               const EligibleImage& eligible) {
        clear();bindPreview(engine);
        using Candidate=std::pair<Label,Item>;
        std::vector<Candidate> validSongs,validBackgrounds;
        auto add=[&](auto& source,auto& out,Kind kind){
            for(auto& item:source){
                if(item.id.empty()||(kind==Kind::Song?!validSong(item):
                    item.kind!=ItemKind::Background||!eligible(item.background)))continue;
                auto title=wireLabel(item.title);
                if(title.empty())continue;
                out.emplace_back(Label{kind,std::move(title)},std::move(item));
                if(out.size()==maxEntries)break;
            }
        };
        add(songs,validSongs,Kind::Song);
        add(backgrounds,validBackgrounds,Kind::Background);
        const auto bCount=std::min(validBackgrounds.size(),maxEntries-std::min(validSongs.size(),maxEntries/2));
        const auto sCount=std::min(validSongs.size(),maxEntries-bCount);
        std::vector<Label> labels;
        auto copy=[&](auto& source,std::size_t count){
            for(std::size_t i=0;i<count;++i){
                auto& entry=source[i];slots_.push_back({entry.first.kind,std::move(entry.second)});
                labels.push_back(std::move(entry.first));
            }
        };
        copy(validSongs,sCount);copy(validBackgrounds,bCount);
        // Rename wire labels only. Ordinals and their local Item snapshots stay put.
        using GroupKey=std::pair<Kind,std::string>;
        std::map<GroupKey,std::vector<std::size_t>> groups;
        std::set<GroupKey> reserved;
        for(std::size_t i=0;i<labels.size();++i){
            GroupKey key{labels[i].kind,labels[i].title};
            groups[key].push_back(i);
            reserved.insert(std::move(key));
        }
        for(auto& group:groups){
            auto& members=group.second;
            if(members.size()<2)continue;
            // Stable within the published catalogue, independent of displayed row order.
            std::stable_sort(members.begin(),members.end(),[&](auto a,auto b){
                return slots_[a].snapshot.id<slots_[b].snapshot.id;
            });
            std::vector<std::string> sections;
            for(auto i:members)sections.push_back(arrangementOrder(slots_[i].snapshot));
            for(std::size_t j=0;j<members.size();++j){
                auto ordinal=j+1;
                const auto& order=sections[j];
                auto title=!order.empty()&&std::count(sections.begin(),sections.end(),order)==1
                    ?prefixArrangementLabel(order,group.first.second):std::string{};
                while(title.empty()||reserved.count({group.first.first,title}))
                    title=prefixArrangementLabel("Versi "+std::to_string(ordinal++),group.first.second);
                reserved.insert({group.first.first,title});
                labels[members[j]].title=std::move(title);
            }
        }
        return labels;
    }
    template<class Prepare,class SetBackground>
    bool apply(std::size_t index,Kind kind,const std::vector<Item>& current,const Engine& engine,
               const EligibleImage& eligible,Prepare&& prepare,SetBackground&& setBackground) {
        if(!canSelect(index,kind)||engine.pending)return false;
        const auto& expected=slots_[index].snapshot;
        const auto match=std::find_if(current.begin(),current.end(),[&](const Item& item){return item.id==expected.id;});
        if(match==current.end()||match->title!=expected.title)return false;
        if(kind==Kind::Song) {
            if(!validSong(*match)||match->slides!=expected.slides||match->slideSections!=expected.slideSections)return false;
            prepare(*match);
            bindPreview(engine);
        }else{
            if(match->kind!=ItemKind::Background||match->background!=expected.background||!eligible(match->background)||
               !samePreview(engine)||!engine.preview->media.empty())return false;
            setBackground(match->background);
        }
        return true;
    }
};
}
