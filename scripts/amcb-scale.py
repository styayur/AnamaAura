"""AMCB v2 local Windows replay. Use an empty output and the pinned checkouts."""
import sys, os, json, subprocess, tempfile, hashlib, time, math, tarfile, io
from pathlib import Path
import psutil
exe, repo, rg, output = map(Path,sys.argv[1:])
report={'sha':subprocess.check_output(['git','-C',repo,'rev-parse','HEAD'],text=True).strip(),
'binary_sha256':hashlib.sha256(exe.read_bytes()).hexdigest(),'checks':{},'samples':{}}
def sample(key, start):
    report['samples'].setdefault(key,[]).append(round((time.perf_counter()-start)*1000,4))
def launch():
    return subprocess.Popen([exe],stdin=subprocess.PIPE,stdout=subprocess.PIPE,env=dict(os.environ,LOCALAPPDATA=str(base)))
def close():
    child.stdin.close()
    if child.wait(timeout=15):raise RuntimeError('server exit')
def call(name, error=False, **kwargs):
    req={'jsonrpc':'2.0','id':1,'method':'tools/call','params':{'name':name,'arguments':kwargs}}
    child.stdin.write(json.dumps(req).encode()+b'\n')
    child.stdin.flush()
    r=json.loads(child.stdout.readline())['result']
    if bool(r.get('isError'))!=error:raise RuntimeError(name,r.get('content',[{}])[0].get('text','')[:80] if not error else 'expected error')
    return r['content'][0]['text'] if error else r['structuredContent']
def check(name, condition):
    report['checks'][name]=bool(condition)
with tempfile.TemporaryDirectory(prefix='aura-v2-') as tmp:
    base=Path(tmp)
    root=base/'工程'
    cfg=base/'LocalContextEngine/settings.json'
    cfg.parent.mkdir()
    for label,path,rev,dirs in [('aura',repo,'50544e8f22e0207933bd6de47ea523dc366a7319',['crates','apps/desktop/src','scripts']),('rg',rg,'4649aa9700619f94cf9c66876e9549d83420e16c',['crates'])]:
        archive=subprocess.check_output(['git','-C',path,'archive',rev,'--',*dirs])
        with tarfile.open(fileobj=io.BytesIO(archive)) as stream:
            for item in stream:
                if not item.isfile() or Path(item.name).suffix not in {'.toml','.rs','.py','.ts','.tsx','.js','.mjs','.cpp','.c'}:continue
                target=root/label/item.name
                if not target.resolve().is_relative_to(root.resolve()):raise RuntimeError('path')
                target.parent.mkdir(exist_ok=True,parents=True)
                target.write_bytes(stream.extractfile(item).read())

    import shutil
    # Stress bounds using full trees with identical content. No additional labels.
    for i in range(1,9):
        for name in ('aura','rg'):
            shutil.copytree(root/name, root/f'{name}{i}')
    report['files']=sum(p.is_file() for p in root.rglob('*'))
    report['disk_bytes']=sum(p.stat().st_size for p in root.rglob('*') if p.is_file())
    check('fixed_corpus',report['files']==1944 and report['disk_bytes']==23036418)
    cfg.write_text(json.dumps({'contentRoots':[str(root)],'indexedDrives':[]}))
    child=launch()
    try:
        for i in range(13):
            t=time.perf_counter()
            try:
                r=call('search_content',query='FileProvider',extension='rs',limit=10)
            except RuntimeError as e:
                sample('first_text' if not i else 'warm_text',t)
                report.setdefault('coverage',[]).append({'error':str(e)})
                check('coverage_'+str(i), c['visited']==2655 and not c['unreadable'] and not c['deadline'] and c['deduplicated']>0)
            check('hits_'+str(i),len(r['results'])==10 and all(h['verified'] and h['path'].endswith('.rs') and Path(h['path']).resolve().is_relative_to(root.resolve()) for h in r['results']))
            check('bounded_' +str(i),False)
                continue
            sample('warm_text' if i else 'first_text',t)
            c=r['coverage']
            report.setdefault('coverage',[]).append(c)
            check('coverage_'+str(i), c['visited']==2655 and not c['unreadable'] and not c['deadline'] and c['deduplicated']>0)
            check('hits_'+str(i),len(r['results'])==10 and all(h['verified'] and h['path'].endswith('.rs') and Path(h['path']).resolve().is_relative_to(root.resolve()) for h in r['results']))
            check('bounded_' +str(i), c['truncated'] and c['tokens']<=500000 and c['bytes']<=16777216 and len(r['results'])<=10)
        exact=call('search_content',query='FileProvider',mode='literal',extension='rs',limit=10)
        check('literal', bool(exact['results']) and all('FileProvider' in hit['snippet'] for hit in exact['results']))
        p=psutil.Process(child.pid)
        report.update(peak_working_set=p.memory_info().peak_wset,cpu_seconds=sum(p.cpu_times()[:2]))
    finally: close()
    cfg.write_text('{}')
    child=launch()
    try:
        check('revoke_after_restart',not call('search_content',query='FileProvider')['results'] and not call('search',kind='workspace')['results'])
    finally:close()
report['latency_ms']={key:{p:sorted(rows)[math.ceil(p*len(rows)/100)-1] for p in (50,95,99)} for key,rows in report['samples'].items()}
with output.open('x') as handle:json.dump(report,handle,indent=2)
print(report['checks'],report['latency_ms'])
if not all(report['checks'].values()):sys.exit(1)
