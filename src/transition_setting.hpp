#pragma once
#include "transition_present.hpp"
#include <filesystem>
#include <fstream>
#include <string_view>
#include <objbase.h>

namespace abw::transition {
inline std::filesystem::path settingPath(const std::filesystem::path& profile){
    return profile/L"transition-v1.txt";
}
inline Setting loadSetting(const std::filesystem::path& profile){
    std::ifstream stream(settingPath(profile),std::ios::binary);
    char text[5]{};
    stream.read(text,sizeof text);
    if(stream.gcount()==4&&!stream.bad()&&std::string_view(text,4)=="fade") return {Kind::Fade,350};
    return {};
}
inline bool saveSetting(const std::filesystem::path& profile,Kind kind){
    GUID id{}; wchar_t suffix[39]{};
    if(FAILED(CoCreateGuid(&id))||!StringFromGUID2(id,suffix,39)) return false;
    const auto path=settingPath(profile), pending=profile/(std::wstring(L".transition-")+suffix+L".tmp");
    const auto file=CreateFileW(pending.c_str(),GENERIC_WRITE,0,nullptr,CREATE_NEW,FILE_ATTRIBUTE_NORMAL,nullptr);
    if(file==INVALID_HANDLE_VALUE) return false;
    const char* value=kind==Kind::Fade?"fade":"cut";
    const auto len=kind==Kind::Fade?4u:3u;
    DWORD written{};
    const bool stored=WriteFile(file,value,len,&written,nullptr)&&written==len&&FlushFileBuffers(file);
    const bool closed=CloseHandle(file)!=0;
    if(stored&&closed&&MoveFileExW(pending.c_str(),path.c_str(),MOVEFILE_REPLACE_EXISTING|MOVEFILE_WRITE_THROUGH)) return true;
    DeleteFileW(pending.c_str());
    return false;
}
}