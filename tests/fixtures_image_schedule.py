from pathlib import Path
import hashlib,json,struct,sys,zipfile,zlib
p=Path(sys.argv[1]); p.mkdir(parents=True,exist_ok=True)
def chunk(t,b):
    return struct.pack('>I',len(b))+t+b+struct.pack('>I',zlib.crc32(t+b))
def png(w=1,h=1,animated=False,bad=False,filter_code=0):
    return (b'\x89PNG\r\n\x1a\n'+chunk(b'IHDR',struct.pack('>IIBBBBB',w,h,8,2,0,0,0))
        +(chunk(b'acTL',struct.pack('>II',1,0)) if animated else b'')
        +chunk(b'IDAT',b'bad' if bad else zlib.compress(bytes([filter_code,17,34,51])))+chunk(b'IEND',b''))
def generate(label, raw=None, name='assets/demo.png', edit=None, stray=False):
    raw=png() if raw is None else raw
    sha=hashlib.sha256(raw).hexdigest()
    title='Gambar Uji'
    snap=dict(type='media',assetId=None,name='Gambar PNG',kind='image',path=name,managed=True,mime='image/png',durationMs=None,width=1,height=1,sha256=sha,fit='contain',loopPlayback=False,volume=1)
    descriptor=dict(path=name,sha256=sha,size_bytes=len(raw),mime='image/png',original_name='demo.png')
    m=dict(format_version=1,app_version='1.3.5',project_id='e59b4c48-de33-4874-a885-40df9b24dd0f',title=title,created_at='2026-12-18T00:00:00Z',schedule_file='schedule.json',assets=[descriptor],missing_external_assets=[],licence_notices=[])
    song=dict(itemType='song',snapshot=dict(type='song',songId=None,title='Nyanyian',slides=[dict(content='Lirik uji',tagType='verse',tagLabel='')],showLabels=False),audio=None,backgroundSnapshot=None,notes=None,audioVolume=1,audioMuted=False,audioLoop=True)
    image=dict(itemType='media',snapshot=snap,audio=None,backgroundSnapshot=None,notes='Panggung',audioVolume=1,audioMuted=False,audioLoop=True)
    s=dict(formatVersion=1,appVersion='1.3.5',exportedAt='2026-12-18T00:00:00Z',title=title,serviceDate=None,operator=None,notes=None,items=[song,image,song])
    if edit: edit(m,s,image,snap,descriptor)
    with zipfile.ZipFile(p/(label+'.abw'),'w',zipfile.ZIP_DEFLATED) as z:
        z.writestr('manifest.json',json.dumps(m));z.writestr('schedule.json',json.dumps(s));z.writestr(name,raw)
        if stray: z.writestr('assets/unused.png',raw)
generate('good')
generate('unknown-asset',stray=True)
generate('animated',raw=png(animated=True))
generate('bad-stream',raw=png(bad=True))
generate('bad-filter',raw=png(filter_code=9))
generate('upper-case',name='assets/demo.PNG')
generate('too-big-dimensions',raw=png(w=99999))
generate('png-crc',raw=png()[:-1]+b'\0')
generate('checksum',edit=lambda m,s,i,sn,d:(d.update(sha256='0'*64),sn.update(sha256='0'*64)))
generate('size',edit=lambda m,s,i,sn,d:d.update(size_bytes=d['size_bytes']+1))
generate('unmanaged',edit=lambda m,s,i,sn,d:sn.update(managed=False))
generate('external',edit=lambda m,s,i,sn,d:sn.update(path='https://untrusted.invalid/img.png'))
generate('video',name='assets/video.mp4',edit=lambda m,s,i,sn,d:sn.update(kind='video',mime='video/mp4'))
generate('audio',name='assets/music.wav',edit=lambda m,s,i,sn,d:sn.update(kind='audio',mime='audio/wav'))
generate('attached-audio',edit=lambda m,s,i,sn,d:i.update(audio={'path':'assets/external.wav'}))
generate('attached-background',edit=lambda m,s,i,sn,d:i.update(backgroundSnapshot={'assetPath':'assets/external.png'}))
generate('missing-external',edit=lambda m,s,i,sn,d:m.update(missing_external_assets=[{'name':'x'}]))
generate('traversal',name='assets/../evil.png')

def missing_editions(m,s,i,sn,d):
    s['items'][0]=dict(itemType='scripture',snapshot=dict(type='scripture',reference='Yohanes 3:16',slides=[dict(content='Ayat uji')]),audio=None,backgroundSnapshot=None)
    s['items'][2]=dict(itemType='scripture',snapshot=dict(type='scripture',reference='Mazmur 1:1',versionCode=None,versionName=None,slides=[dict(content='Ayat uji lain')]),audio=None,backgroundSnapshot=None)
generate('missing-editions',edit=missing_editions)