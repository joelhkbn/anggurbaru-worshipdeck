#pragma once
#include <algorithm>
#include <string>
#include <string_view>

namespace abw {
struct SlideSection {
    std::wstring type, label;
    bool operator==(const SlideSection& other) const { return type==other.type && label==other.label; }
};
inline std::wstring_view sectionTypeForWire(const SlideSection& section) noexcept {
    // Rust-compatible legacy format requires a type even when we have no label.
    return section.type.empty()?std::wstring_view(L"verse"):std::wstring_view(section.type);
}
inline std::wstring operatorSection(const SlideSection& section,bool song=true) {
    auto label=section.label;
    for(auto& ch:label)if(ch<32||ch==127)ch=L' ';
    auto first=label.find_first_not_of(L' ');
    if(first!=std::wstring::npos){
        label=label.substr(first,label.find_last_not_of(L' ')-first+1);
        auto lower=label; for(auto& c:lower)if(c>=L'A'&&c<=L'Z')c+=L'a'-L'A';
        auto translate=[&](std::wstring_view key,const wchar_t* human) {
            if(lower.compare(0,key.size(),key)!=0)return false;
            auto tail=label.substr(key.size());
            if(tail.find_first_not_of(L" 0123456789")!=std::wstring::npos)return false;
            auto n=tail.find_first_not_of(L' ');
            label=human;
            if(n!=std::wstring::npos){label+=L' ';label+=tail.substr(n);}
            return true;
        };
        const bool number=label.find_first_not_of(L"0123456789")==std::wstring::npos;
        if(song&&section.type==L"verse"){
            if(number)label=L"Bait "+label;else (void)translate(L"verse",L"Bait");
        }
        if(song&&section.type==L"chorus"){
            if(number)label=L"Reff "+label;else (void)(translate(L"chorus",L"Reff")||translate(L"refrain",L"Reff"));
        }
        if(label.size()>48){if(label[47]>=0xd800&&label[47]<=0xdbff)label.resize(47);else label.resize(48);label+=L"\u2026";}
        return label;
    }
    // An unlabelled verse is the default in both legacy writers. Don't infer Bait.
    if(!song)return {};
    if(section.type==L"chorus")return L"Reff";
    if(section.type==L"pre_chorus")return L"Pre-chorus";
    if(section.type==L"bridge")return L"Bridge";
    if(section.type==L"intro")return L"Intro";
    if(section.type==L"ending")return L"Ending";
    if(section.type==L"tag")return L"Tag";
    return {};
}
}
