#include "restore_execute.hpp"
#include "restore_roots.hpp"
#include "library.hpp"
#include "sqlite3.h"
#include <fstream>
#include <chrono>
#include <iostream>
#include <memory>
#include <stdexcept>
namespace fs=std::filesystem;

void check(bool b){if(!b)throw std::runtime_error("Restore regression");}
std::string bytes(fs::path p){
    std::ifstream f(p,std::ios::binary);
    check(bool(f));
    return {std::istreambuf_iterator<char>(f),{}};
}
std::string scalar(fs::path path,const char* sql){
    sqlite3* db=nullptr;
    const auto rc=sqlite3_open_v2(path.u8string().c_str(),&db,SQLITE_OPEN_READONLY,nullptr);
    std::unique_ptr<sqlite3,decltype(&sqlite3_close_v2)> conn(db,&sqlite3_close_v2);
    check(rc==SQLITE_OK);
    sqlite3_stmt* raw=nullptr;
    check(sqlite3_prepare_v2(db,sql,-1,&raw,nullptr)==SQLITE_OK);
    std::unique_ptr<sqlite3_stmt,decltype(&sqlite3_finalize)> stmt(raw,&sqlite3_finalize);
    check(sqlite3_step(raw)==SQLITE_ROW);
    return reinterpret_cast<const char*>(sqlite3_column_text(raw,0));
}
template<class Work> void reject(Work action){
    try{action();}catch(const std::exception&){return;}
    throw std::runtime_error("Unsafe restore accepted");
}
int wmain(int argc,wchar_t** argv){
    if(argc!=2)return 2;
    try{
        fs::path base=fs::canonical(argv[1]), isolated=base/(L"isolated-"+std::to_wstring(sizeof(void*))+L"-"+
            std::to_wstring(std::chrono::steady_clock::now().time_since_epoch().count()));
        const auto protectedRoot=base/L"protected";
        fs::create_directory(isolated);
        const auto untouched=protectedRoot/L"library.db";
        const auto original=bytes(untouched);
        for(const auto& name:{L"v1",L"v2"}){
            const fs::path source=base/(std::wstring(name)+L".abbackup");
            const auto archive=bytes(source);
            const auto ready=abw::restoreLegacyDatabaseOnly(source,isolated,name,{protectedRoot});
            check(ready.oldSchema==(std::wstring(name)==L"v1"?1:2)&&ready.newSchema==2&&ready.songs==1&&ready.schedules==1);
            const auto db=ready.profile/L"library.db";
            check(scalar(db,"PRAGMA integrity_check")=="ok");
            check(scalar(db,"SELECT count(*) FROM pragma_foreign_key_check")=="0");
            check(scalar(db,"SELECT group_concat(version, ',') FROM schema_migrations")=="1,2");
            check(scalar(db,"SELECT title FROM songs")==u8"Murni É");
            check(scalar(db,"SELECT content FROM song_slides")=="Bait satu");
            check(scalar(db,"SELECT notes||':'||(snapshot_json->>'$.slides[0].content') FROM schedule_items")=="jangan berubah:Bait satu");
            const auto restored=bytes(db);
            reject([&]{abw::restoreLegacyDatabaseOnly(source,isolated,name,{protectedRoot});});
            check(archive==bytes(source)&&original==bytes(untouched)&&restored==bytes(db));
        }
        for(const auto& invalid:{L"packed-media",L"db-media",L"invalid-fk",L"injected-schema",
             L"song_path",L"verse_path",L"mismatch",L"managed_marker",L"non_object",L"malformed",L"bg_managed",
             L"bg_color_path",L"bg_color",L"audio_not_object",L"audio_malformed"}){
            const auto input=base/(std::wstring(invalid)+L".abbackup");
            reject([&]{abw::restoreLegacyDatabaseOnly(input,isolated,invalid,{protectedRoot});});
            check(!fs::exists(isolated/invalid));
        }
        reject([&]{abw::restoreLegacyDatabaseOnly(base/L"v1.abbackup",protectedRoot,L"nope",{protectedRoot});});
        check(!fs::exists(protectedRoot/L"nope")&&original==bytes(untouched));
        for(const auto& entry:fs::directory_iterator(isolated))check(entry.path().filename().native().rfind(L".abw-restore-",0)!=0);
        const auto roaming=isolated/L"mock-roaming";
        const auto local=isolated/L"mock-local";
        const auto shared=isolated/L"mock-override";
        const auto oldRust=roaming/L"id.anggurbaru.worshipdeck";
        const auto parent=roaming/L"id.anggurbaru.worshipdeck.restored";
        fs::create_directory(roaming);fs::create_directory(oldRust);
        auto roots=abw::gatherProtectedRestoreRoots(roaming,local,protectedRoot,shared);
        check(roots.size()==6);
        const auto good=base/L"v1.abbackup";
        reject([&]{abw::restoreLegacyDatabaseIntoAppOwned(base/L"packed-media.abbackup",roaming,L"fresh",roots);});
        check(!fs::exists(parent));
        {
            std::ofstream config(oldRust/L"data-location.json",std::ios::binary);
            config<<R"({"data_dir":"relative\\rust"})";
        }
        reject([&]{abw::gatherProtectedRestoreRoots(roaming,local,protectedRoot,shared);});
        {
            std::ofstream config(oldRust/L"data-location.json",std::ios::binary);
            config<<"{\"data_dir\":\""<<(parent/L"existing").generic_u8string()<<"\"}";
        }
        roots=abw::gatherProtectedRestoreRoots(roaming,local,protectedRoot,shared);
        check(roots.size()==7);
        reject([&]{abw::restoreLegacyDatabaseIntoAppOwned(good,roaming,L"fresh",roots);});
        check(!fs::exists(parent));
        {
            std::ofstream config(oldRust/L"data-location.json",std::ios::binary);
            config<<"{\"data_dir\":\""<<(isolated/L"elsewhere").generic_u8string()<<"\"}";
        }
        roots=abw::gatherProtectedRestoreRoots(roaming,local,protectedRoot,shared);
        const auto separate=isolated/L"unrecognized";
        fs::create_directory(separate);
        fs::create_directory(separate/L"id.anggurbaru.worshipdeck.restored");
        reject([&]{abw::restoreLegacyDatabaseIntoAppOwned(good,separate,L"fresh",roots);});
        check(fs::is_empty(separate/L"id.anggurbaru.worshipdeck.restored"));
        const auto first=abw::restoreLegacyDatabaseIntoAppOwned(good,roaming,L"fresh",roots);
        const auto second=abw::restoreLegacyDatabaseIntoAppOwned(good,roaming,L"another",roots);
        check(first.profile==parent/L"fresh"&&second.profile==parent/L"another"&&
              fs::exists(parent/L".abw-restore-owner-v1")&&bytes(untouched)==original);
        for(const auto* label:{L"managed_good",L"managed_v2"}){
            const auto packed=base/(std::wstring(label)+L".abbackup");
            const auto pristine=bytes(packed);
            const auto restored=abw::restorePackagedMediaSlice(packed,isolated,label,{protectedRoot});
            check(restored.assets==2&&restored.externalMetadataCleared==1&&restored.songs==1&&restored.schedules==1);
            check(bytes(restored.profile/L"media/video/support.mp4")=="fixture bytes not played");
            check(bytes(restored.profile/L"thumbnails/support.png")=="fixture thumbnail bytes not decoded");
            const auto db=restored.profile/L"library.db";
            check(scalar(db,"SELECT count(*) FROM media_assets WHERE source_path IS NULL AND managed_path='media/video/support.mp4'")=="1");
            check(scalar(db,"SELECT count(*) FROM schedule_items WHERE item_type='media' AND snapshot_json->>'path'='media/video/support.mp4'")=="1");
            check(scalar(db,"PRAGMA integrity_check")=="ok"&&bytes(packed)==pristine&&bytes(untouched)==original);
            reject([&]{abw::restorePackagedMediaSlice(packed,isolated,label,{protectedRoot});});
            check(bytes(restored.profile/L"media/video/support.mp4")=="fixture bytes not played");
        }
        for(const auto* label:{L"managed_missing",L"managed_collision",L"managed_hierarchy",L"managed_fragment",
                            L"managed_catalog_hash",L"managed_external",L"managed_link_mismatch",L"managed_console",L"managed_duplicate"}){
            reject([&]{abw::restorePackagedMediaSlice(base/(std::wstring(label)+L".abbackup"),isolated,label,{protectedRoot});});
            check(!fs::exists(isolated/label));
        }
        for(const auto& entry:fs::directory_iterator(isolated))check(entry.path().filename().native().rfind(L".abw-restore-",0)!=0);

        const auto backdrop=abw::restorePackagedMediaIntoAppOwned(base/L"managed_bg_valid.abbackup",roaming,L"backdrop",roots);
        const auto image=backdrop.profile/L"media/image/back.png";
        check(backdrop.assets==3&&bytes(image)==bytes(base/L"expected-background.png"));
        {
            abw::Library reopened((backdrop.profile/L"library.db").wstring());
            const auto items=reopened.loadSchedule(L"a1");
            check(items.size()==2&&fs::path(items.front().background)==image&&items.front().slides.front()==L"Bait satu");
        }
        check(scalar(backdrop.profile/L"library.db","SELECT background_snapshot_json->>'assetPath' FROM schedule_items WHERE id='i1'")=="media/image/back.png");
        for(const auto* label:{L"managed_bg_path",L"managed_bg_unbound",L"managed_bg_digest",
                               L"managed_bg_number",L"managed_bg_duplicate",L"managed_bg_absent"}){
            reject([&]{abw::restorePackagedMediaIntoAppOwned(base/(std::wstring(label)+L".abbackup"),roaming,label,roots);});
            check(!fs::exists(parent/label));
        }
        check(bytes(untouched)==original);
        const auto appPack=abw::restorePackagedMediaIntoAppOwned(base/L"managed_v2.abbackup",roaming,L"packaged",roots);
        check(appPack.profile==parent/L"packaged"&&appPack.assets==2&&
              bytes(appPack.profile/L"media/video/support.mp4")=="fixture bytes not played");
        std::cout<<"V1 migrated and v2 restored to distinct new profiles; unsafe archives and overwrite rejected.\n";
    }catch(const std::exception& e){std::cerr<<e.what()<<'\n';return 1;}
}
