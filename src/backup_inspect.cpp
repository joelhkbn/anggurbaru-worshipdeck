#include "backup_inspect.hpp"
#include "restore_assets.hpp"
#include "sqlite3.h"
#include "miniz.h"
#include <windows.h>
#include <bcrypt.h>
#include <array>
#include <cstdio>
#include <share.h>
#include <cstdlib>
#include <cstring>
#include <memory>
#include <limits>
#include <set>
#include <stdexcept>
#include <unordered_map>
#include <vector>

namespace abw {
namespace {
using namespace std;
constexpr uint64_t maxBytes=uint64_t{8}<<30, maxManifest=uint64_t{5}<<20, maxDb=uint64_t{64}<<20;
constexpr unsigned maxFiles=20000;

[[noreturn]] void bad(const char* s){throw runtime_error(s);}
void check(bool b,const char* s){if(!b)bad(s);}
constexpr size_t zipAllocationLimit=size_t{32}<<20;
void* zipAlloc(void*,size_t count,size_t size){
    return size&&count>zipAllocationLimit/size?nullptr:malloc(count*size);
}
void* zipRealloc(void*,void* ptr,size_t count,size_t size){
    return size&&count>zipAllocationLimit/size?nullptr:realloc(ptr,count*size);
}
void zipFree(void*,void* ptr){free(ptr);}
struct Zip {
    unique_ptr<FILE,decltype(&fclose)> file;
    mz_zip_archive zip{};
    explicit Zip(const filesystem::path& p):file(_wfsopen(p.c_str(),L"rb",_SH_DENYWR),&fclose){
        check(bool(file),"Berkas backup tidak dapat dibuka.");
        zip.m_pAlloc=zipAlloc;zip.m_pRealloc=zipRealloc;zip.m_pFree=zipFree;
        check(mz_zip_reader_init_cfile(&zip,file.get(),0,0),"ZIP backup tidak valid.");
    }
    ~Zip(){mz_zip_reader_end(&zip);}
};
struct Hash {
    BCRYPT_ALG_HANDLE alg{};
    BCRYPT_HASH_HANDLE hash{};
    vector<UCHAR> work;
    ~Hash(){if(hash)BCryptDestroyHash(hash);if(alg)BCryptCloseAlgorithmProvider(alg,0);}
    void open(){
        DWORD n=0, len=0;
        check(BCryptOpenAlgorithmProvider(&alg,BCRYPT_SHA256_ALGORITHM,nullptr,0)>=0 &&
              BCryptGetProperty(alg,BCRYPT_OBJECT_LENGTH,reinterpret_cast<PUCHAR>(&len),sizeof(len),&n,0)>=0,
              "SHA-256 gagal dimulai.");
        work.resize(len);
        check(BCryptCreateHash(alg,&hash,work.data(),len,nullptr,0,0)>=0,"SHA-256 gagal dimulai.");
    }
    string finish(){
        array<UCHAR,32> digest{};
        check(BCryptFinishHash(hash,digest.data(),static_cast<ULONG>(digest.size()),0)>=0,"SHA-256 gagal dibaca.");
        static constexpr char digits[]="0123456789abcdef";
        string out;out.reserve(64);
        for(auto b:digest){out+=digits[b>>4];out+=digits[b&15];}
        return out;
    }
};
struct Entry {unsigned index;uint64_t size;};
struct ManifestEntry {string path,digest;uint64_t size;};
struct Sink {
    Hash hash;
    uint64_t expected,read=0;
    vector<unsigned char>* memory;
};
size_t emit(void* raw,mz_uint64 ofs,const void* p,size_t n) noexcept{
    auto& s=*static_cast<Sink*>(raw);
    if(ofs!=s.read||n>s.expected-s.read||n>(numeric_limits<ULONG>::max)())return 0;
    if(BCryptHashData(s.hash.hash,static_cast<PUCHAR>(const_cast<void*>(p)),static_cast<ULONG>(n),0)<0)return 0;
    if(s.memory&&n)memcpy(s.memory->data()+static_cast<size_t>(ofs),p,n);
    s.read+=n;
    return n;
}
string stream(Zip& zip,const Entry& entry,vector<unsigned char>* memory=nullptr){
    Sink sink{{},entry.size,0,memory};sink.hash.open();
    if(memory)memory->resize(static_cast<size_t>(entry.size));
    check(mz_zip_reader_extract_to_callback(&zip.zip,entry.index,emit,&sink,0)&&sink.read==entry.size,
          "Ukuran atau isi ZIP backup tidak valid.");
    return sink.hash.finish();
}
bool safePath(const string& path){
    if(path.empty()||path.find_first_of("\\:")!=string::npos)return false;
    // Rust emits UTF-8 paths. Reject ill-formed UTF-8 and Windows aliases/trailing names.
    if(!MultiByteToWideChar(CP_UTF8,MB_ERR_INVALID_CHARS,path.data(),static_cast<int>(path.size()),nullptr,0))return false;
    for(unsigned char c:path)if(c<32||c==127)return false;
    size_t begin=0;
    while(begin<=path.size()){
        auto end=path.find('/',begin);
        auto part=path.substr(begin,end==string::npos?string::npos:end-begin);
        if(part.empty()||part=="."||part==".."||part.back()==' '||part.back()=='.'||
           part.find_first_of("<>\"|?*")!=string::npos)return false;
        string name=part.substr(0,part.find('.'));
        for(char& c:name)if(c>='a'&&c<='z')c=static_cast<char>(c-'a'+'A');
        if(name=="CON"||name=="PRN"||name=="AUX"||name=="NUL"||
           (name.size()==4&&(name.compare(0,3,"COM")==0||name.compare(0,3,"LPT")==0)&&name[3]>='1'&&name[3]<='9'))return false;
        if(end==string::npos)break;
        begin=end+1;
    }
    return true;
}
bool allowedResource(const string& p){
    return p.rfind("media/",0)==0||p.rfind("thumbnails/",0)==0||p.rfind("projects/",0)==0;
}

struct Database {
    unique_ptr<sqlite3,decltype(&sqlite3_close_v2)> db{nullptr,&sqlite3_close_v2};
    Database(){sqlite3* p=nullptr;auto rc=sqlite3_open(":memory:",&p);db.reset(p);check(rc==SQLITE_OK,"SQLite gagal dimulai.");}
};
struct Query {
    unique_ptr<sqlite3_stmt,decltype(&sqlite3_finalize)> q{nullptr,&sqlite3_finalize};
    Query(sqlite3* db,const char* sql){sqlite3_stmt* p=nullptr;auto rc=sqlite3_prepare_v2(db,sql,-1,&p,nullptr);q.reset(p);check(rc==SQLITE_OK,"Manifest atau database SQLite tidak valid.");}
    void bind(const vector<unsigned char>& bytes){
        check(sqlite3_bind_text(q.get(),1,reinterpret_cast<const char*>(bytes.data()),static_cast<int>(bytes.size()),SQLITE_TRANSIENT)==SQLITE_OK,"Manifest tidak dapat dibaca.");
    }
    bool row(){
        auto rc=sqlite3_step(q.get());check(rc==SQLITE_ROW||rc==SQLITE_DONE,"Manifest atau database SQLite tidak valid.");
        return rc==SQLITE_ROW;
    }
    string str(int c){
        check(sqlite3_column_type(q.get(),c)==SQLITE_TEXT,"Kolom manifest harus berupa teks.");
        const auto* p=reinterpret_cast<const char*>(sqlite3_column_text(q.get(),c));
        check(p!=nullptr,"Teks manifest tidak dapat dibaca.");
        string s(p,static_cast<size_t>(sqlite3_column_bytes(q.get(),c)));
        check(s.find('\0')==string::npos,"Teks manifest memuat karakter NUL.");
        return s;
    }
    int64_t number(int c){
        check(sqlite3_column_type(q.get(),c)==SQLITE_INTEGER,"Kolom manifest harus berupa bilangan bulat.");
        auto n=sqlite3_column_int64(q.get(),c);check(n>=0,"Bilangan manifest tidak boleh negatif.");
        return n;
    }
};
ManifestEntry declaration(Query& q,int base){
    auto path=q.str(base),digest=q.str(base+1);
    check(safePath(path),"Path di manifest tidak aman.");
    check(digest.size()==64&&digest.find_first_not_of("0123456789abcdef")==string::npos,"Format SHA-256 di manifest tidak valid.");
    return {path,digest,static_cast<uint64_t>(q.number(base+2))};
}
int progress(void* ptr){
    auto& budget=*static_cast<unsigned*>(ptr);
    if(!budget)return 1;
    --budget;return 0;
}
void integrity(vector<unsigned char>& dbBytes,int64_t version){
    Database read;
    auto db=read.db.get();
    const auto len=static_cast<sqlite3_int64>(dbBytes.size());
    check(len>=100&&memcmp(dbBytes.data(),"SQLite format 3\0",16)==0,"Header basis data backup tidak valid.");
    // SQLite backup snapshots contain committed pages, but can retain WAL mode bytes.
    // In-memory deserialize cannot open a sidecar WAL. Normalize only this verified RAM copy.
    if(dbBytes[18]==2&&dbBytes[19]==2){dbBytes[18]=1;dbBytes[19]=1;}
    check(sqlite3_deserialize(db,"main",dbBytes.data(),len,len,SQLITE_DESERIALIZE_READONLY)==SQLITE_OK,
          "Basis data backup tidak dapat dibaca.");
    check(sqlite3_db_config(db,SQLITE_DBCONFIG_TRUSTED_SCHEMA,0,nullptr)==SQLITE_OK&&
          sqlite3_db_config(db,SQLITE_DBCONFIG_DEFENSIVE,1,nullptr)==SQLITE_OK,
          "Mode pemeriksaan aman SQLite tidak tersedia.");
    unsigned budget=100000;
    sqlite3_progress_handler(db,1000,progress,&budget); // 100M VM operations, not an unbounded integrity scan.
    Query iq(db,"PRAGMA integrity_check(1)");
    check(iq.row()&&iq.str(0)=="ok"&&!iq.row(),"Integrity check SQLite gagal.");
    Query fk(db,"PRAGMA foreign_key_check");
    check(!fk.row(),"Backup memuat referensi database yang putus.");
    Query versionQuery(db,"SELECT coalesce(max(version),0) FROM schema_migrations");
    check(versionQuery.row()&&versionQuery.number(0)==version,"Schema database tidak sama dengan manifest.");
}
}

static BackupInspection inspectImpl(const filesystem::path& path,int64_t supportedSchema,vector<unsigned char>* databaseOnly,VerifiedAssets* assets){
    Zip zip(path);
    auto count=mz_zip_reader_get_num_files(&zip.zip);
    check(count<=maxFiles+2&&count>=2,"Jumlah entri ZIP di luar batas.");
    unordered_map<string,Entry> entries;
    uint64_t total=0;
    for(unsigned i=0;i<count;++i){
        mz_zip_archive_file_stat stat{};
        check(mz_zip_reader_file_stat(&zip.zip,i,&stat),"Entri ZIP tidak valid.");
        const auto length=mz_zip_reader_get_filename(&zip.zip,i,nullptr,0);
        check(length>1&&length<=65536,"Nama entri ZIP tidak valid.");
        string name(length,'\0');
        check(mz_zip_reader_get_filename(&zip.zip,i,name.data(),length)==length,"Nama entri ZIP tidak dapat dibaca.");
        name.pop_back();
        check(safePath(name)&&!stat.m_is_directory&&!stat.m_is_encrypted&&stat.m_is_supported&&
              ((stat.m_external_attr>>16)&0170000)!=0120000,"Entri ZIP tidak aman atau tidak didukung.");
        check(stat.m_uncomp_size<=maxBytes-total,"Ukuran ZIP setelah dekompresi melebihi batas.");
        total+=stat.m_uncomp_size;
        check(entries.emplace(name,Entry{i,stat.m_uncomp_size}).second,"Entri ZIP duplikat.");
    }
    const auto manifest=entries.find("manifest.json");
    check(manifest!=entries.end()&&manifest->second.size&&manifest->second.size<=maxManifest,"Manifest hilang atau terlalu besar.");
    vector<unsigned char> json;
    stream(zip,manifest->second,&json);
    Database db;
    Query root(db.db.get(),R"(SELECT json_type(?1),?1->>'format_version',?1->>'app_version',?1->>'created_at',
      ?1->>'kind',?1->>'app_schema_version',json_type(?1,'$.database'),json_type(?1,'$.files'),
      ?1->>'$.database.path',?1->>'$.database.sha256',?1->>'$.database.size_bytes'
      WHERE json_valid(?1))");
    root.bind(json);
    check(root.row()&&root.str(0)=="object"&&root.number(1)==1,"Format backup bukan versi 1.");
    Query duplicate(db.db.get(),R"(SELECT count(*) FROM (
        SELECT 1 FROM json_tree(?1) WHERE typeof(key)='text' GROUP BY parent,key HAVING count(*)>1))");
    duplicate.bind(json);
    check(duplicate.row()&&duplicate.number(0)==0,"Manifest memiliki kunci ganda.");
    BackupInspection out;
    out.appVersion=root.str(2);out.createdAt=root.str(3);out.kind=root.str(4);out.appSchemaVersion=root.number(5);
    check(out.appSchemaVersion<=supportedSchema,"Backup dibuat oleh versi schema yang lebih baru.");
    check(root.str(6)=="object"&&root.str(7)=="array","Daftar file atau database tidak valid.");
    auto dbManifest=declaration(root,8);
    check(dbManifest.path=="library.db","Database utama tidak ditemukan pada manifest.");
    vector<ManifestEntry> declared;
    Query files(db.db.get(),R"(SELECT value->>'path',value->>'sha256',value->>'size_bytes' FROM json_each(?1,'$.files'))");
    files.bind(json);
    set<string> seen{"manifest.json","library.db"};
    while(files.row()){
        auto item=declaration(files,0);
        check(allowedResource(item.path)&&seen.insert(item.path).second&&declared.size()<maxFiles,
              "Entri file manifest duplikat atau di luar folder pustaka.");
        declared.push_back(move(item));
    }
    check(entries.size()==seen.size(),"Daftar isi ZIP tidak cocok dengan manifest.");
    const auto verify=[&](const ManifestEntry& expected,vector<unsigned char>* memory=nullptr){
        const auto entry=entries.find(expected.path);
        check(entry!=entries.end()&&entry->second.size==expected.size,"Ukuran entri ZIP tidak sama dengan manifest.");
        check(stream(zip,entry->second,memory)==expected.digest,"Checksum SHA-256 backup tidak cocok.");
        out.bytesVerified+=expected.size;
    };
    if(databaseOnly){
        if(!assets)check(declared.empty(),"Restore ini belum mendukung paket backup yang berisi media, thumbnail, atau proyek.");
        check(dbManifest.size<=maxDb,"Basis data terlalu besar untuk restore aman ini.");
    }
    if(assets){
        check(declared.size()<=256,"Paket lebih dari 256 berkas belum didukung.");
        uint64_t bytes=0;
        for(const auto& i:declared){
            check(i.path.rfind("media/",0)==0||i.path.rfind("thumbnails/",0)==0,"Paket mencakup proyek terpisah yang belum didukung.");
            check(i.size<=(uint64_t{64}<<20)-bytes,"Media cadangan melebihi batas 64 MiB.");
            bytes+=i.size;
        }
    }
    vector<unsigned char> rawDb;
    verify(dbManifest,dbManifest.size<=maxDb?&rawDb:nullptr);
    if(dbManifest.size<=maxDb){integrity(rawDb,out.appSchemaVersion);out.databaseIntegrityChecked=true;}
    for(const auto& item:declared){
        if(assets){
            VerifiedAssetEntry result{item.path,item.digest,{}};
            verify(item,&result.bytes);assets->push_back(move(result));
        }else verify(item);
        ++out.filesVerified;
    }
    if(databaseOnly)*databaseOnly=move(rawDb);
    return out;
}
BackupInspection inspectLegacyBackup(const filesystem::path& path,int64_t supportedSchema){
    return inspectImpl(path,supportedSchema,nullptr,nullptr);
}
BackupInspection readVerifiedDatabaseOnly(const filesystem::path& path,int64_t supportedSchema,vector<unsigned char>& bytes){
    return inspectImpl(path,supportedSchema,&bytes,nullptr);
}
BackupInspection readVerifiedMediaSlice(const filesystem::path& path,int64_t supportedSchema,
                                        vector<unsigned char>& bytes,VerifiedAssets& assets){
    return inspectImpl(path,supportedSchema,&bytes,&assets);
}
}