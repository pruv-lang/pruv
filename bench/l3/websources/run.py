#!/usr/bin/env python3
"""Run the LMAP-TD oracle, differential checks, mutants and smoke measurements."""
import argparse
from collections import Counter
from hashlib import sha256
import json
import os
from pathlib import Path
import random
import re
import shutil
import statistics
import subprocess
import sys
import tempfile

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / 'tests'))
from llvm_lto import bench_link_args

SOURCE = Path('src/shared/web-sources.ts')
COMMIT = '6fc47362c'
BACKENDS = ('rust', 'llvm')
MUTANTS = (
    ('permit_wildcard', '|| b == 42', ''),
    ('label_max_62', 'i - start >= 63', 'i - start >= 62'),
    ('site_limit_11', 'if len(sites) > 10', 'if len(sites) > 11'),
    ('ipv4_boundary', 'b <= 31)', 'b < 31)'),
    ('ipv6_omit_link_local', '|| first / 64 == 1018', ''),
    ('track_only_exact_utm', 'end - lo >= 4', 'end - lo == 4'),
    ('drop_hashbang', 'if len(hash) >= 2 && hash[0] == 35 && (hash[1] == 47 || hash[1] == 33)', 'if len(hash) >= 2 && hash[0] == 35 && hash[1] == 47'),
    ('omit_second_alias', '    match alias_b {\n        Some(b) => { if string_eq(b, key) { return true; } }\n        None => {}\n    }\n', ''),
    ('ignore_cited_rank', 'if source.cited { return 3; }', 'if source.cited { return 0; }'),
    ('fit_drop_boundary', 'if vec_get::<FitSrc>(sources, i).url_len <= 2048', 'if vec_get::<FitSrc>(sources, i).url_len < 2048'),
)


def run(args, env, check=True):
    return subprocess.run(list(map(str, args)), cwd=HERE, env=env, check=check,
                          capture_output=True, text=True, timeout=100)


def source_copy(arg, scratch, env):
    if arg:
        return arg.resolve()
    lair = env.get('LAIR_REPO', str(Path.home() / 'Projects/lair'))
    pinned = run(['git', '-C', lair, 'show', f'{COMMIT}:{SOURCE}'], env)
    dest = scratch / 'lair' / SOURCE
    dest.parent.mkdir(parents=True)
    dest.write_text(pinned.stdout, encoding='utf8')
    return scratch / 'lair'


def judge(cases, source, scratch, env):
    js = ['node', HERE / 'judge.mjs', source]
    data = (source / SOURCE).read_bytes()
    assert sha256(data).hexdigest() == "3b84e9cca5cfc73a94da9a516099e67ff043c4b29e238831f8b14533e8fd495e", COMMIT
    lines = data.decode("utf8").splitlines()
    cuts = json.loads(run([*js, '-', '--print-cuts'], env).stdout)
    for cut in cuts:
        piece = cut.splitlines()
        assert any(lines[i:i+len(piece)] == piece for i in range(len(lines))), piece[0]
    path = scratch / 'inputs.json'
    path.write_text(json.dumps(cases), encoding='utf8')
    result = run([*js, path], env, check=False)
    if result.returncode:
        raise RuntimeError(result.stderr)
    rows = [json.loads(line) for line in result.stdout.splitlines()]
    assert len(rows) == len(cases)
    for case, (spec, lair, _) in zip(cases, rows):
        if spec == lair:
            continue
        kind, value = case[:2]
        values = value if kind == "sites" and isinstance(value, list) else [value]
        assert kind in ("site", "sites") and any(
            isinstance(text, str) and not text.isascii() for text in values
        ), (case, spec, lair)
    return rows


def gen_cases(seed, count):
    rng = random.Random(seed)
    domains = [' example.COM ', 'xn--bcher-kva.de', 'x', 'a-b.com', '1a.2', '127.0.0.1', 'a..b',
               'x.', '-a', 'a-', '*.host', 'a/b', 'a b', 'a\x0bb', '', '\t', None, 3,
               'a'*63, 'a'*64, 'a'*63+'.'+'b'*63+'.'+'c'*63+'.'+'d'*61,
               'x'*254, '\u00a0A\u00a0', 'K.test', 'é'*127]
    hosts = ['localhost', '.localhost', 'A.LOCALHOST', 'local', 'a.Local', 'badlocalhost',
             '127.0.0.1', '127.999.999.999', '10.0.0.9', '010.9.9.9', '100.64.0.1',
             '172.15.1.5', '172.16.1.5', '172.31.1.5', '172.32.1.5', '192.168.0.1',
             '169.254.9.9', '0.0.0.0', '[::1]', '[FC00::]', '[fdff::]', '[fe7f::]',
             '[fe80::]', '[febf::]', '[fec0::]', '[fc00:z]', 'fc00::', '127.0.0', '']
    tails = ['', '?', '?&&', '?utm_foo=a&&x=2&FbClId=2&GCLID&=v&x=3', '?utm_=x&utm=x', '?a=%26&b=2', '?é=é']
    statuses = [None, 'ok', 'failed', 'unknown']
    base = 'https://example.com/'
    alias = 'https://alias.test/'
    own = [[1, base+'a', 'ok', [alias+'a',alias+'b']], [2, base+'b', 'failed']]
    old = [[[3, base+'a','unknown'], [4, base+'c','ok']], [[5,base+'c',None]]]
    cases = [['site', x] for x in domains] + [['local', x] for x in hosts]
    cases += [['sites', x] for x in (None, 'x', [], ['A',' a ', 'B'], ['a',None,'a/b'], ['a/b',None],
                                     [f's{i}' for i in range(10)], [f's{i}' for i in range(11)],
                                     [f's{i}' for i in range(11)]+['a/b'])]
    cases += [['tail', query, hash_] for query in tails for hash_ in ('', '#no', '#/route', '#!route', '#')]
    cases += [['cite', urls, own, old, trimmed, sites]
              for urls in ([base+'a',base+'b',base+'c',base+'d',alias+'b','bad url'], ['https://other.net/'])
              for trimmed in (False,True) for sites in ([],['example.com'])]
    cases += [['cite', [base+'a',base+'z'], [], [[[1,base+'a','unknown']]], False, []],
              ['cite', [base+'a'], [], [], False, []],
              ['cite', [base+'a'], [], [[]], False, [], True]]
    fit = [[None, False, 10], [None, False, 2048], ['failed', False, 2049],
           ['ok',False,10], ['unknown',False,10], [None,True,10]]
    cases += [['pick', rows, rank] for rows in ([], fit, fit[2:], fit[4:], fit[5:]) for rank in range(4)]
    cases += [['counts', rows, searches, cited] for rows in ([],fit,fit[:1]*65)
              for searches,cited in ((0,0),(20,30),(21,31))]
    next_rows = [[None,False,10,True],['ok',False,10,True],['failed',False,10,False]]
    cases += [['next', rows, citations, searches, size, snippets]
              for rows,citations,searches in ((next_rows,0,1),([],1,1),([],0,1),([],0,0),
                ([[None,True,10,True]],1,1),(next_rows[:1]*61,0,1))
              for size in (32768,32769) for snippets in (False,True)]
    for _ in range(count):
        kind = rng.randrange(8)
        if kind == 0:
            cases.append(['site', ''.join(rng.choices('aZ19.-/ *', k=rng.randrange(0, 80)))])
        elif kind == 1:
            choices = domains + [f's{i}' for i in range(20)]
            cases.append(['sites', rng.choices(choices, k=rng.randrange(20))])
        elif kind == 2:
            a = rng.choice([10,127,172,169,192,rng.randrange(1000)])
            b = rng.choice([16,31,168,254,rng.randrange(1000)])
            cases.append(['local', f'{a}.{b}.{rng.randrange(1000)}.{rng.randrange(1000)}'])
        elif kind == 3:
            query = '&'.join(rng.choices(['UTM_a=1','x=2','GCLID','a=%23','fbclid=j','','é=é'],k=rng.randrange(20)))
            cases.append(['tail','?'+query,rng.choice(['','#/x','#!z','#ignore'])])
        elif kind == 4:
            urls = [base+str(i) for i in range(8)] + [alias+str(i) for i in range(3)]
            def sources():
                return [[i+1,rng.choice(urls),rng.choice(statuses),rng.sample(urls,rng.randrange(3))]
                        for i in range(rng.randrange(6))]
            cases.append(['cite',rng.sample(urls,rng.randrange(8)),sources(),[sources(),sources()],
                          rng.choice([True,False]),rng.choice([[],['example.com'],['alias.test']])])
        else:
            rows = [[rng.choice(statuses), rng.choice([True,False]), rng.choice([10,20,2048,2049])]
                    for _ in range(rng.randrange(25))]
            if kind == 7:
                rows = [row + [rng.choice([True,False])] for row in rows]
                cited = sum(row[1] for row in rows)
                cases.append(['next',rows,cited,rng.randrange(3),rng.choice([32768,32769]),rng.choice([True,False])])
                continue
            cases.append(['pick',rows,rng.randrange(4)] if kind == 5 else
                         ['counts',rows,rng.randrange(45),rng.randrange(55)])
    return cases


def build(backend, scratch, env, root):
    scratch.mkdir()
    compiler = env.get('PRUVC_RS', REPO / 'pruvc-rs/target/release/pruvc')
    binding = scratch / 'solution.rs'
    llvm = backend == 'llvm'
    ir = scratch / 'solution.ll'
    args = [compiler, root, '--manifest', root.with_name('pruv.json'), '--backend', backend,
            '--proof-cache', scratch.parent / 'proof', '--module-cache', scratch.parent / 'modules',
            '--emit', 'll' if llvm else 'rs', '-o', ir if llvm else binding]
    if llvm:
        args += ['--rust-bindings', binding]
    result = run(args, env, check=False)
    if result.returncode:
        return None, (result.stdout + result.stderr).strip()
    rustc = env.get('RUSTC') or shutil.which('rustc') or str(Path.home() / '.cargo/bin/rustc')
    link = []
    if llvm:
        link = ['--cfg', 'llvm', *bench_link_args(env.get('CLANG', 'clang'), ir, REPO / 'pruvc/runtime.c',
                                                 rustc=rustc)]
    main = scratch / 'main.rs'
    main.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', str(binding))
                    .replace('@HAND@', str(HERE / 'hand/websources.rs')))
    exe = scratch / 'runner'
    linked = run([rustc,'--edition=2021','-O',main,'-o',exe,*link], env, check=False)
    return (exe, '') if linked.returncode == 0 else (None, linked.stderr)


def compare(exe, lane, path, expected, env):
    result = run([exe,'cases',lane,path],env,check=False)
    if result.returncode:
        raise RuntimeError(f'{lane} harness failed ({result.returncode}): {result.stderr}')
    actual = result.stdout.splitlines()
    assert len(actual) == len(expected), (lane,len(actual),len(expected))
    return [(i,a,b) for i,(a,b) in enumerate(zip(expected,actual)) if a != b]


def structure():
    def names(file):
        return re.findall(r'^(?:pub )?fn (\w+)', file.read_text(), flags=re.M)
    pruv, hand = names(HERE/'root.pruv'), names(HERE/'hand/websources.rs')
    print(f'structure: {len(hand)} hand / {len(pruv)} Pruv functions; same order and names: {pruv == hand}')
    return pruv == hand


def smoke_inputs():
    base = 'https://example.com/'
    rows = [[i+1,base+str(i),'ok'] for i in range(500)]
    return [
        ('local-S', [['local',x] for x in ['[febf::1]','localhost','10.1.2.3','example.com','a.local']],50000),
        ('site-S', [['site',x] for x in [' A.example.com ', 'x..test', '10.1.2.3']],30000),
        ('sites-M', [['sites',[f' site{i%9}.test ' for i in range(100)]]],3000),
        ('tail-M', [['tail','?'+'&'.join(['utm_x=1','a=99','GCLID']*70),'#/home']],5000),
        ('cite-M', [['cite',[base+str(i) for i in range(100)], rows[:100],[],False,['example.com']]],300),
        ('cite-L', [['cite',[base+str(i) for i in range(400,500)],rows,[],False,['example.com']]],100),
        ('pick-M', [['pick',[[['ok','failed',None][i%3],i%7==0,30] for i in range(100)],2]],3000),
    ]


def smoke(exe, backend, source, scratch, env, rounds):
    for cell, cases, calls in smoke_inputs():
        rows = judge(cases,source,scratch,env)
        path = scratch / 'smoke.txt'
        path.write_text(''.join(row[2]+'\n' for row in rows))
        observations = {'hand': [], 'port': []}
        for lane in observations:
            assert not compare(exe,lane,path,[row[0] for row in rows],env), (backend,cell,lane)
        for index in range(rounds):
            for lane in (('hand','port') if index % 2 == 0 else ('port','hand')):
                linux = sys.platform.startswith('linux')
                command = [exe,"perf",lane,path,calls]
                result = run(["/usr/bin/time","-v",*command] if linux else command,env,check=False)
                if result.returncode:
                    raise RuntimeError(result.stderr)
                if linux:
                    rss = re.search(r"Maximum resident set size \(kbytes\):\s*(\d+)",result.stderr)
                    if not rss:
                        raise RuntimeError("peak RSS unavailable: "+result.stderr)
                    observations[lane].append((int(result.stdout),int(rss[1])*1024))
                else:
                    elapsed, rss = map(int,result.stdout.splitlines())
                    observations[lane].append((elapsed,rss))
        hand, port = ([statistics.median(x) for x in zip(*observations[lane])] for lane in ('hand','port'))
        print(f'rs/{backend} {cell} smoke: time {port[0]/hand[0]:.3f}x; RSS {port[1]/hand[1]:.3f}x '
              f'({int(port[0])}/{int(hand[0])} ns, {int(port[1])}/{int(hand[1])} B)', flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--only',choices=('cases','mutants','structure','perf'))
    parser.add_argument('--lair-copy',type=Path)
    parser.add_argument('--seed',type=int,default=1)
    parser.add_argument('--random',type=int,default=1000)
    parser.add_argument('--rounds',type=int,default=3)
    args = parser.parse_args()
    if args.rounds < 1 or args.random < 0:
        parser.error('rounds must be positive and random must be nonnegative')
    if args.only == 'structure':
        return int(not structure())
    failed = args.only is None and not structure()
    work = HERE / 'work'
    work.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(dir=work) as directory:
        scratch = Path(directory)
        env = dict(os.environ,TMPDIR=str(scratch))
        source = source_copy(args.lair_copy,scratch,env)
        root = HERE/'root.pruv'
        if args.only != 'perf':
            cases = gen_cases(args.seed,args.random)
            rows = judge(cases,source,scratch,env)
            expected = [row[0] for row in rows]
            packets = scratch/'packets.txt'
            packets.write_text(''.join(row[2]+'\n' for row in rows))
            print(f'{len(cases)} cases {dict(Counter(c[0] for c in cases))}; '
                  f'{sum(a != b for a,b,_ in rows)} known differences',flush=True)
        if args.only in (None,'cases','perf'):
            for backend in BACKENDS:
                try:
                    exe, error = build(backend,scratch/backend,env,root)
                    if error:
                        raise RuntimeError(error)
                    if args.only in (None,'cases'):
                        diffs = [(lane,*diff) for lane in ('hand','port') for diff in compare(exe,lane,packets,expected,env)]
                        print(f'rs/{backend} {len(cases)} cases, {len(diffs)} unexplained differences',flush=True)
                        for lane,i,expect,actual in diffs[:8]:
                            print(lane,i,cases[i],repr(expect),repr(actual))
                        failed |= bool(diffs)
                    if args.only in (None,'perf'):
                        smoke(exe,backend,source,scratch,env,args.rounds)
                except (OSError,RuntimeError,subprocess.SubprocessError,AssertionError) as error:
                    print(f'rs/{backend} failed: {error}',flush=True)
                    failed = True
        if args.only in (None,'mutants'):
            baseline, error = build('rust',scratch/'baseline',env,root)
            if error or compare(baseline,'port',packets,expected,env):
                raise RuntimeError(f'mutant baseline failed: {error}')
            original = root.read_text()
            folder = scratch/'mutant'
            folder.mkdir()
            shutil.copyfile(root.with_name('pruv.json'),folder/'pruv.json')
            killed = 0
            for name, old, new in MUTANTS:
                assert original.count(old) == 1, name
                mutant = folder/'root.pruv'
                body = original.replace(old,new)
                if name == "site_limit_11":
                    body = body.replace("len(result.sites) <= 10", "len(result.sites) <= 11")
                if name == "fit_drop_boundary":
                    body = body.replace("sources[q].url_len <= 2048", "sources[q].url_len < 2048")
                if name == "drop_hashbang":
                    body = body.replace("(hash[1] == 47 || hash[1] == 33) ==> string_eq", "hash[1] == 47 ==> string_eq")
                if name == "ignore_cited_rank":
                    body = body.replace("(result == 3) == source.cited", "source.cited ==> result == 0")
                mutant.write_text(body)
                exe,error = build('rust',scratch/name,env,mutant)
                if error:
                    diagnostic = error.splitlines()[0]
                    if not diagnostic.startswith("{") or json.loads(diagnostic).get("stage") != "verify":
                        raise RuntimeError(f"{name} could not run: {error}")
                    status = "proof rejected: " + diagnostic
                    killed += 1
                else:
                    diffs = compare(exe,'port',packets,expected,env)
                    status = f'killed by {len(diffs)} cases' if diffs else 'SURVIVED'
                    killed += bool(diffs)
                print(f'{name}: {status}',flush=True)
            print(f'mutants: {killed}/{len(MUTANTS)} killed')
            failed |= killed != len(MUTANTS)
    return int(failed)


if __name__ == '__main__':
    raise SystemExit(main())
