#include "library.hpp"
#include "sqlite3.h"
#include <chrono>
#include <filesystem>
#include <memory>
#include <stdexcept>
#include <iostream>
using namespace abw;
void check(bool ok){ if(!ok)throw std::runtime_error("Library regression"); }
using namespace std;
namespace fs=filesystem;
void sql(sqlite3* db,const char* statement){
    char* error=nullptr;
    if(sqlite3_exec(db,statement,nullptr,nullptr,&error)!=SQLITE_OK){
        string message=error?error:"SQLite error";
        sqlite3_free(error);
        throw runtime_error(message);
    }
}
wstring scalar(sqlite3* db,const char* statement){
    sqlite3_stmt* raw=nullptr;
    if(sqlite3_prepare_v2(db,statement,-1,&raw,nullptr)!=SQLITE_OK)
        throw runtime_error(sqlite3_errmsg(db));
    unique_ptr<sqlite3_stmt,decltype(&sqlite3_finalize)> query(raw,&sqlite3_finalize);
    check(sqlite3_step(raw)==SQLITE_ROW);
    const auto* result=static_cast<const wchar_t*>(sqlite3_column_text16(raw,0));
    return result?result:L"";
}
struct FixtureDb {
    fs::path file=fs::temp_directory_path()/
        (L"abw-synthetic-v1-"+to_wstring(chrono::high_resolution_clock::now().time_since_epoch().count())+L".sqlite");
    ~FixtureDb(){
        error_code ec;
        fs::remove(file,ec);
        fs::remove(file.wstring()+L"-wal",ec);
        fs::remove(file.wstring()+L"-shm",ec);
    }
    auto open(){
        sqlite3* raw=nullptr;
        auto rc=sqlite3_open_v2(file.u8string().c_str(),&raw,SQLITE_OPEN_READWRITE|SQLITE_OPEN_CREATE,nullptr);
        unique_ptr<sqlite3,decltype(&sqlite3_close_v2)> out(raw,&sqlite3_close_v2);
        check(rc==SQLITE_OK);
        return out;
    }
};
void migration(){
    FixtureDb fixture;
    {
        auto db=fixture.open();
        sql(db.get(),
#include "../src/schema1.inc"
        );
        sql(db.get(),R"(CREATE TABLE schema_migrations(version INTEGER PRIMARY KEY,applied_at TEXT NOT NULL);
          INSERT INTO schema_migrations VALUES(1,'test');
          INSERT INTO media_assets(id,name,kind,managed_path,created_at) VALUES
            ('image','Managed image','image','media/test.jpg','test'),
            ('video','Unsafe video','video','../test.mp4','test'),
            ('audio','Audio','audio','media/test.mp3','test');
          INSERT INTO backgrounds(id,name,kind,asset_id,created_at)
            VALUES('known-bg','Existing background','image','image','test');
          INSERT INTO schedules(id,title,created_at,updated_at) VALUES('original','Legacy','test','test');
          INSERT INTO schedule_items(id,schedule_id,position,item_type,snapshot_json,background_id,background_snapshot_json,
              notes,audio_asset_id,audio_snapshot_json,audio_volume,audio_muted,audio_loop,created_at)
          VALUES ('original-song','original',0,'song',
            '{"type":"song","title":"Warisan","slides":[{"content":"a\nb","tagType":"verse","tagLabel":"1"},{"content":"c","tagType":"chorus","tagLabel":""}]}',
            'known-bg','{"kind":"image","assetPath":"media/test.jpg","assetManaged":true}',
            'Keep notes','audio','{"path":"media/test.mp3","managed":true}',0.4,1,0,'test'),
          ('original-logo','original',1,'logo','{"type":"logo","label":"Logo legacy"}',null,null,null,null,null,1,0,1,'test');)");
    }
    {
        Library db(fixture.file.wstring());
        const auto backgrounds=db.backgrounds();
        check(backgrounds.size()==2 && backgrounds[0].id==L"known-bg" &&
              backgrounds[0].background==(fixture.file.parent_path()/L"media/test.jpg").wstring() &&
              backgrounds[1].background.empty());
        check(db.media().size()==1 && db.media()[0].id==L"audio");
        const auto oneBackground=db.backgroundById(L"known-bg");
        check(oneBackground&&oneBackground->kind==ItemKind::Background&&oneBackground->background==backgrounds[0].background);
        check(!db.backgroundById(L"")&&!db.backgroundById(L"absent' OR 1=1"));
        const auto original=db.loadSchedule(L"original");
        check(original.size()==2 && original[0].slides==vector<wstring>{L"a\nb",L"c"} &&
              original[0].notes==L"Keep notes" && original[0].background==backgrounds[0].background &&
              original[1].title==L"Logo legacy");
        check(original[0].slideSections==vector<SlideSection>{{L"verse",L"1"},{L"chorus",L""}});
        check(operatorSection(original[0].slideSection(0))==L"Bait 1"&&operatorSection(original[0].slideSection(1))==L"Reff");
        db.saveSchedule(L"Copy from C++",original);
        check(db.schedules().size()==2);
    }
    {
        Library db(fixture.file.wstring());
        check(db.backgrounds().size()==2);
        auto raw=fixture.open();
        check(scalar(raw.get(),"SELECT max(version) FROM schema_migrations")==L"2");
        check(scalar(raw.get(),R"(SELECT count(*) FROM schedule_items a JOIN schedule_items b
           ON a.position=b.position AND a.snapshot_json=b.snapshot_json AND a.item_type=b.item_type
           AND a.background_snapshot_json IS b.background_snapshot_json AND a.audio_snapshot_json IS b.audio_snapshot_json
           AND a.audio_volume=b.audio_volume AND a.audio_muted=b.audio_muted AND a.audio_loop=b.audio_loop
           WHERE a.schedule_id='original' AND b.schedule_id<>'original')")==L"2");
        check(scalar(raw.get(),"SELECT count(*) FROM pragma_foreign_key_check")==L"0");
        check(scalar(raw.get(),"PRAGMA integrity_check")==L"ok");
    }
}
void editSongPreservesSnapshots(){
    FixtureDb fixture;Library db(fixture.file.wstring());
    {
        auto raw=fixture.open();
        sql(raw.get(),R"(INSERT INTO songs(id,title,author,ccli_song_no,notes,favorite,created_at,updated_at)
            VALUES('editor','Lama','Penulis','345','Catatan',1,'old','old');
            INSERT INTO song_slides(id,song_id,position,tag_type,tag_label,content,style_json)
            VALUES('slide','editor',0,'chorus','Ref','lirik lama','{"font":40}'),
                  ('second','editor',1,'verse','2','lirik kedua','{}');)");
    }
    auto before=db.songs().at(0);
    const auto oneSong=db.songById(before.id);
    check(oneSong&&oneSong->id==before.id&&oneSong->title==before.title&&oneSong->notes==before.notes&&
          oneSong->kind==ItemKind::Song&&oneSong->slides==before.slides&&oneSong->slideSections==before.slideSections);
    check(!db.songById(L"")&&!db.songById(L"absent' OR 1=1"));
    db.saveSchedule(L"Snapshot",{before});
    auto after=before;after.title=L"Baru";after.slides.front()=L"Lirik baru\nbaris kedua";
    auto bad=after;bad.slides.push_back(L"Tambahan");bool refused=false;
    try{db.editSongText(before,bad);}catch(const std::exception&){refused=true;}
    check(refused&&db.songs().at(0).title==before.title);
    db.editSongText(before,after);auto updated=db.songs().at(0);
    check(updated.id==before.id&&updated.title==after.title&&updated.slides==after.slides&&updated.notes==before.notes);
    refused=false;try{db.editSongText(before,after);}catch(const std::exception&){refused=true;}
    check(refused);
    auto history=db.loadSchedule(db.schedules().at(0).id).at(0);
    check(history.title==before.title&&history.slides==before.slides);
    check(before.slideSections==vector<SlideSection>{{L"chorus",L"Ref"},{L"verse",L"2"}});
    check(updated.slideSections==before.slideSections&&history.slideSections==before.slideSections);
    auto raw=fixture.open();
    check(scalar(raw.get(),"SELECT author||':'||ccli_song_no||':'||favorite FROM songs WHERE id='editor'")==L"Penulis:345:1");
    check(scalar(raw.get(),"SELECT tag_type||':'||tag_label||':'||style_json FROM song_slides WHERE id='slide'")==L"chorus:Ref:{\"font\":40}");
}
int main(int argc,char** argv){
    try{
        migration();
        editSongPreservesSnapshots();
        Library db(L":memory:");
        check(db.songs().empty() && db.schedules().empty() && db.backgrounds().empty() && db.media().empty());
        Item song{L"",L"A'B ♥",{L"bait 1\nbaris",L"bait 2"}};
        song.slideSections={{L"verse",L"Verse 1"},{L"chorus",L"Chorus"}};
        db.addSong(song);
        auto songs=db.songs();
        check(songs.size()==1 && songs.front().slides==song.slides && songs.front().title==song.title);
        db.importBible(argc>1 ? std::wstring(argv[1],argv[1]+std::char_traits<char>::length(argv[1])) : L"../sample-project/sample-bible.json");
        auto hits=db.verses(L"Yoh 3:16");
        check(hits.size()==1 && hits[0].kind==ItemKind::Scripture && hits[0].slides.at(0).find(L"enam belas")!=std::wstring::npos);
        songs.push_back(hits.front());
        db.saveSchedule(L"Demo",songs);
        auto items=db.loadSchedule(db.schedules().at(0).id);
        check(items.size()==2 && items[0].kind==ItemKind::Song && items[1].kind==ItemKind::Scripture && items[0].slides==song.slides && items[1].slides==hits.front().slides);
        check(items[0].slideSections==song.slideSections);
        check(operatorSection(items[1].slideSection(0)).empty());
        db.saveSchedule(L"Demo",items);
        check(db.schedules().size()==2);
        bool failed=false;
        try{db.saveSchedule(L"invalid",{song,Item{}});}catch(const std::exception&){failed=true;}
        check(failed && db.schedules().size()==2);
        auto media=db.importMedia(L"../fixtures/media/worship-test-video.mp4",false);
        auto bg=db.importMedia(L"../fixtures/media/worship-test-image.jpg",true);
        check(db.media().size()==1 && db.media()[0].kind==ItemKind::Media && db.backgrounds().size()==1 && db.backgrounds()[0].kind==ItemKind::Background);
        check(db.importMedia(media.media,false).id==media.id);
        check(db.importMedia(bg.background,true).id==bg.id);
        check(db.media().size()==1 && db.media()[0].kind==ItemKind::Media && db.backgrounds().size()==1 && db.backgrounds()[0].kind==ItemKind::Background);
        bool rejected=false;
        try{db.importMedia(L"../fixtures/media/worship-test-audio.wav",true);}catch(const exception&){rejected=true;}
        check(rejected && db.backgrounds().size()==1);
        check(!bg.background.empty() && !media.media.empty());
        db.saveSchedule(L"Media",{media});
        check(db.loadSchedule(db.schedules().front().id).at(0).media==media.media);
    }catch(const std::exception& e){std::cerr<<e.what();return 1;}
}
