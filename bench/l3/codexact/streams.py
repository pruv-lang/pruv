"""Differential checks for typed event streams against pinned activity factories."""
from pathlib import Path
import argparse
import hashlib
import json
import os
import shutil
import subprocess
import tempfile
import sys

sys.dont_write_bytecode = True
from shape import compare

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
PIN = 'ff223ee4f'
SOURCES = ['src/shared', 'src/logic/request-raise.ts'] + [
    'src/backend/' + name + '.ts' for name in (
        'provider-accounts', 'app-tool-names', 'engine-contract', 'browser-tools',
        'app-action-descriptions', 'shell-delegation-check', 'codex-activity', 'claude-activity')]
RUST = [shutil.which('rustc') or Path.home()/'.cargo/bin/rustc', '--edition=2021', '-O', '-Awarnings']
CLANG = os.getenv('CLANG', '/opt/homebrew/opt/llvm@22/bin/clang' if Path('/opt/homebrew/opt/llvm@22/bin/clang').exists() else 'clang')
PRUVC = os.getenv('PRUVC_RS', ROOT/'pruvc-rs/target/release/pruvc')


def source_hash(archive):
    files = [archive / rel for rel in SOURCES[1:]]
    files.extend(sorted((archive / 'src/shared').rglob('*.ts')))
    digest = hashlib.sha256()
    for path in files:
        digest.update(path.relative_to(archive).as_posix().encode() + b'\0')
        digest.update(hashlib.sha256(path.read_bytes()).digest())
    return digest.hexdigest()


def digest(value):
    return hashlib.sha256(json.dumps(value, sort_keys=True, separators=(',', ':')).encode()).hexdigest()


def test(folder, engine, lane, archive, timing):
    work = folder/'work'
    work.mkdir(exist_ok=True)
    def run(*cmd, **kw):
        return subprocess.run(cmd, cwd=folder, check=True, **kw)
    result = run('node', HERE/'oracle.mjs', archive, engine, lane, capture_output=False, stdout=subprocess.PIPE)
    cases = [json.loads(row) for row in result.stdout.splitlines()]
    assert cases
    data = ''.join(x+'\n' for x,_ in cases).encode()
    hashes = [{'ts':digest(y)} for _,y in cases]
    manifest = ['--manifest',lane+'.json'] if (folder/(lane+'.json')).exists() else []
    base = work/lane
    run(PRUVC, lane+'.pruv', *manifest, '--emit','rs','-o',str(base)+'_rust.rs',
        '--also-llvm',base.with_suffix('.ll'),str(base)+'_llvm.rs','--proof-cache',work/'proofs')
    modules = [lane]
    if engine == 'codex' and lane == 'tools':
        modules.append('display')
    elif engine == 'claude' and lane == 'files':
        modules.append('paths')
    for module in modules:
        shapes = list(compare(folder,module))
        delta = [row for row in shapes if row[2] is not None and row[2]!=row[3]]
        if delta:
            raise ValueError(f'{module}: review changed loop sites {delta}')
        print(module, len(shapes), 'functions checked', flush=True)
    for tag in ['rust','llvm']:
        shutil.copyfile(str(base)+'_'+tag+'.rs', base.with_suffix('.rs'))
        flags = []
        if tag == 'llvm':
            run(CLANG,'-O2','-c',base.with_suffix('.ll'),'-o',base.with_suffix('.o'))
            run(CLANG,'-O2','-std=c11','-DPRUV_RUST_ALLOCATOR','-c',ROOT/'pruvc/runtime.c','-o',work/'rt.o')
            flags = ['--cfg','llvm','-C','link-arg='+str(base)+'.o','-C','link-arg='+str(work/'rt.o')]
        run(*RUST, lane+'_test.rs', *flags, '-o',base)
        lines = run(base,input=data,stdout=subprocess.PIPE).stdout.splitlines()
        assert len(lines) == len(cases), (lane,len(lines),len(cases))
        failures = []
        split_pairs = set()
        known = {16,17,19,40,41,43} if (engine,lane)==('claude','tools') else set()
        for i,line in enumerate(lines):
            h,p = map(json.loads,line.split(b'\t'))
            hashes[i].update(hand=digest(h), **{tag:digest(p)})
            if i in known:
                # Keep the raw TS digest. Only an orphan high surrogate at the end of
                # detail may differ. No other field or native-to-native mismatch passes.
                expected = json.loads(json.dumps(cases[i][1]))
                for event in expected:
                    row = event.get('activity', {})
                    text = row.get('detail','')
                    if text and 0xd800 <= ord(text[-1]) <= 0xdbff:
                        row['detail'] = text[:-1]
                        split_pairs.add(i)
                if digest(expected) == digest(h) == digest(p):
                    continue
            if len(set(hashes[i].values())) > 1:
                failures.append(i)
                if len(failures) <= 3:
                    print(i, 'ts', str(cases[i][1])[:800], 'hand',str(h)[:800],tag,str(p)[:800])
        assert split_pairs == known, (split_pairs,known)
        print(lane,tag,len(lines),'raw mismatches',sum(x['ts']!=x[tag] for x in hashes),
              'split pairs',len(split_pairs),'unexpected',len(failures),flush=True)
        if failures:
            raise SystemExit(failures[:20])
        if timing and (lane in {'commands','collab','native','notices'} or (engine,lane)==('claude','activity')):
            run(base, '--timing', input=data)
    (work/(lane+'_hashes.json')).write_text(json.dumps(hashes))


def main(engine, lanes):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--lair-copy',type=Path)
    parser.add_argument('--lane',choices=lanes)
    parser.add_argument('--timing', action='store_true', help="Measure selected same-shape streams with 9 alternating pairs")
    args = parser.parse_args()
    folder = HERE.parent/(engine+'act')
    def check(src):
        if source_hash(src) != 'c0a12108281728dc10755f02b648151ebf53925496a596600bd748d87ce664b7':
            raise RuntimeError(f'Unexpected Lair sources, expected {PIN}')
        for lane in [args.lane] if args.lane else lanes:
            test(folder,engine,lane,src,args.timing)
    if args.lair_copy:
        check(args.lair_copy.resolve())
    else:
        with tempfile.TemporaryDirectory(dir='/tmp',prefix='shadowact1_',suffix='_lair') as src:
            print(src,flush=True)
            repo = os.getenv('LAIR_REPO', Path.home()/'Projects/lair')
            with subprocess.Popen(['git','-C',repo,'archive',PIN,*SOURCES],stdout=subprocess.PIPE) as arc:
                subprocess.run(['tar','-x','-C',src],stdin=arc.stdout,check=True)
                if arc.wait():
                    raise RuntimeError('archive failed')
            check(Path(src))


if __name__ == '__main__':
    main('codex', ['activity','native','commands','tools','media','notices','collab'])
