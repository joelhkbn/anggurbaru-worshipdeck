import hashlib, json, re, sqlite3, struct, sys, tempfile, zipfile, zlib
from pathlib import Path
rust=Path(sys.argv[1]).read_text(encoding='utf-8')
out=Path(sys.argv[2]); out.mkdir(exist_ok=True)
protected=out/'protected'; protected.mkdir(exist_ok=True)
(protected/'library.db').write_bytes(b'protected fixture sentinel')
migration={i: re.search(r'const MIGRATION_'+str(i)+r': &str = r#"(.*?)"#;',rust,re.S).group(1) for i in (1,2)}
def make(label, version=1, media=False, asset=False, inject=False, dangling=False, variant=None):
    good_media={'media/video/support.mp4':b'fixture bytes not played',
                'thumbnails/support.png':b'fixture thumbnail bytes not decoded'}
    packed=good_media.copy() if variant and variant.startswith('managed_') else {}
    if variant=='managed_collision': packed['media/video/SUPPORT.mp4']=packed['media/video/support.mp4']
    if variant=='managed_hierarchy': packed['media/video/support.mp4/child']=b'assumed directory'
    if variant=='managed_missing': del packed['media/video/support.mp4']
    if variant=='managed_console': packed['media/video/CONOUT$']=b'console device'
    if variant=='managed_fragment': packed['projects/unsupported.abw']=b'project'
    with tempfile.TemporaryDirectory() as t:
        directory=Path(t)
        db=sqlite3.connect(directory/'live.db')
        db.executescript("PRAGMA journal_mode=WAL; CREATE TABLE IF NOT EXISTS schema_migrations (version INTEGER PRIMARY KEY, applied_at TEXT NOT NULL);")
        for i in range(1,version+1):
            db.executescript(migration[i])
            db.execute("INSERT INTO schema_migrations VALUES (?, 'now')",(i,))
        db.executescript("""
            INSERT INTO songs(id,title,created_at,updated_at) VALUES('s1','Murni É','now','now');
            INSERT INTO song_slides(id,song_id,position,tag_type,content) VALUES('sl','s1',0,'verse','Bait satu');
            INSERT INTO schedules(id,title,created_at,updated_at) VALUES('a1','Ibadah','now','now');
            INSERT INTO schedule_items(id,schedule_id,position,item_type,resource_id,snapshot_json,notes,created_at)
              VALUES('i1','a1',0,'song','s1','{"type":"song","title":"Murni","slides":[{"content":"Bait satu","tagType":"verse","tagLabel":""}]}','jangan berubah','now');
        """)
        if media: db.execute("INSERT INTO media_assets(id,name,kind,source_path,created_at) VALUES('m','Legacy media','video','C:/external.mp4','now')")
        if inject: db.execute("CREATE TRIGGER incompatible AFTER INSERT ON songs BEGIN DELETE FROM schedules; END")
        if dangling: db.execute("INSERT INTO song_slides(id,song_id,position,tag_type,content) VALUES ('x','ghost',0,'verse','orphan')")
        if variant and variant.startswith('managed_'):
            medium='media/video/support.mp4'
            digest=hashlib.sha256(good_media[medium]).hexdigest()
            if variant=='managed_catalog_hash': digest='9'*64
            db.execute("INSERT INTO media_assets(id,name,kind,source_path,managed_path,sha256,thumbnail_path,imported,created_at) VALUES (?,?,?,?,?,?,?,?,?)",
                       ('video','Fixture video','video','//never-open.test/share/video.mp4',medium,digest,'thumbnails/support.png',1,'now'))
            snap=dict(type='media',assetId='video',name='Fixture video',kind='video',
                      path=medium,managed=True,sha256=digest)
            if variant=='managed_external': snap['path']='//never-open.test/share/video.mp4'
            if variant=='managed_link_mismatch': snap['assetId']='other'
            payload=json.dumps(snap)
            if variant=='managed_duplicate':
                payload=payload[:-1]+',"path":"https://never-open.test/duplicate"}'
            db.execute("INSERT INTO schedule_items(id,schedule_id,position,item_type,resource_id,snapshot_json,created_at) VALUES(?,?,?,?,?,?,?)",
                       ('i2','a1',1,'media','video',payload,'now'))
        if variant and variant.startswith('managed_bg_'):
            path='media/image/back.png'
            def chunk(kind, value):
                return struct.pack('>I',len(value))+kind+value+struct.pack('>I',zlib.crc32(kind+value))
            packed[path]=(b'\x89PNG\r\n\x1a\n'+chunk(b'IHDR',struct.pack('>IIBBBBB',1,1,8,2,0,0,0))
                          +chunk(b'IDAT',zlib.compress(b'\x00\x12\x34\x56'))+chunk(b'IEND',b''))
            (out/'expected-background.png').write_bytes(packed[path])
            digest=hashlib.sha256(packed[path]).hexdigest()
            db.execute("INSERT INTO media_assets(id,name,kind,managed_path,sha256,imported,created_at) VALUES ('img','Backdrop','image',?,?,1,'now')",(path,digest))
            db.execute("INSERT INTO backgrounds(id,name,kind,asset_id,created_at) VALUES('b','Backdrop','image','img','now')")
            bg=dict(id='b',name='Backdrop',kind='image',color=None,gradient=None,assetPath=path,
                    assetManaged=True,mime='image/png',fit='cover',sha256=digest)
            if variant=='managed_bg_path': bg['assetPath']='C:/external.png'
            if variant=='managed_bg_unbound': bg['id']='other'
            if variant=='managed_bg_digest': bg['sha256']='9'*64
            if variant=='managed_bg_number': bg['assetManaged']=1
            snapshot=json.dumps(bg)
            if variant=='managed_bg_duplicate': snapshot=snapshot[:-1]+',"assetPath":"C:/external.png"}'
            db.execute("UPDATE schedule_items SET background_snapshot_json=?,background_id='b' WHERE id='i1'",(snapshot,))
            if variant=='managed_bg_absent': db.execute("UPDATE schedule_items SET background_snapshot_json=NULL WHERE id='i1'")
        if variant=='song_path':
            db.execute("UPDATE schedule_items SET snapshot_json=?",(json.dumps(dict(type='song',title='x',path=r'\\external\song.mp4')),))
        if variant=='verse_path':
            db.execute("UPDATE schedule_items SET item_type='scripture',snapshot_json=?",(json.dumps(dict(type='scripture',reference='Ayb 3:1',path='C:/later.mp4')),))
        if variant=='mismatch':
            db.execute("UPDATE schedule_items SET snapshot_json=?",('{"type":"media"}',))
        if variant=='managed_marker':
            db.execute("UPDATE schedule_items SET snapshot_json=?",('{"type":"song","managed":true}',))
        if variant=='non_object':
            db.execute("UPDATE schedule_items SET snapshot_json=?",('[]',))
        if variant=='malformed':
            db.execute("UPDATE schedule_items SET snapshot_json=?",('{"bad"',))
        if variant=='bg_managed':
            db.execute("UPDATE schedule_items SET background_snapshot_json=?",('{"kind":"color","assetManaged":true}',))
        if variant=='bg_color_path':
            db.execute("UPDATE schedule_items SET background_snapshot_json=?",(json.dumps(dict(kind='color',color=r'\\external\file.jpg')),))
        if variant=='bg_color':
            db.execute("INSERT INTO backgrounds(id,name,kind,color,created_at) VALUES('b','B','color','#ABCDEF','now')")
        if variant=='audio_not_object':
            db.execute("UPDATE schedule_items SET audio_snapshot_json=?",('["unsafe"]',))
        if variant=='audio_malformed':
            db.execute("UPDATE schedule_items SET audio_snapshot_json=?",('{"unsafe"',))
        db.commit()
        snapshot=sqlite3.connect(directory/'library.db')
        db.backup(snapshot); snapshot.close(); db.close()
        raw=(directory/'library.db').read_bytes()
    def row(path,blob):
        return dict(path=path,sha256=hashlib.sha256(blob).hexdigest(),size_bytes=len(blob))
    files={'media/test.wav':b'synthetic asset'} if asset else packed
    m=dict(format_version=1,app_version='1.0.0',created_at='2026-12-18T00:00:00Z',kind='manual',app_schema_version=version,
           database=row('library.db',raw),files=[row(k,v) for k,v in files.items()])
    with zipfile.ZipFile(out/(label+'.abbackup'),'w') as z:
        for k,blob in {'library.db':raw,'manifest.json':json.dumps(m).encode(),**files}.items():
            info=zipfile.ZipInfo(k); info.compress_type=zipfile.ZIP_DEFLATED
            with z.open(info,'w',force_zip64=True) as writer: writer.write(blob)
make('v1')
make('v2',version=2)
make('db-media',media=True)
make('packed-media',asset=True)
make('injected-schema',inject=True)
make('invalid-fk',dangling=True)

for variant in ('song_path','verse_path','mismatch','managed_marker','non_object','malformed','bg_managed',
                'bg_color_path','bg_color','audio_not_object','audio_malformed'):
    make(variant,variant=variant)
for variant in ('managed_good','managed_missing','managed_collision','managed_hierarchy','managed_fragment',
                'managed_catalog_hash','managed_external','managed_link_mismatch','managed_console','managed_duplicate'):
    make(variant,variant=variant)
make('managed_v2',version=2,variant='managed_good')
for variant in ('managed_bg_valid','managed_bg_path','managed_bg_unbound','managed_bg_digest',
                'managed_bg_number','managed_bg_duplicate','managed_bg_absent'):
    make(variant, version=2, variant=variant)
