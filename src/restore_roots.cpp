#include "restore_roots.hpp"
#include "sqlite3.h"
#include <windows.h>
#include <fstream>
#include <memory>
#include <stdexcept>

namespace abw {
namespace {
namespace fs=std::filesystem;
void need(bool ok,const char* reason){if(!ok)throw std::runtime_error(reason);}
fs::path absoluteClean(fs::path p){
    need(p.is_absolute(),"Lokasi pustaka lama relatif atau tidak dapat dipastikan.");
    p=p.lexically_normal();
    if(p.filename().empty()&&p.has_relative_path())p=p.parent_path();
    return p;
}
fs::path extraRustRoot(const fs::path& where){
    auto attr=GetFileAttributesW(where.c_str());
    if(attr==INVALID_FILE_ATTRIBUTES){
        const auto error=GetLastError();
        need(error==ERROR_FILE_NOT_FOUND||error==ERROR_PATH_NOT_FOUND,
             "Akses konfigurasi pustaka Rust lama ditolak; tidak ada perubahan.");
        return {};
    }
    need(!(attr&(FILE_ATTRIBUTE_DIRECTORY|FILE_ATTRIBUTE_REPARSE_POINT)),"Lokasi konfigurasi Rust lama bukan file lokal biasa.");
    std::ifstream in(where,std::ios::binary);
    need(bool(in),"Konfigurasi pustaka Rust lama tidak dapat dibaca.");
    std::string bytes(64*1024+1,'\0');
    in.read(bytes.data(),static_cast<std::streamsize>(bytes.size()));
    const auto n=in.gcount();
    need(in.eof()&&!in.bad()&&n>0&&n<=64*1024,"Ukuran konfigurasi pustaka Rust lama tidak valid.");
    bytes.resize(static_cast<size_t>(n));
    need(MultiByteToWideChar(CP_UTF8,MB_ERR_INVALID_CHARS,bytes.data(),static_cast<int>(bytes.size()),nullptr,0)>0,
         "Konfigurasi pustaka Rust lama bukan UTF-8 yang valid.");
    sqlite3* raw{};
    const auto rc=sqlite3_open(":memory:",&raw);
    std::unique_ptr<sqlite3,decltype(&sqlite3_close_v2)> db(raw,sqlite3_close_v2);
    need(rc==SQLITE_OK,"Konfigurasi pustaka Rust lama tidak dapat diperiksa.");
    sqlite3_stmt* s{};
    const auto prepared=sqlite3_prepare_v2(raw,R"(SELECT json_extract(?1,'$.data_dir') WHERE
       json_valid(?1) AND json_type(?1)='object'
       AND (SELECT count(*) FROM json_each(?1) WHERE key='data_dir' AND type='text')=1
       AND (SELECT count(*) FROM json_each(?1) WHERE key='data_dir')=1)",-1,&s,nullptr);
    std::unique_ptr<sqlite3_stmt,decltype(&sqlite3_finalize)> query(s,sqlite3_finalize);
    need(prepared==SQLITE_OK&&sqlite3_bind_text(s,1,bytes.data(),static_cast<int>(bytes.size()),SQLITE_STATIC)==SQLITE_OK&&
         sqlite3_step(s)==SQLITE_ROW,"Lokasi pustaka Rust lama tidak valid; pemulihan dihentikan.");
    const auto* text=static_cast<const wchar_t*>(sqlite3_column_text16(s,0));
    const auto len=static_cast<size_t>(sqlite3_column_bytes16(s,0))/sizeof(wchar_t);
    need(text&&len>0,"Lokasi pustaka Rust lama kosong; pemulihan dihentikan.");
    std::wstring w(text,len);
    need(w.find(L'\0')==std::wstring::npos,"Lokasi pustaka Rust lama berisi karakter tidak sah.");
    return absoluteClean(w);
}
}
std::vector<fs::path> gatherProtectedRestoreRoots(const fs::path& roaming,const fs::path& local,
    const fs::path& active,const fs::path& sharedOverride){
    const auto root=absoluteClean(roaming);
    auto rust=root/L"id.anggurbaru.worshipdeck";
    std::vector<fs::path> roots{absoluteClean(active),rust,root/L"id.anggurbaru.worshipdeck.cpp"};
    if(!local.empty()){
        const auto localRoot=absoluteClean(local);
        roots.push_back(localRoot/L"id.anggurbaru.worshipdeck");
        roots.push_back(localRoot/L"id.anggurbaru.worshipdeck.cpp");
    }
    if(!sharedOverride.empty())roots.push_back(absoluteClean(sharedOverride));
    const auto relocated=extraRustRoot(rust/L"data-location.json");
    if(!relocated.empty())roots.push_back(relocated);
    return roots;
}
}
