from pathlib import Path
import hashlib, json, os, sqlite3, stat, sys, tempfile, warnings, zipfile
folder = Path(sys.argv[1]).absolute()
folder.mkdir(parents=True, exist_ok=True)
with tempfile.TemporaryDirectory() as tmp:
    p = Path(tmp)/'test.db'
    db = sqlite3.connect(p)
    db.executescript("PRAGMA journal_mode=WAL; CREATE TABLE schema_migrations(version INTEGER PRIMARY KEY); INSERT INTO schema_migrations VALUES (1), (2); CREATE TABLE songs(id TEXT, title TEXT); INSERT INTO songs VALUES ('x','Synthetic Singer');")
    db.commit()
    dest = sqlite3.connect(Path(tmp)/'snapshot.db')
    db.backup(dest)
    dest.close()
    db.close()
    data = (Path(tmp)/'snapshot.db').read_bytes()
def decl(name, content):
    return dict(path=name, sha256=hashlib.sha256(content).hexdigest(), size_bytes=len(content))
def archive(version='good', name='media/épreuve.wav', payload=b'fixture-orig', db=data, **settings):
    manifest=dict(format_version=1, app_version='1.3.5', created_at='2026-12-18T00:00:00Z', kind='manual',
                  app_schema_version=2, database=decl('library.db',db), files=[decl(name,payload)])
    header = settings.pop('header', {})
    manifest.update(header)
    if settings.pop('bad_hash', False): manifest['files'][0]['sha256']='0'*64
    if settings.pop('bad_size', False): manifest['files'][0]['size_bytes']+=1
    f = folder/(version+'.abbackup')
    with zipfile.ZipFile(f,'w') as z:
        for path,content,method in [('library.db',db,zipfile.ZIP_DEFLATED),
                                    ('manifest.json',json.dumps(manifest).encode(),zipfile.ZIP_DEFLATED),
                                    (name,payload,zipfile.ZIP_STORED)]:
            info=zipfile.ZipInfo(path)
            info.compress_type=method
            if path==name and settings.get('symlink'):
                info.create_system=3; info.external_attr=(stat.S_IFLNK|0o644)<<16
            with z.open(info,'w',force_zip64=True) as fp:
                fp.write(content)
        if settings.get('extra'): z.writestr('extra',b'payload')
        if settings.get('duplicate'):
            with warnings.catch_warnings():
                warnings.simplefilter('ignore')
                z.writestr(name,b'duplicate')
    return f
archive()
archive('empty',payload=b'')
archive('traversal','media/../evil')
archive('unc','media/\\network')
archive('symlink',symlink=True)
archive('extra',extra=True)
archive('duplicates',duplicate=True)
archive('checksum',bad_hash=True)
archive('size',bad_size=True)
archive('schema',header={'app_schema_version':99})
archive('schema-mismatch',header={'app_schema_version':1})
archive('format',header={'format_version':99})
archive('bad-db',db=b'not a database')
archive('reserved','media/NUL.wav')
archive('outside','config/app.json')
archive('db-path',header={'database':decl('other.db',data)})
(f:=folder/'corrupt.abbackup').write_bytes(b'not a zip')
