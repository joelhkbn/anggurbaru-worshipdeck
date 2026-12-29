#include "library.hpp"
#include "sqlite3.h"
#include <filesystem>
#include <cwctype>
#include <fstream>
#include <stdexcept>
#include <sstream>

namespace abw {
namespace {
using namespace std;
void verify(sqlite3* db,int status) {
    if(status!=SQLITE_OK) throw runtime_error(sqlite3_errmsg(db));
}
struct Query {
    sqlite3* db;
    sqlite3_stmt* stmt=nullptr;
    Query(sqlite3* handle,const char* sql):db(handle){
        verify(db,sqlite3_prepare_v2(db,sql,-1,&stmt,nullptr));
    }
    Query(const Query&)=delete;
    ~Query(){sqlite3_finalize(stmt);}
    Query& bind(int i,const wstring& value){
        verify(db,sqlite3_bind_text16(stmt,i,value.c_str(),-1,SQLITE_TRANSIENT));
        return *this;
    }
    bool row(){
        int rc=sqlite3_step(stmt);
        if(rc==SQLITE_ROW)return true;
        if(rc!=SQLITE_DONE)throw runtime_error(sqlite3_errmsg(db));
        return false;
    }
    wstring text(int i=0){
        auto p=static_cast<const wchar_t*>(sqlite3_column_text16(stmt,i));
        return p?p:L"";
    }
    wstring one(){return row()?text():L"";}
};
void run(sqlite3* db,const char* sql){verify(db,sqlite3_exec(db,sql,nullptr,nullptr,nullptr));}
struct Transaction {
    sqlite3* db;
    explicit Transaction(sqlite3* handle):db(handle){run(db,"BEGIN IMMEDIATE");}
    void commit(){run(db,"COMMIT");}
    ~Transaction(){if(!sqlite3_get_autocommit(db))sqlite3_exec(db,"ROLLBACK",nullptr,nullptr,nullptr);}
};
wstring asset(const wstring& root,const wstring& managed,const wstring& source) {
    if(managed.empty())return source;
    filesystem::path rel(managed);
    if(rel.has_root_path())return {};
    for(auto& part:rel)if(part==L"..")return {};
    return (filesystem::path(root)/rel).wstring();
}
wstring key(sqlite3* db){return Query(db,"SELECT lower(hex(randomblob(16)))").one();}
}
Library::Library(const wstring& path):root(filesystem::path(path).parent_path().wstring()){
    if(!root.empty())filesystem::create_directories(root);
    sqlite3* db=nullptr;
    auto result=sqlite3_open_v2(filesystem::path(path).u8string().c_str(),&db,SQLITE_OPEN_READWRITE|SQLITE_OPEN_CREATE,nullptr);
    connection.reset(db,sqlite3_close_v2);
    verify(db,result);
    run(db,"PRAGMA busy_timeout=5000;PRAGMA foreign_keys=ON;");
    Transaction tx(db);
    run(db,"CREATE TABLE IF NOT EXISTS schema_migrations(version INTEGER PRIMARY KEY,applied_at TEXT NOT NULL)");
    auto v=Query(db,"SELECT coalesce(max(version),0) FROM schema_migrations").one();
    if(v!=L"0"&&v!=L"1"&&v!=L"2")throw runtime_error("Versi pustaka tidak didukung.");
    if(v==L"0"){
        run(db,
#include "schema1.inc"
        );
        run(db,"INSERT INTO schema_migrations VALUES(1,strftime('%Y-%m-%dT%H:%M:%fZ','now'))");
    }
    if(v!=L"2"){
        run(db,
#include "schema2.inc"
        );
        run(db,"INSERT INTO schema_migrations VALUES(2,strftime('%Y-%m-%dT%H:%M:%fZ','now'))");
    }
    tx.commit();
    run(db,"PRAGMA journal_mode=WAL;");
}

vector<Item> Library::songs(){
    Query q(connection.get(),"SELECT s.id,s.title,s.notes,t.content,t.tag_type,t.tag_label FROM songs s LEFT JOIN song_slides t ON t.song_id=s.id ORDER BY s.title,s.id,t.position,t.id");
    vector<Item> out;
    while(q.row()){
        if(out.empty()||out.back().id!=q.text())out.push_back({q.text(),q.text(1),{},{},{},q.text(2),0,ItemKind::Song});
        out.back().slides.push_back(q.text(3));
        out.back().slideSections.push_back({q.text(4),q.text(5)});
    }
    return out;
}
std::optional<Item> Library::songById(const wstring& id){
    if(id.empty())return std::nullopt;
    Query q(connection.get(),"SELECT s.id,s.title,s.notes,t.content,t.tag_type,t.tag_label FROM songs s LEFT JOIN song_slides t ON t.song_id=s.id WHERE s.id=?1 ORDER BY t.position,t.id");
    q.bind(1,id);
    std::optional<Item> result;
    while(q.row()){
        if(!result)result=Item{q.text(),q.text(1),{},{},{},q.text(2),0,ItemKind::Song};
        result->slides.push_back(q.text(3));
        result->slideSections.push_back({q.text(4),q.text(5)});
    }
    return result;
}
void Library::addSong(const Item& song){
    if(song.title.empty()||song.slides.empty())throw runtime_error("Judul dan lirik wajib diisi.");
    auto db=connection.get();
    Transaction tx(db);
    auto id=key(db);
    Query(db,"INSERT INTO songs(id,title,notes,created_at,updated_at) VALUES(?1,?2,?3,strftime('%Y-%m-%dT%H:%M:%fZ','now'),strftime('%Y-%m-%dT%H:%M:%fZ','now'))")
        .bind(1,id).bind(2,song.title).bind(3,song.notes).row();
    for(size_t i=0;i<song.slides.size();++i){
        const auto& section=song.slideSection(i);
        Query(db,"INSERT INTO song_slides(id,song_id,position,tag_type,tag_label,content) VALUES(lower(hex(randomblob(16))),?1,?2,?3,?4,?5)")
            .bind(1,id).bind(2,to_wstring(i)).bind(3,wstring(sectionTypeForWire(section))).bind(4,section.label).bind(5,song.slides[i]).row();
    }
    tx.commit();
}
void Library::editSongText(const Item& expected,const Item& changed){
    const auto bad=[](const wstring& v){return v.find_first_not_of(L" \r\n\t")==wstring::npos||v.find(L'\0')!=wstring::npos;};
    if(expected.id.empty()||changed.id!=expected.id||bad(changed.title)||changed.slides.empty()||expected.slides.size()!=changed.slides.size())
        throw runtime_error("Judul atau jumlah slide tidak valid.");
    for(const auto& slide:changed.slides)if(bad(slide))throw runtime_error("Lirik slide wajib terisi.");
    auto db=connection.get();
    Transaction tx(db);
    if(Query(db,"SELECT title FROM songs WHERE id=?1").bind(1,expected.id).one()!=expected.title)
        throw runtime_error("Pustaka berubah. Buka ulang lagu.");
    vector<wstring> ids,old;
    {
        Query q(db,"SELECT id,content FROM song_slides WHERE song_id=?1 ORDER BY position,id");
        q.bind(1,expected.id);
        while(q.row()){ids.push_back(q.text());old.push_back(q.text(1));}
    }
    if(old!=expected.slides)throw runtime_error("Lirik berubah. Buka ulang lagu.");
    if(changed.title!=expected.title||changed.slides!=expected.slides){
        Query(db,"UPDATE songs SET title=?1,updated_at=strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE id=?2")
            .bind(1,changed.title).bind(2,expected.id).row();
        for(size_t i=0;i<old.size();++i)if(old[i]!=changed.slides[i])
            Query(db,"UPDATE song_slides SET content=?1 WHERE id=?2 AND song_id=?3")
                .bind(1,changed.slides[i]).bind(2,ids[i]).bind(3,expected.id).row();
    }
    tx.commit();
}
Item Library::importMedia(const wstring& path,bool backgroundOnly){
    const auto absolute=filesystem::canonical(filesystem::path(path));
    if(!filesystem::is_regular_file(absolute))
        throw runtime_error("Pilih berkas media, bukan folder.");
    wstring ext=absolute.extension().wstring(),kind,mime;
    for(auto& ch:ext) ch=static_cast<wchar_t>(towlower(ch));
    if(ext==L".mp4"){kind=L"video";mime=L"video/mp4";}
    else if(ext==L".jpg"||ext==L".jpeg"){kind=L"image";mime=L"image/jpeg";}
    else if(ext==L".png"||ext==L".bmp"||ext==L".webp"){kind=L"image";mime=L"image/"+ext.substr(1);}
    else if(ext==L".mp3"){kind=L"audio";mime=L"audio/mpeg";}
    else if(ext==L".wav"){kind=L"audio";mime=L"audio/wav";}
    else throw runtime_error("Format media tidak didukung.");
    if(backgroundOnly&&kind==L"audio")
        throw runtime_error("Audio tidak dapat digunakan sebagai latar.");
    const auto source=absolute.wstring();
    auto db=connection.get();
    Transaction tx(db);
    Query existing(db,R"(SELECT id,name FROM media_assets
        WHERE source_path=?1 COLLATE NOCASE AND managed_path IS NULL AND background_only=?2
        ORDER BY id LIMIT 1)");
    existing.bind(1,source).bind(2,backgroundOnly?L"1":L"0");
    wstring id,title;
    if(existing.row()){id=existing.text();title=existing.text(1);}
    else{
        id=key(db);title=absolute.stem().wstring();
        Query(db,R"(INSERT INTO media_assets(id,name,kind,source_path,mime,background_only,created_at)
            VALUES(?1,?2,?3,?4,?5,?6,strftime('%Y-%m-%dT%H:%M:%fZ','now')))")
            .bind(1,id).bind(2,title).bind(3,kind).bind(4,source).bind(5,mime).bind(6,backgroundOnly?L"1":L"0").row();
    }
    if(!backgroundOnly){tx.commit();return {id,title,{},source,{},{},0,ItemKind::Media};}
    auto background=Query(db,"SELECT id FROM backgrounds WHERE asset_id=?1 AND kind=?2 ORDER BY id LIMIT 1")
        .bind(1,id).bind(2,kind).one();
    if(background.empty()){
        background=key(db);
        Query(db,R"(INSERT INTO backgrounds(id,name,kind,asset_id,created_at)
            VALUES(?1,?2,?3,?4,strftime('%Y-%m-%dT%H:%M:%fZ','now')))")
            .bind(1,background).bind(2,title).bind(3,kind).bind(4,id).row();
    }
    tx.commit();
    return {background,title,{},{},source,{},0,ItemKind::Background};
}
vector<Item> Library::media(){
    Query q(connection.get(),"SELECT id,name,managed_path,source_path FROM media_assets WHERE background_only=0 ORDER BY name");
    vector<Item> out;
    while(q.row())out.push_back({q.text(),q.text(1),{},asset(root,q.text(2),q.text(3)),{},{},0,ItemKind::Media});
    return out;
}
vector<Item> Library::backgrounds(){
    Query q(connection.get(),"SELECT b.id,b.name,m.managed_path,coalesce(m.source_path,b.color) FROM backgrounds b LEFT JOIN media_assets m ON m.id=b.asset_id ORDER BY b.name");
    vector<Item> out;
    while(q.row())out.push_back({q.text(),q.text(1),{},{},asset(root,q.text(2),q.text(3)),{},0,ItemKind::Background});
    return out;
}
std::optional<Item> Library::backgroundById(const wstring& id){
    if(id.empty())return std::nullopt;
    Query q(connection.get(),"SELECT b.id,b.name,m.managed_path,coalesce(m.source_path,b.color) FROM backgrounds b LEFT JOIN media_assets m ON m.id=b.asset_id WHERE b.id=?1");
    q.bind(1,id);
    if(!q.row())return std::nullopt;
    return Item{q.text(),q.text(1),{},{},asset(root,q.text(2),q.text(3)),{},0,ItemKind::Background};
}
vector<Item> Library::schedules(){
    Query q(connection.get(),"SELECT id,title FROM schedules ORDER BY updated_at DESC,rowid DESC");
    vector<Item> out;
    while(q.row())out.push_back({q.text(),q.text(1)});
    return out;
}
vector<Item> Library::loadSchedule(const wstring& id){
    auto db=connection.get();
    Query q(db,R"(SELECT id,coalesce(snapshot_json->>'title',snapshot_json->>'reference',snapshot_json->>'name',snapshot_json->>'label'),
        snapshot_json,notes,snapshot_json->>'path',snapshot_json->>'managed',coalesce(background_snapshot_json->>'assetPath',background_snapshot_json->>'color'),background_snapshot_json->>'assetManaged',item_type,snapshot_json->>'versionCode',snapshot_json->>'versionName'
        FROM schedule_items WHERE schedule_id=? ORDER BY position)");
    q.bind(1,id);
    vector<Item> out;
    while(q.row()){
        Item item{q.text(),q.text(1),{},asset(root,q.text(5)==L"1"?q.text(4):L"",q.text(4)),asset(root,q.text(7)==L"1"?q.text(6):L"",q.text(6)),q.text(3),0,itemKind(q.text(8)),q.text(9),q.text(10)};
        Query slides(db,R"(SELECT value->>'content',
            CASE WHEN json_type(value,'$.tagType')='text' THEN value->>'tagType' END,
            CASE WHEN json_type(value,'$.tagLabel')='text' THEN value->>'tagLabel' END
            FROM json_each(?,'$.slides') ORDER BY key)");
        slides.bind(1,q.text(2));
        while(slides.row()){
            item.slides.push_back(slides.text());
            item.slideSections.push_back({slides.text(1),slides.text(2)});
        }
        if(item.kind==ItemKind::Blank&&item.slides.empty())item.slides.emplace_back();
        out.push_back(item);
    }
    return out;
}
void Library::importBible(const wstring& path){
    ifstream input(filesystem::path(path),ios::binary);
    if(!input)throw runtime_error("Berkas Alkitab tidak ditemukan.");
    string bytes((istreambuf_iterator<char>(input)),{});
    auto db=connection.get();
    Transaction tx(db);
    auto id=key(db);
    Query v(db,R"(INSERT INTO bible_versions SELECT ?1, j->>'code',j->>'name',coalesce(j->>'language',''),coalesce(j->>'copyright',''),coalesce(j->>'license',''),coalesce(j->>'source',''),strftime('%Y-%m-%dT%H:%M:%fZ','now') FROM (SELECT ?2->'translation' j))");
    v.bind(1,id);
    verify(db,sqlite3_bind_text(v.stmt,2,bytes.c_str(),-1,SQLITE_STATIC));
    v.row();
    Query books(db,"SELECT value FROM json_each(?,'$.books')");
    verify(db,sqlite3_bind_text(books.stmt,1,bytes.c_str(),-1,SQLITE_STATIC));
    while(books.row()){
        auto bid=key(db);
        Query(db,R"(INSERT INTO bible_books SELECT ?1,?2,?3->>'code',?3->>'name',coalesce(?3->'aliases','[]'),coalesce(?3->>'canon_order',0))")
            .bind(1,bid).bind(2,id).bind(3,books.text()).row();
        Query(db,R"(INSERT INTO bible_verses SELECT lower(hex(randomblob(16))),?1,?2,c.value->>'chapter',v.value->>'verse',v.value->>'text'
        FROM json_each(?3,'$.chapters') c,json_each(c.value,'$.verses') v WHERE trim(v.value->>'text')<>'')")
            .bind(1,id).bind(2,bid).bind(3,books.text()).row();
    }
    if(Query(db,"SELECT id FROM bible_verses WHERE version_id=? LIMIT 1").bind(1,id).one().empty())throw runtime_error("Tidak ada ayat.");
    tx.commit();
}
vector<Item> Library::verses(const wstring& query){
    Query q(connection.get(),R"(SELECT v.id,b.name||' '||v.chapter||':'||v.verse,v.text,t.code,t.name
      FROM bible_verses v JOIN bible_books b ON b.id=v.book_id JOIN bible_versions t ON t.id=v.version_id
      WHERE ?1='' OR instr(lower(v.text),lower(?1))>0 OR lower(b.name||' '||v.chapter||':'||v.verse)=lower(?1)
      OR lower(b.name||' '||v.chapter)=lower(?1)
      OR EXISTS(SELECT 1 FROM json_each(b.aliases_json) a WHERE lower(a.value||' '||v.chapter||':'||v.verse)=lower(?1))
      ORDER BY t.code,b.canon_order,v.chapter,v.verse LIMIT 300)");
    q.bind(1,query);
    vector<Item> out;
    while(q.row())out.push_back({q.text(),q.text(1)+L" ("+q.text(3)+L")",{q.text(2)},{},{},{},0,ItemKind::Scripture,q.text(3),q.text(4)});
    return out;
}
void Library::saveSchedule(const wstring& title,const vector<Item>& items){
    if(title.empty())throw runtime_error("Judul jadwal wajib diisi.");
    for(const auto& item:items)if(item.imageOwner)throw runtime_error("Riwayat tidak mendukung cache PNG; simpan ke file .abw.");
    auto db=connection.get();
    Transaction tx(db);
    auto id=key(db);
    Query(db,"INSERT INTO schedules(id,title,is_draft,created_at,updated_at) VALUES(?1,?2,0,strftime('%Y-%m-%dT%H:%M:%fZ','now'),strftime('%Y-%m-%dT%H:%M:%fZ','now'))")
        .bind(1,id).bind(2,title).row();
    int pos=0;
    for(auto& item:items){
        if(item.title.empty())throw runtime_error("Item jadwal tidak valid.");
        auto copy=Query(db,R"(INSERT INTO schedule_items
        SELECT lower(hex(randomblob(16))),?1,?2,item_type,resource_id,snapshot_json,background_id,background_snapshot_json,notes,audio_asset_id,audio_snapshot_json,audio_volume,audio_muted,audio_loop,strftime('%Y-%m-%dT%H:%M:%fZ','now')
        FROM schedule_items WHERE id=?3 RETURNING id)").bind(1,id).bind(2,to_wstring(pos)).bind(3,item.id).one();
        if(!copy.empty()){++pos;continue;}
        wstring slides=L"[]";
        for(size_t i=0;i<item.slides.size();++i){
            const auto& section=item.slideSection(i);
            slides=Query(db,"SELECT json_insert(?1,'$[#]',json_object('content',?2,'tagType',?3,'tagLabel',?4))")
                .bind(1,slides).bind(2,item.slides[i]).bind(3,wstring(sectionTypeForWire(section))).bind(4,section.label).one();
        }
        auto snapshot=Query(db,R"(SELECT json_object('type','scripture','versionCode',t.code,'versionName',t.name,
            'reference',?2,'showReference',json('true'),'splitMode','combined',
            'verses',json_array(json_object('chapter',v.chapter,'verse',v.verse,'text',v.text)),'slides',json(?3))
            FROM bible_verses v JOIN bible_versions t ON v.version_id=t.id WHERE v.id=?1)")
            .bind(1,item.id).bind(2,item.title).bind(3,slides).one();
        if(snapshot.empty()&&!item.media.empty())
            snapshot=Query(db,R"(SELECT json_object('type','media','assetId',id,'name',name,'kind',kind,'path',coalesce(managed_path,source_path),
                'managed',json(iif(managed_path IS NULL,'false','true')),'mime',mime,'durationMs',duration_ms,'width',width,'height',height,'sha256',sha256,
                'fit','contain','loopPlayback',json('false'),'volume',1) FROM media_assets WHERE id=?)").bind(1,item.id).one();
        if(snapshot.empty()&&item.kind==ItemKind::Scripture)
            snapshot=Query(db,R"(SELECT json_object('type','scripture','versionCode',?2,'versionName',?3,'reference',?1,
                'showReference',json('true'),'splitMode','combined','verses',json('[]'),'slides',json(?4)))")
                .bind(1,item.title).bind(2,item.editionCode).bind(3,item.editionName).bind(4,slides).one();
        if(snapshot.empty()&&item.kind==ItemKind::Blank)
            snapshot=Query(db,"SELECT json_object('type','blank','label',?1)").bind(1,item.title).one();
        if(snapshot.empty()&&!item.slides.empty())
            snapshot=Query(db,"SELECT json_object('type','song','title',?1,'slides',json(?2),'songId',nullif(?3,''))")
                .bind(1,item.title).bind(2,slides).bind(3,item.id).one();
        if(snapshot.empty())throw runtime_error("Materi tidak ada di pustaka.");
        Query(db,R"(INSERT INTO schedule_items(id,schedule_id,position,item_type,resource_id,snapshot_json,notes,created_at)
            VALUES(lower(hex(randomblob(16))),?1,?2,?3->>'type',nullif(?4,''),?3,?5,strftime('%Y-%m-%dT%H:%M:%fZ','now')))")
            .bind(1,id).bind(2,to_wstring(pos++)).bind(3,snapshot).bind(4,item.id).bind(5,item.notes).row();
    }
    tx.commit();
}
}
