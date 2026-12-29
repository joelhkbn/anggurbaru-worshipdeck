from pathlib import Path
import json, stat, sys, warnings, zipfile
out=Path(sys.argv[1]); out.mkdir(parents=True, exist_ok=True)
m=dict(format_version=1,project_id='e59b4c48-de33-4874-a885-40df9b24dd0f',title='Ibadah Uji É',schedule_file='schedule.json',assets=[])
s=dict(formatVersion=1,title=m['title'],items=[dict(itemType='song',snapshot=dict(type='song',title='Judul É',slides=[dict(content='Dua\nbaris',tagType='verse',tagLabel='Verse 2'),dict(content='Reff',tagType='chorus',tagLabel='Chorus'),dict(content='Chorus')]),notes='operator',audio=dict(path='\\untrusted\test')),dict(itemType='scripture',snapshot=dict(type='scripture',reference='Ayb 3:1',slides=[dict(content='Ayat demo')]))])
def make(label, manifest=m, schedule=s, extra=None, repeat=False, symlink=False):
    with zipfile.ZipFile(out/(label+'.abw'),'w',zipfile.ZIP_DEFLATED) as z:
        z.writestr('manifest.json',json.dumps(manifest))
        z.writestr('schedule.json',json.dumps(schedule))
        if extra: z.writestr(extra,b'x')
        if symlink:
            entry=zipfile.ZipInfo('assets/link.wav')
            entry.create_system=3
            entry.external_attr=(stat.S_IFLNK|0o644)<<16
            z.writestr(entry,b'../x')
        if repeat:
            with warnings.catch_warnings():
                warnings.simplefilter('ignore')
                z.writestr('schedule.json','{}')
make('good')
make('traversal',extra='assets/../escape')
make('external',extra='\\evil')
make('duplicate',repeat=True)
make('symlink',symlink=True)
make('manifest',manifest=dict(m,format_version=33))
make('title',schedule=dict(s,title='mismatch'))
make('malformed',schedule=dict(s,items=[dict(itemType='song',snapshot=dict(type='logo'))]))
make('empty',schedule=dict(s,items=[]))
