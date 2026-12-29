#include "restore_execute.hpp"
#include "restore_assets.hpp"
#include <map>
#include <set>
#include "sqlite3.h"
#include <windows.h>
#include <objbase.h>
#include <memory>
#include <algorithm>
#include <cstring>
#include <utility>
#include <stdexcept>
#include <tuple>

namespace abw {
BackupInspection readVerifiedDatabaseOnly(const std::filesystem::path&,std::int64_t,
                                          std::vector<unsigned char>&);
RestorePlan planLegacyRestoreVerified(BackupInspection,const std::filesystem::path&,
    const std::wstring&,const std::vector<std::filesystem::path>&,std::int64_t);
std::filesystem::path validateManagedRestoreParent(const std::filesystem::path&,const std::wstring&,
    const std::vector<std::filesystem::path>&);
namespace {
using namespace std;
namespace fs=filesystem;
void check(bool ok,const char* error){if(!ok)throw runtime_error(error);}
struct Sql {
    unique_ptr<sqlite3,decltype(&sqlite3_close_v2)> ptr{nullptr,&sqlite3_close_v2};
    explicit Sql(const string& p){
        sqlite3* db=nullptr;
        const auto status=sqlite3_open_v2(p.c_str(),&db,SQLITE_OPEN_READWRITE|SQLITE_OPEN_CREATE,nullptr);
        ptr.reset(db);check(status==SQLITE_OK,"Basis data pemulihan tidak dapat dibuka.");
        check(sqlite3_db_config(db,SQLITE_DBCONFIG_TRUSTED_SCHEMA,0,nullptr)==SQLITE_OK &&
              sqlite3_db_config(db,SQLITE_DBCONFIG_DEFENSIVE,1,nullptr)==SQLITE_OK,
              "Proteksi SQLite tidak tersedia.");
    }
    sqlite3* handle(){return ptr.get();}
    void exec(const char* statement){
        check(sqlite3_exec(handle(),statement,nullptr,nullptr,nullptr)==SQLITE_OK,
             "Operasi SQLite pemulihan gagal.");
    }
};
struct Query{
    unique_ptr<sqlite3_stmt,decltype(&sqlite3_finalize)> ptr{nullptr,&sqlite3_finalize};
    Query(Sql& sql,const char* statement){
        sqlite3_stmt* q=nullptr;const auto rc=sqlite3_prepare_v2(sql.handle(),statement,-1,&q,nullptr);
        ptr.reset(q);check(rc==SQLITE_OK,"Pemeriksaan SQLite gagal.");
    }
    bool row(){
        const auto rc=sqlite3_step(ptr.get());check(rc==SQLITE_ROW||rc==SQLITE_DONE,"Pemeriksaan SQLite gagal.");
        return rc==SQLITE_ROW;
    }
    string text(int col=0){
        const auto* p=reinterpret_cast<const char*>(sqlite3_column_text(ptr.get(),col));
        return p?string(p,sqlite3_column_bytes(ptr.get(),col)):string{};
    }
    int64_t number(int col=0){return sqlite3_column_int64(ptr.get(),col);}
};
string normalizeSql(const string& sql){
    string out;char quote=0;
    for(char c:sql){
        if(quote){out+=c;if(c==quote)quote=0;}
        else if(c=='\''||c=='"'){out+=c;quote=c;}
        else if(c!=' '&&c!='\t'&&c!='\r'&&c!='\n')out+=c;
    }
    return out;
}
using Definition=tuple<string,string,string,string>;
vector<Definition> definitions(Sql& sql){
    Query q(sql,"SELECT type,name,tbl_name,sql FROM sqlite_schema ORDER BY type,name,tbl_name");
    vector<Definition> rows;
    while(q.row()){
        check(rows.size()<100,"Struktur SQLite backup tidak dikenali.");
        rows.emplace_back(q.text(),q.text(1),q.text(2),normalizeSql(q.text(3)));
    }
    return rows;
}
void schema1(Sql& s){
    s.exec("CREATE TABLE schema_migrations (version INTEGER PRIMARY KEY, applied_at TEXT NOT NULL);");
    s.exec(
#include "schema1.inc"
    );
}
void schema2(Sql& s){
    s.exec(
#include "schema2.inc"
    );
}
void exactSchema(Sql& sql,int64_t version){
    Sql expected(":memory:");schema1(expected);
    if(version==2)schema2(expected);
    check(definitions(sql)==definitions(expected),"Struktur database backup tidak cocok dengan versi resmi.");
    Query migrations(sql,"SELECT version FROM schema_migrations ORDER BY version");
    for(int i=1;i<=version;++i)check(migrations.row()&&migrations.number()==i,
                                  "Riwayat schema backup tidak lengkap.");
    check(!migrations.row(),"Riwayat schema backup tidak dikenali.");
}
int throttle(void* p){auto& ticks=*static_cast<unsigned*>(p);if(!ticks)return 1;--ticks;return 0;}
void safeDatabaseOnly(Sql& sql,int64_t version,uint64_t& songs,uint64_t& schedules){
    unsigned ticks=100000;
    sqlite3_progress_handler(sql.handle(),1000,throttle,&ticks);
    struct Reset {sqlite3* db;~Reset(){sqlite3_progress_handler(db,0,nullptr,nullptr);}} reset{sql.handle()};
    exactSchema(sql,version);
    Query integrity(sql,"PRAGMA integrity_check(1)");
    check(integrity.row()&&integrity.text()=="ok"&&!integrity.row(),"Integritas SQLite backup gagal.");
    Query fk(sql,"PRAGMA foreign_key_check");
    check(!fk.row(),"Relasi tabel SQLite backup rusak.");
    Query malformed(sql,R"(SELECT 1 FROM schedule_items WHERE NOT json_valid(snapshot_json)
        OR (audio_snapshot_json IS NOT NULL AND NOT json_valid(audio_snapshot_json))
        OR (background_snapshot_json IS NOT NULL AND NOT json_valid(background_snapshot_json))
        LIMIT 1)");
    check(!malformed.row(),"Snapshot jadwal backup bukan JSON yang valid.");
    Query invalidSnapshot(sql,R"(SELECT 1 FROM schedule_items WHERE
        json_type(snapshot_json) <> 'object'
        OR coalesce(json_type(snapshot_json,'$.type'),'null') <> 'text'
        OR json_extract(snapshot_json,'$.type') <> item_type
        OR item_type='media'
        OR coalesce(json_type(snapshot_json,'$.path'),'null') <> 'null'
        OR coalesce(json_type(snapshot_json,'$.managed'),'null') <> 'null'
        OR audio_asset_id IS NOT NULL
        OR coalesce(json_type(audio_snapshot_json),'null') <> 'null'
        OR coalesce(json_type(background_snapshot_json),'null') <> 'null'
        LIMIT 1)");
    check(!invalidSnapshot.row(),"Snapshot jadwal mengandung media, path, atau bentuk yang tidak didukung.");
    Query counts(sql,R"(SELECT (SELECT count(*) FROM songs),(SELECT count(*) FROM schedules),
        (SELECT count(*) FROM media_assets),
        (SELECT count(*) FROM backgrounds),
        (SELECT count(*) FROM schedules WHERE coalesce(file_path,'')<>'')
    )");
    check(counts.row(),"Ringkasan database pemulihan tidak dapat dibaca.");
    check(counts.number(2)==0&&counts.number(3)==0&&counts.number(4)==0,
          "Backup ini merujuk media atau file jadwal. Pemulihan profil database saja dihentikan.");
    songs=static_cast<uint64_t>(counts.number());
    schedules=static_cast<uint64_t>(counts.number(1));
}
wstring winPath(const string& input){
    const auto n=MultiByteToWideChar(CP_UTF8,MB_ERR_INVALID_CHARS,input.data(),static_cast<int>(input.size()),nullptr,0);
    check(n>0&&n<180,"Nama berkas paket tidak cocok untuk Windows 7.");
    wstring w(static_cast<size_t>(n),L'\0');
    check(MultiByteToWideChar(CP_UTF8,MB_ERR_INVALID_CHARS,input.data(),static_cast<int>(input.size()),w.data(),n)==n,
          "Nama berkas paket bukan UTF-8.");
    for(const auto& part:fs::path(w)){
        auto s=part.native();
        auto stem=s.substr(0,s.find(L'.'));
        check(CompareStringOrdinal(stem.c_str(),-1,L"CONIN$",-1,TRUE)!=CSTR_EQUAL&&
              CompareStringOrdinal(stem.c_str(),-1,L"CONOUT$",-1,TRUE)!=CSTR_EQUAL,
              "Nama konsol Windows bukan nama berkas paket.");
        if(stem.size()==4){
            auto prefix=stem.substr(0,3);
            if(CompareStringOrdinal(prefix.c_str(),3,L"COM",3,TRUE)==CSTR_EQUAL||
               CompareStringOrdinal(prefix.c_str(),3,L"LPT",3,TRUE)==CSTR_EQUAL){
                check(stem[3]!=L'\u00b9'&&stem[3]!=L'\u00b2'&&stem[3]!=L'\u00b3',"Nama perangkat Windows bukan nama berkas paket.");
            }
        }
    }
    return w;
}
void validateWindowsPaths(const VerifiedAssets& paths){
    vector<wstring> w;
    for(const auto& asset:paths)w.push_back(winPath(asset.name));
    // Distinct ZIP entries might still target the same object on Windows or a file in place of a directory.
    auto within=[](const wstring& a,const wstring& b){
        return a.size()<=b.size()&&(a.size()==b.size()||b[a.size()]==L'/')&&
            CompareStringOrdinal(a.data(),static_cast<int>(a.size()),b.data(),static_cast<int>(a.size()),TRUE)==CSTR_EQUAL;
    };
    for(size_t i=0;i<w.size();++i)for(size_t j=i+1;j<w.size();++j)
        check(!within(w[i],w[j])&&!within(w[j],w[i]),"Nama berkas paket bertabrakan di Windows.");
}
using AssetIndex=map<string,const VerifiedAssetEntry*>;
AssetIndex indexed(const VerifiedAssets& paths){
    AssetIndex out;
    for(const auto& asset:paths)out.emplace(asset.name,&asset);
    return out;
}
bool starts(const string& path,const char* prefix){return path.rfind(prefix,0)==0;}
void safeManaged(Sql& sql,int64_t version,const AssetIndex& pack,RestoredProfile& report){
    unsigned ticks=100000;
    sqlite3_progress_handler(sql.handle(),1000,throttle,&ticks);
    struct Reset {sqlite3* db;~Reset(){sqlite3_progress_handler(db,0,nullptr,nullptr);}} reset{sql.handle()};
    exactSchema(sql,version);
    Query good(sql,"PRAGMA integrity_check(1)");check(good.row()&&good.text()=="ok"&&!good.row(),"Integritas paket gagal.");
    Query fk(sql,"PRAGMA foreign_key_check");check(!fk.row(),"Relasi paket rusak.");
    Query malformed(sql,R"(SELECT 1 FROM schedule_items WHERE NOT json_valid(snapshot_json)
         OR (audio_snapshot_json IS NOT NULL AND NOT json_valid(audio_snapshot_json))
         OR (background_snapshot_json IS NOT NULL AND NOT json_valid(background_snapshot_json)) LIMIT 1)");
    check(!malformed.row(),"Isi snapshot paket bukan JSON.");
    Query duplicate(sql,R"(SELECT 1 FROM schedule_items s,json_each(s.snapshot_json) fields
        WHERE fields.key IN ('type','path','managed','assetId','kind','sha256')
        GROUP BY s.id,fields.key HAVING count(*)>1 LIMIT 1)");
    check(!duplicate.row(),"Snapshot media memuat kolom identitas yang digandakan.");
    Query unsupported(sql,R"(SELECT 1 FROM schedule_items WHERE
         json_type(snapshot_json)<>'object' OR coalesce(json_type(snapshot_json,'$.type'),'null')<>'text'
         OR json_extract(snapshot_json,'$.type')<>item_type
         OR audio_asset_id IS NOT NULL OR coalesce(json_type(audio_snapshot_json),'null')<>'null'
         OR (item_type<>'media' AND (coalesce(json_type(snapshot_json,'$.path'),'null')<>'null'
                       OR coalesce(json_type(snapshot_json,'$.managed'),'null')<>'null'))
         OR (item_type='media' AND (coalesce(json_type(snapshot_json,'$.managed'),'null')<>'true'
                       OR coalesce(json_type(snapshot_json,'$.path'),'null')<>'text'
                       OR coalesce(json_type(snapshot_json,'$.assetId'),'null')<>'text'
                       OR coalesce(json_type(snapshot_json,'$.kind'),'null')<>'text'))
         LIMIT 1)");
    check(!unsupported.row(),"Snapshot paket mengandung media eksternal atau jenis yang belum didukung.");
    Query incompatible(sql,R"(SELECT 1 FROM backgrounds b LEFT JOIN media_assets a ON b.asset_id=a.id
        WHERE b.kind NOT IN ('image','video') OR a.id IS NULL OR b.kind<>a.kind
            OR coalesce(b.color,'')<>'' LIMIT 1)");
    check(!incompatible.row(),"Definisi latar pustaka paket tidak didukung.");
    Query duplicateBackground(sql,R"(SELECT 1 FROM schedule_items s,json_each(s.background_snapshot_json) fields
        GROUP BY s.id,fields.key HAVING count(*)>1 LIMIT 1)");
    check(!duplicateBackground.row(),"Snapshot latar memuat kolom yang digandakan.");
    Query scheduleBackground(sql,R"(SELECT 1 FROM schedule_items s
        LEFT JOIN backgrounds b ON b.id=s.background_id
        LEFT JOIN media_assets a ON a.id=b.asset_id
        WHERE (s.background_id IS NOT NULL OR coalesce(json_type(s.background_snapshot_json),'null')<>'null')
          AND (b.id IS NULL OR a.id IS NULL OR b.kind<>'image' OR a.kind<>'image'
             OR coalesce(json_type(s.background_snapshot_json),'null')<>'object'
             OR coalesce(json_type(s.background_snapshot_json,'$.id'),'null')<>'text'
             OR s.background_snapshot_json->>'id'<>b.id
             OR coalesce(s.background_snapshot_json->>'kind','')<>b.kind
             OR coalesce(json_type(s.background_snapshot_json,'$.assetManaged'),'null')<>'true'
             OR coalesce(json_type(s.background_snapshot_json,'$.assetPath'),'null')<>'text'
             OR a.managed_path IS NULL OR s.background_snapshot_json->>'assetPath'<>a.managed_path
             OR coalesce(json_type(s.background_snapshot_json,'$.color'),'null')<>'null'
             OR coalesce(json_type(s.background_snapshot_json,'$.gradient'),'null')<>'null'
             OR coalesce(json_type(s.background_snapshot_json,'$.sha256'),'null') NOT IN ('text','null')
             OR (json_type(s.background_snapshot_json,'$.sha256')='text'
                AND (a.sha256 IS NULL OR s.background_snapshot_json->>'sha256'<>a.sha256)))
          LIMIT 1)");
    check(!scheduleBackground.row(),"Jadwal merujuk latar eksternal atau latar yang belum didukung.");
    Query saved(sql,"SELECT 1 FROM schedules WHERE coalesce(file_path,'')<>'' LIMIT 1");
    check(!saved.row(),"Paket merujuk berkas jadwal eksternal.");
    struct Resource{string path,kind,digest;};
    map<string,Resource> media;
    set<string> referenced;
    Query rows(sql,"SELECT id,kind,managed_path,thumbnail_path,sha256,imported,source_path FROM media_assets");
    while(rows.row()){
        auto id=rows.text(0),kind=rows.text(1),path=rows.text(2),thumb=rows.text(3),digest=rows.text(4);
        const auto found=pack.find(path);
        check(!id.empty()&&rows.number(5)==1&&starts(path,"media/")&&found!=pack.end()&&
              (digest.empty()||digest==found->second->digest),
              "Media terkelola tidak lengkap, di luar paket, atau checksum database tidak cocok.");
        check(media.emplace(id,Resource{path,kind,found->second->digest}).second,"ID media paket duplikat.");
        referenced.insert(path);
        if(!thumb.empty()){
            check(starts(thumb,"thumbnails/")&&pack.find(thumb)!=pack.end(),"Thumbnail di luar paket atau tidak tersedia.");
            referenced.insert(thumb);
        }
        if(!rows.text(6).empty())++report.externalMetadataCleared;
    }
    check(referenced.size()==pack.size(),"Paket memuat berkas terpisah yang tidak tertaut ke pustaka media.");
    Query items(sql,R"(SELECT resource_id,snapshot_json->>'assetId',snapshot_json->>'kind',
                               snapshot_json->>'path',snapshot_json->>'sha256'
                        FROM schedule_items WHERE item_type='media')");
    while(items.row()){
        const auto id=items.text(1);
        const auto found=media.find(id);
        check(found!=media.end()&&items.text(0)==id&&items.text(2)==found->second.kind&&items.text(3)==found->second.path&&
              (items.text(4).empty()||items.text(4)==found->second.digest),"Relasi snapshot media tidak menunjuk aset terkelola yang sama.");
    }
    Query counts(sql,"SELECT (SELECT count(*) FROM songs),(SELECT count(*) FROM schedules)");
    check(counts.row(),"Jumlah baris paket tidak dapat dibaca.");
    report.songs=static_cast<uint64_t>(counts.number());report.schedules=static_cast<uint64_t>(counts.number(1));
    report.assets=pack.size();
}
void migrate(Sql& target,int64_t old){
    if(old==2)return;
    target.exec("PRAGMA foreign_keys=ON;BEGIN IMMEDIATE;");
    try{
        schema2(target);
        target.exec("INSERT INTO schema_migrations VALUES(2,strftime('%Y-%m-%dT%H:%M:%fZ','now'));COMMIT;");
    }catch(...){
        sqlite3_exec(target.handle(),"ROLLBACK",nullptr,nullptr,nullptr);
        throw;
    }
}
wstring stageName(){
    GUID guid{};
    check(SUCCEEDED(CoCreateGuid(&guid)),"Tidak dapat membuat nama staging.");
    wchar_t w[40]{};
    check(StringFromGUID2(guid,w,40)==39,"Nama staging tidak dapat ditulis.");
    return L".abw-restore-"+wstring(w+1,36);
}
struct Handle{
    HANDLE value=INVALID_HANDLE_VALUE;
    explicit Handle(HANDLE h):value(h){}
    Handle(const Handle&)=delete;
    Handle(Handle&& other) noexcept:value(exchange(other.value,INVALID_HANDLE_VALUE)){}
    ~Handle(){if(value!=INVALID_HANDLE_VALUE)CloseHandle(value);}
};
Handle pinDirectory(const fs::path& p){
    Handle h(CreateFileW(p.c_str(),FILE_READ_ATTRIBUTES,FILE_SHARE_READ|FILE_SHARE_WRITE,nullptr,
        OPEN_EXISTING,FILE_FLAG_BACKUP_SEMANTICS|FILE_FLAG_OPEN_REPARSE_POINT,nullptr));
    BY_HANDLE_FILE_INFORMATION info{};
    check(h.value!=INVALID_HANDLE_VALUE&&GetFileInformationByHandle(h.value,&info)&&
          (info.dwFileAttributes&FILE_ATTRIBUTE_DIRECTORY)&&!(info.dwFileAttributes&FILE_ATTRIBUTE_REPARSE_POINT),
          "Folder tujuan tidak dapat dikunci atau merupakan tautan.");
    return h;
}
constexpr char marker[]="Anggur Baru Worship Deck C++ isolated backups 1\n";
fs::path managedParent(const fs::path& roamingRoot,const wstring& profileName,const vector<fs::path>& roots){
    const auto p=validateManagedRestoreParent(roamingRoot,profileName,roots);

    auto guardedBase=pinDirectory(p.parent_path());
    const bool created=CreateDirectoryW(p.c_str(),nullptr)!=0;
    if(!created)check(GetLastError()==ERROR_ALREADY_EXISTS,"Folder khusus pemulihan tidak dapat disiapkan.");
    auto pin=pinDirectory(p);
    const auto markerPath=p/L".abw-restore-owner-v1";
    if(created){
        Handle h(CreateFileW(markerPath.c_str(),GENERIC_WRITE,0,nullptr,CREATE_NEW,FILE_ATTRIBUTE_NORMAL,nullptr));
        check(h.value!=INVALID_HANDLE_VALUE,"Penanda folder pemulihan tidak dapat dibuat.");
        DWORD n=0;
        check(WriteFile(h.value,marker,sizeof marker-1,&n,nullptr)&&n==sizeof marker-1&&FlushFileBuffers(h.value),
             "Penanda folder pemulihan tidak dapat disimpan.");
    }else{
        Handle h(CreateFileW(markerPath.c_str(),GENERIC_READ,FILE_SHARE_READ,nullptr,OPEN_EXISTING,
                  FILE_FLAG_OPEN_REPARSE_POINT,nullptr));
        BY_HANDLE_FILE_INFORMATION info{};
        char got[sizeof marker]{};
        DWORD n=0;
        check(h.value!=INVALID_HANDLE_VALUE&&GetFileInformationByHandle(h.value,&info)&&
              !(info.dwFileAttributes&(FILE_ATTRIBUTE_DIRECTORY|FILE_ATTRIBUTE_REPARSE_POINT))&&
              info.nNumberOfLinks==1&&ReadFile(h.value,got,sizeof got,&n,nullptr)&&
              n==sizeof marker-1&&memcmp(got,marker,n)==0,
              "Folder pemulihan lama tidak dikenali; tidak ada file yang diubah.");
    }
    return p;
}
struct Stage {
    fs::path root;

    explicit Stage(const fs::path& parent):root(parent/stageName()){
        check(CreateDirectoryW(root.c_str(),nullptr),"Folder staging tidak dapat dibuat.");
    }
    // A failed attempt may leave a staging folder; never auto-delete from a re-resolvable path.
    void write(const fs::path& relative,const vector<unsigned char>& bytes){
        fs::path current=root;
        vector<Handle> guards;
        for(const auto& part:relative.parent_path()){
            current/=part;
            if(!CreateDirectoryW(current.c_str(),nullptr))
                check(GetLastError()==ERROR_ALREADY_EXISTS,"Tidak dapat membuat subfolder aset.");
            guards.emplace_back(pinDirectory(current));
        }
        const auto p=root/relative;
        Handle h(CreateFileW(p.c_str(),GENERIC_WRITE,0,nullptr,CREATE_NEW,FILE_ATTRIBUTE_NORMAL,nullptr));
        check(h.value!=INVALID_HANDLE_VALUE,"Database staging tidak dapat ditulis.");
        for(size_t i=0;i<bytes.size();){
            DWORD n=0, next=static_cast<DWORD>(min<size_t>(bytes.size()-i,size_t{1}<<20));
            check(WriteFile(h.value,bytes.data()+i,next,&n,nullptr)&&n==next,"Penulisan database staging gagal.");
            i+=n;
        }
        check(FlushFileBuffers(h.value),"Database staging tidak dapat disimpan ke disk.");
    }
    void verifyStaged(const VerifiedAssets& assets)const{
        for(const auto& asset:assets){
            const auto p=root/fs::path(winPath(asset.name));
            const auto meta=GetFileAttributesW(p.c_str());
            check(meta!=INVALID_FILE_ATTRIBUTES&&!(meta&(FILE_ATTRIBUTE_DIRECTORY|FILE_ATTRIBUTE_REPARSE_POINT))&&
                  fs::file_size(p)==asset.bytes.size(),"File aset staging hilang atau ukurannya berubah.");
        }
    }
    void publish(const fs::path& destination){
        check(MoveFileExW(root.c_str(),destination.c_str(),MOVEFILE_WRITE_THROUGH),
            "Nama profil sudah terpakai atau penerbitan gagal. Profil lama tidak diubah.");

    }
};
}

static RestoredProfile restoreImpl(const fs::path& backup,const fs::path& isolatedParent,
    const wstring& profileName,const vector<fs::path>& protectedRoots,bool ownParent,bool mediaSlice){
    vector<unsigned char> dbBytes;
    VerifiedAssets assets;
    auto inspection=mediaSlice?readVerifiedMediaSlice(backup,2,dbBytes,assets):readVerifiedDatabaseOnly(backup,2,dbBytes);
    validateWindowsPaths(assets);
    const auto pack=indexed(assets);
    check(inspection.appSchemaVersion==1||inspection.appSchemaVersion==2,
          "Schema backup belum didukung untuk pemulihan.");
    RestoredProfile out{{},inspection.appSchemaVersion,2};
    {
        Sql original(":memory:");
        const auto n=static_cast<sqlite3_int64>(dbBytes.size());
        check(sqlite3_deserialize(original.handle(),"main",dbBytes.data(),n,n,SQLITE_DESERIALIZE_READONLY)==SQLITE_OK,
              "Database backup tidak dapat diaudit.");
        if(mediaSlice)safeManaged(original,out.oldSchema,pack,out);
        else safeDatabaseOnly(original,out.oldSchema,out.songs,out.schedules);
    }
    const auto predictedParent=ownParent?validateManagedRestoreParent(isolatedParent,profileName,protectedRoots):isolatedParent;
    for(const auto& asset:assets)
        check((predictedParent/L".abw-restore-00000000-0000-0000-0000-000000000000"/fs::path(winPath(asset.name))).native().size()<240&&
              (predictedParent/profileName/fs::path(winPath(asset.name))).native().size()<240,"Nama tujuan aset terlalu panjang.");
    if(ownParent)check(fs::space(predictedParent.parent_path()).available>=
        inspection.bytesVerified*3+(uint64_t{64}<<20),"Ruang penyimpanan untuk profil baru belum cukup.");
    const auto selectedParent=ownParent?managedParent(isolatedParent,profileName,protectedRoots):isolatedParent;
    const auto plan=planLegacyRestoreVerified(move(inspection),selectedParent,profileName,protectedRoots,2);
    out.profile=plan.proposedProfile;
    const auto parent=out.profile.parent_path();
    auto guardedParent=pinDirectory(parent);
    Stage stage(parent);
    {
        auto guardedStage=pinDirectory(stage.root);
        stage.write(L"library.db",dbBytes);
        for(const auto& asset:assets)stage.write(fs::path(winPath(asset.name)),asset.bytes);
        {
            Sql migrated((stage.root/L"library.db").u8string());
            migrated.exec("PRAGMA foreign_keys=ON;PRAGMA synchronous=FULL;");
            migrate(migrated,out.oldSchema);
            uint64_t songs=0,schedules=0;
            if(mediaSlice){
                migrated.exec("BEGIN IMMEDIATE;UPDATE media_assets SET source_path=NULL WHERE managed_path IS NOT NULL;COMMIT;");
                RestoredProfile staged{};
                safeManaged(migrated,out.newSchema,pack,staged);
                check(staged.externalMetadataCleared==0&&staged.assets==out.assets,"Metadata media staging tidak dapat dipastikan.");
                stage.verifyStaged(assets);
                songs=staged.songs;schedules=staged.schedules;
            }else safeDatabaseOnly(migrated,out.newSchema,songs,schedules);
            check(songs==out.songs&&schedules==out.schedules,"Jumlah isi database berubah saat migrasi.");
        }
        for(const auto* x:{L"library.db-wal",L"library.db-journal",L"library.db-shm"})
            check(GetFileAttributesW((stage.root/x).c_str())==INVALID_FILE_ATTRIBUTES,
                  "File sementara SQLite belum ditutup.");
    }
    stage.publish(plan.proposedProfile);
    return out;
}
RestoredProfile restoreLegacyDatabaseOnly(const fs::path& backup,const fs::path& isolatedParent,
    const wstring& profileName,const vector<fs::path>& protectedRoots){
    return restoreImpl(backup,isolatedParent,profileName,protectedRoots,false,false);
}
RestoredProfile restoreLegacyDatabaseIntoAppOwned(const fs::path& backup,const fs::path& roamingRoot,
    const wstring& profileName,const vector<fs::path>& protectedRoots){
    return restoreImpl(backup,roamingRoot,profileName,protectedRoots,true,false);
}
RestoredProfile restorePackagedMediaSlice(const fs::path& backup,const fs::path& isolatedParent,
    const wstring& profileName,const vector<fs::path>& protectedRoots){
    return restoreImpl(backup,isolatedParent,profileName,protectedRoots,false,true);
}
RestoredProfile restorePackagedMediaIntoAppOwned(const fs::path& backup,const fs::path& roamingRoot,
    const wstring& profileName,const vector<fs::path>& protectedRoots){
    return restoreImpl(backup,roamingRoot,profileName,protectedRoots,true,true);
}
}