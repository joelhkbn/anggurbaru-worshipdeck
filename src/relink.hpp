#pragma once
#include "engine.hpp"
#include <windows.h>
#include <filesystem>

namespace abw::relink {
enum class Field { Media, Background };
enum class Kind { Unknown, Image, Video, Audio };
enum class Status { Invalid, Missing, Readable };
inline Kind kind(const std::wstring& path){
    const auto* p=wcsrchr(path.c_str(),L'.');
    if(!p)return Kind::Unknown;
    const auto eq=[p](const wchar_t* ext){return CompareStringOrdinal(p,-1,ext,-1,TRUE)==CSTR_EQUAL;};
    if(eq(L".png")||eq(L".jpg")||eq(L".jpeg")||eq(L".bmp")||eq(L".webp"))return Kind::Image;
    if(eq(L".mp4"))return Kind::Video;
    if(eq(L".mp3")||eq(L".wav"))return Kind::Audio;
    return Kind::Unknown;
}
inline bool contains(const std::filesystem::path& root,const std::filesystem::path& path){
    if(root.empty())return false;
    const auto normal=root.lexically_normal();
    auto k=path.begin();
    for(const auto& part:normal){
        if(part.empty())continue;
        if(k==path.end()||CompareStringOrdinal(part.c_str(),-1,k->c_str(),-1,TRUE)!=CSTR_EQUAL)return false;
        ++k;
    }
    return true;
}
inline Status status(const std::wstring& raw,const std::vector<std::filesystem::path>& excluded){
    // Drive-qualified paths only; no UNC, device names, stream syntax, or traversal.
    if(raw.size()<4||raw.find(L':',2)!=std::wstring::npos||raw[1]!=L':'||raw[2]!=L'\\'||
       !((raw[0]>=L'A'&&raw[0]<=L'Z')||(raw[0]>=L'a'&&raw[0]<=L'z')))return Status::Invalid;
    const std::filesystem::path p(raw);
    for(const auto& x:p.relative_path())
        if(x.empty()||x==L"."||x==L".."||x.native().back()==L'.'||x.native().back()==L' ')return Status::Invalid;
    if(GetDriveTypeW(p.root_path().c_str())!=DRIVE_FIXED)return Status::Invalid;
    for(const auto& root:excluded)if(contains(root,p))return Status::Invalid;
    auto cursor=p.root_path();
    for(const auto& part:p.relative_path()){
        cursor/=part;
        const auto a=GetFileAttributesW(cursor.c_str());
        if(a==INVALID_FILE_ATTRIBUTES){
            const auto error=GetLastError();
            return error==ERROR_FILE_NOT_FOUND||error==ERROR_PATH_NOT_FOUND?Status::Missing:Status::Invalid;
        }
        if((a&FILE_ATTRIBUTE_REPARSE_POINT)!=0)return Status::Invalid;
        if(((a&FILE_ATTRIBUTE_DIRECTORY)!=0)==(cursor==p))return Status::Invalid;
    }
    const auto f=CreateFileW(p.c_str(),FILE_READ_ATTRIBUTES|FILE_READ_DATA,
        FILE_SHARE_READ|FILE_SHARE_WRITE|FILE_SHARE_DELETE,nullptr,OPEN_EXISTING,FILE_FLAG_OPEN_REPARSE_POINT,nullptr);
    if(f==INVALID_HANDLE_VALUE)return Status::Invalid;
    BY_HANDLE_FILE_INFORMATION fi{};
    const bool ok=GetFileInformationByHandle(f,&fi)&&
        !(fi.dwFileAttributes&(FILE_ATTRIBUTE_REPARSE_POINT|FILE_ATTRIBUTE_DIRECTORY));
    CloseHandle(f);
    return ok?Status::Readable:Status::Invalid;
}
inline std::wstring& path(Item& item,Field field){return field==Field::Media?item.media:item.background;}
inline const std::wstring& path(const Item& item,Field field){return field==Field::Media?item.media:item.background;}
inline Kind eligible(const Item& item,Field field,const std::vector<std::filesystem::path>& excluded){
    if(!item.queueToken||item.imageOwner)return Kind::Unknown;
    const auto& source=path(item,field);
    const auto type=kind(source);
    if(type==Kind::Unknown||(field==Field::Background&&type==Kind::Audio))return Kind::Unknown;
    return status(source,excluded)==Status::Missing?type:Kind::Unknown;
}
inline bool apply(Item& item,Field field,const std::wstring& expected,const std::wstring& replacement,
                  const std::vector<std::filesystem::path>& excluded){
    const auto old=eligible(item,field,excluded);
    auto& value=path(item,field);
    if(value!=expected||old==Kind::Unknown||kind(replacement)!=old||status(replacement,excluded)!=Status::Readable)return false;
    value=replacement;
    return true;
}
}
