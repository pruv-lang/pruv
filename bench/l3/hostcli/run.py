#!/usr/bin/env python3
"""LMAP-UF runner: generated cases (boundaries + random) judged by Node on the exact Lair 18e452470 lines of src/server/cli.ts
(parseArgs .. judgeBackupAfterLoss pieces) plus channelOrigin / tunnelOfAddress (src/remote/shared.ts) and ENGINE_LABELS
(src/shared/contracts.ts), behind a stub preamble; hand Rust and Pruv compared on rs/rust and rs/llvm; mutants of root.pruv;
structure check; smoke perf cells with allocs and peak heap.
usage: run.py [--only cases|mutants|structure|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import argparse, hashlib, json, os, random, re, shutil, statistics, subprocess, sys
from collections import Counter
from pathlib import Path

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
WORK = HERE / 'work'
sys.path.insert(0, str(ROOT / 'tests'))
from llvm_lto import bench_link_args

LAIR = os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair'))
COMMIT = '18e452470'
CLI, SHARED, CONTRACTS = 'src/server/cli.ts', 'src/remote/shared.ts', 'src/shared/contracts.ts'

# (file, first line, last line, the first line's start): the exact pieces judged, asserted on every run.
PIECES = [
    (SHARED, 1149, 1163, 'export function channelOrigin(text: string): string | null {'),
    (SHARED, 877, 881, 'export function tunnelOfAddress(address: string): Tunnel | null {'),
    (CONTRACTS, 472, 472, 'export const RETIRED_ENGINE_LABELS'),
    (CONTRACTS, 474, 474, 'export const ENGINE_LABELS: Record<EngineId, string> = {'),
    (CLI, 68, 81, 'function parseArgs(argv: string[]): ParsedArgs {'),
    (CLI, 83, 89, 'function requireFlag(flags: Map<string, string | true>, name: string): string {'),
    (CLI, 145, 159, 'function parseAddressFlag(flags: Map<string, string | true>): string[] {'),
    (CLI, 161, 161, "const VIA_HELP = '--via=cloudflare"),
    (CLI, 171, 180, 'function checkVia(raw: string | true | undefined, addresses: string[]): CloudflareVia | undefined {'),
    (CLI, 182, 279, "type AddressOp = 'add' | 'remove' | 'via';"),
    (CLI, 281, 303, 'interface ConfiguredAddresses {'),
    (CLI, 305, 331, 'interface CleanupPending {'),
    (CLI, 861, 864, 'function isHostNotRunning(response: { ok: false; error: string }): boolean {'),
    (CLI, 977, 994, 'function describeEngineSteps(engines: Record<string, EngineReadiness> | null | undefined)'),
    (CLI, 1240, 1273, "type BackupVerdict = { kind: 'done'; path: string }"),
]

PREAMBLE = r'''import { posix } from 'node:path';
const W = () => (globalThis as any).__w;
const { join } = posix;
const existsSync = (_p: string) => true;
const readFileSync = (_p: string, _e?: string) => W().file;
const DEFAULT_TAILSCALE_PORT = 443, DEFAULT_CLOUDFLARE_PORT = 443;
const resolveWebBindings = (raw: any, _a: string[], ..._r: any[]) => {
  const w = W(); w.kept = raw;
  return w.ok === false ? { ok: false, problem: 'p' } : { ok: true, bindings: w.resolved ?? [] };
};
const effectiveWebOrigins = (_s: any, _p?: boolean) => W().before ?? [];
const webOpenUrl = (o: string) => o;
const readServerConfig = (_d: string) => ({ hostId: 'h', hostName: 'n' });
const peekRemoteSettings = (..._a: any[]) => ({});
const webOriginIdOf = (_s: any, origin: string, _p?: boolean) => (Object.hasOwn(W().ids ?? {}, origin) ? W().ids[origin] : null);
const failOf = (w: any) => (w.coded ? Object.assign(new Error('m'), { code: w.why }) : new Error(w.why));
const stat = async (p: string) => {
  const w = W();
  const fact = p === w.folder ? w.st : w.mf;
  if (fact === 'd' || fact === 'p') return { isDirectory: () => true };
  if (fact === 'n') return { isDirectory: () => false };
  if (fact === 'a') throw Object.assign(new Error('gone'), { code: 'ENOENT' });
  throw failOf(w);
};
const inspectRecordsBackup = async (_f: string) => {
  const w = W();
  if (w.ct === 'g') return;
  if (w.ct === 'b') throw Object.assign(new Error(w.why), { code: 'LAIR_BACKUP_CONTENT' });
  if (w.coded === 'cause') throw new Error('outer', { cause: { code: w.why } });
  throw failOf(w);
};
'''
EXPORTS = '\nexport { parseArgs, requireFlag, parseAddressFlag, checkVia, planAddresses, newlyOpenedStop, dropBindingsTransform, readConfiguredAddresses, offlineCleanupView, isHostNotRunning, describeEngineSteps };\n'

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'structure', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=1500)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--lair-copy', help=f'a folder holding {CLI}, {SHARED} and {CONTRACTS} at the pinned commit (lanes without the Lair repo)')
args = ap.parse_args()


def lair_text(path):
    if args.lair_copy:
        return (Path(args.lair_copy) / path).read_text()
    return subprocess.run(['git', '-C', LAIR, 'show', f'{COMMIT}:{path}'], capture_output=True, text=True, check=True).stdout


def lair_copy():
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir(parents=True)
    texts = {p: lair_text(p).split('\n') for p in (CLI, SHARED, CONTRACTS)}
    parts = []
    for path, a, z, head in PIECES:
        lines = texts[path][a - 1:z]
        assert lines[0].startswith(head), (path, a, lines[0][:80])
        parts.append('\n'.join(lines))
    body = '\n\n'.join(parts)
    (dst / 'blocks_ts.ts').write_text(PREAMBLE + body + EXPORTS)
    (dst / 'body.sha').write_text(hashlib.sha256(body.encode()).hexdigest())
    return dst


# ---------------------------------------------------------------- cases
def hx(s):
    return 'x' + s.encode('utf-8').hex()


def ox(s):
    return '-' if s is None else hx(s)


def b(x):
    return '1' if x else '0'


def hl(v):
    return ' '.join([str(len(v)), *map(hx, v)])


ORIGINS = ['https://a.example.com', 'https://b.ts.net', 'https://c.ts.net:8443', 'https://d.example.com:8443', 'https://e.example.org',
           'https://f.tail1.ts.net', 'https://g.example.com', 'https://h.example.com', 'https://i.example.com', 'https://j.ts.net',
           'https://k.example.com', 'https://l.example.com']
ADDRS = ORIGINS + ['https://A.Example.COM/', 'https://a.example.com:443', 'https://b.TS.net:443/', 'https://x.example.com:0', 'https://x.example.com:65536',
                   'http://a.example.com', 'https://1.2.3.4', 'https://host', 'https://a.example.com/path', 'https://ts.net.example.com', 'https://-bad.com',
                   'https://user@a.com', 'https://a.example.com?q', 'https://a..b.com', 'https://a.example.com:080', 'https://é.com', 'https://a_b.com', 'x', '']
SEPS = [',', ' ', ', ', ',,', '\t', ' ', '　', ' ', '﻿', '\n', ' , ', '​', '\u0085']
SPACES = ['', ' ', '\t', ' ', '　', '﻿', ' ', ' ', '​', '᠎', '\u0085', '\n']
WORDS = ['host', 'init', '', '-', '-x', 'a=b', '—', '한', '--', '---', '--=', '--=x', '--a', '--a=', '--a=1', '--a=1=2', '--a==', '--A=2', '--é=한',
         '--via', '--via=cloudflare', '--via=proxy', '--via=Proxy', '--via=', '--via=cloudflare ', '--address', '--address=', '--address= ',
         '--data-dir=/d', '--data-dir= /d ', '--data-dir= 　', '--name=  ', '--name=﻿x ', '--name', '--name=a b', '--yes']
NAMES = ['data-dir', 'name', 'a', 'address', 'via', '', 'missing', 'é', 'yes']


def addr_flag(r):
    k = r.choice([0, 1, 1, 2, 3, 5, 9, 10])
    items = [r.choice(ORIGINS) if r.random() < 0.85 else r.choice(ADDRS) for _ in range(k)]
    text = ''
    for i, it in enumerate(items):
        text += (r.choice(SEPS) if i else r.choice(['', '', ' ', ','])) + it
    return '--address=' + text + r.choice(['', '', ' ', ',', '　'])


def gen_cases():
    r = random.Random(args.seed)
    cs = []
    # A: parseArgs -> requireFlag, parseAddressFlag, checkVia
    for w in WORDS:
        for name in NAMES:
            cs.append({'k': 'A', 'argv': [w], 'name': name})
    for a in ADDRS:
        for via in [None, '--via=cloudflare', '--via=proxy', '--via', '--via=x']:
            cs.append({'k': 'A', 'argv': ['--address=' + a] + ([via] if via else []), 'name': 'address'})
    for sp in SPACES:
        cs.append({'k': 'A', 'argv': ['--address=' + sp, '--name=' + sp + 'n' + sp], 'name': 'name'})
        cs.append({'k': 'A', 'argv': ['--address=' + sp + 'https://a.example.com' + sp + 'https://b.ts.net' + sp], 'name': 'x'})
    cs.append({'k': 'A', 'argv': ['--address=' + ','.join(ORIGINS[:8])], 'name': 'address'})
    cs.append({'k': 'A', 'argv': ['--address=' + ','.join(ORIGINS[:9])], 'name': 'address'})
    cs.append({'k': 'A', 'argv': ['--address=' + ','.join(ORIGINS[:8] + ORIGINS[:8])], 'name': 'address'})
    cs.append({'k': 'A', 'argv': ['--address=' + ','.join(ORIGINS[:9]) + ',bad'], 'name': 'address'})
    for _ in range(60):
        items = r.sample(ORIGINS, r.choice([8, 9, 10, 12])) + r.sample(ORIGINS, r.choice([0, 2]))
        cs.append({'k': 'A', 'argv': ['--address=' + ''.join(r.choice(SEPS) + it for it in items), r.choice(['--via=proxy', 'x'])], 'name': 'via'})
    for _ in range(args.random):
        argv = []
        for _ in range(r.choice([0, 1, 2, 3, 5, 8])):
            x = r.random()
            argv.append(addr_flag(r) if x < 0.3 else r.choice(['--via=cloudflare', '--via=proxy', '--via']) if x < 0.45 else r.choice(WORDS))
        cs.append({'k': 'A', 'argv': argv, 'name': r.choice(NAMES)})
    # P: planAddresses (+ newlyOpened, newlyOpenedStop, dropBindingsTransform)
    for _ in range(args.random * 2):
        has_web = r.random() < 0.7
        bindings = [(r.choice(ORIGINS), r.choice('tccn')) for _ in range(r.choice([0, 1, 2, 3, 5]))] if has_web else []
        current = r.sample(ORIGINS, r.choice([0, 1, 2, 3, 6, 8]))
        if current and r.random() < 0.1:
            current.append(current[0])
        op = r.choice(['add', 'add', 'remove', 'remove', 'via'])
        pool = current + [o for o, _ in bindings] + ORIGINS
        given = [r.choice(pool) for _ in range(r.choice([0, 1, 1, 2, 3, 5, 7]))]
        before = r.sample(ORIGINS, r.choice([0, 1, 3, 6]))
        resolved = [r.choice(ORIGINS) for _ in range(r.choice([0, 1, 2, 4, 7]))]
        cs.append({'k': 'P', 'addresses': current, 'cvia': r.choice([None, None, 'cloudflare', 'proxy']), 'enabled': r.random() < 0.5, 'has_web': has_web,
                   'bindings': bindings, 'op': op, 'given': given, 'via': r.choice([None, None, 'cloudflare', 'proxy']), 'init': r.random() < 0.2,
                   'before': before, 'resolved': resolved})
    # C: readConfiguredAddresses tail
    for _ in range(args.random // 2):
        addrs = [r.choice(ADDRS) for _ in range(r.choice([0, 1, 2, 4]))]
        cs.append({'k': 'C', 'stored': r.choice(['proxy', 'cloudflare', 'Proxy', '', None, 5, 'missing', 'nocf']), 'addresses': addrs,
                   'junk': r.random() < 0.2, 'ok': r.random() < 0.8,
                   'resolved': [(r.choice(ORIGINS), r.choice(['tailscale', 'cloudflare'])) for _ in range(r.choice([0, 1, 2, 4, 6]))]})
    # R: offlineCleanupView
    for _ in range(args.random // 2):
        devs = []
        for _ in range(r.choice([0, 1, 2, 4])):
            devs.append({'revokedAt': r.choice(['U', 'U', 'U', None, '', '2026', 0, 1]), 'webCredential': r.choice(['U', '', 'cred', 'cred', 'cred', True, 0]),
                         'id': r.choice(['d1', 'd2', '', 5, 'U', '한']), 'name': r.choice(['', 'phone', 7, 'U', '한 기기']),
                         'webOrigin': r.choice(['U', '', 'https://a.example.com', 'https://a.example.com', 'https://b.ts.net', 'https://b.ts.net', 3]),
                         'webOriginId': r.choice(['U', 1, 1, 2, 2, 0, -1, '1', None])})
        ids = {o: r.choice([0, 1, 2]) for o in ('https://a.example.com', 'https://b.ts.net') if r.random() < 0.7}
        cs.append({'k': 'R', 'devices': devs, 'ids': ids})
    # H: isHostNotRunning
    for t in ['', '이 서버가 실행 중이 아니야', 'x이 서버 잠금 메타데이터가 없어y', '이 서버가 실행 중이 아니', '이 서버 잠금 메타데이터가', '이 서버가 실행 중이 아니야.',
              '앞 이 서버가 실행 중이 아니야 뒤', '이 서버', '이  서버가 실행 중이 아니야', 'abc']:
        cs.append({'k': 'H', 'error': t})
    for _ in range(200):
        n = r.choice([1, 3, 8])
        t = r.choice(['이 서버가 실행 중이 아니야', '이 서버 잠금 메타데이터가 없어'])
        cut = r.randint(0, len(t))
        cs.append({'k': 'H', 'error': ''.join(r.choice('이 서버가아니야x') for _ in range(n)) + t[:cut] + (t[cut:] if r.random() < 0.5 else '')})
    # S: describeEngineSteps
    engines = ['codex', 'claude', 'grok', 'agy', 'opencode', 'kiro', 'qwen', 'gemini', 'copilot', 'cursor', 'none', 'mystery', 'é엔진', '']
    states = ['ready', 'missing', 'login-required', 'unsupported-version', 'checking', 'weird', '', 'Ready']
    for e in engines:
        for st in states:
            cs.append({'k': 'S', 'user': 'lair', 'engines': {e: {'state': st, 'available': True, 'version': '1.0', 'detail': 'd'}}})
    for have in (False,):
        cs.append({'k': 'S', 'user': 'lair', 'engines': None})
    for _ in range(args.random // 2):
        rows = {}
        for e in r.sample(engines, r.choice([0, 1, 2, 4, 6])):
            info = {'state': r.choice(states), 'available': r.random() < 0.7, 'detail': r.choice(['', 'd', '한 줄 설명', 'x (y)'])}
            v = r.choice(['U', '', '1.0', 'v 2'])
            if v != 'U':
                info['version'] = v
            rows[e] = info
        cs.append({'k': 'S', 'user': r.choice(['lair', 'u s', 'é', '']), 'engines': rows if r.random() < 0.95 else None})
    # B: judgeBackupAfterLoss
    whys = ['EIO', 'EACCES', '', 'boom msg', '디스크']
    for folder in ['', '/data/b', '/d d/é', 'rel']:
        for st in 'dnaf':
            for mf in 'paf':
                for ct in 'gbf':
                    for why in whys:
                        coded = r.choice([True, False, 'cause'] if why else [True, False])
                        cs.append({'k': 'B', 'folder': folder, 'st': st, 'mf': mf, 'ct': ct, 'why': why, 'coded': coded})
    # D: dropBindingsTransform on the settings read again at save time (may differ from the plan's current)
    for _ in range(400):
        shape = r.choice('nwb')
        binds = [r.choice(ORIGINS) for _ in range(r.choice([0, 1, 2, 3, 5]))] if shape == 'b' else []
        cs.append({'k': 'D', 'origins': [r.choice(ORIGINS) for _ in range(r.choice([0, 1, 1, 2, 3]))], 'shape': shape, 'binds': binds})
    return cs


def is_text(x):
    return isinstance(x, str)


def judge_case(c):
    k = c['k']
    if k == 'A':
        return {'k': k, 'argv': c['argv'], 'name': c['name']}
    if k == 'P':
        cf = {'enabled': c['enabled'], 'port': 443}
        if c['cvia']:
            cf['via'] = c['cvia']
        tun = {'t': 'tailscale', 'c': 'cloudflare', 'n': 'ssh'}
        cur = {'addresses': c['addresses'], 'cloudflare': cf, 'tailscale': {'port': 443}}
        if c['has_web']:
            cur['web'] = {'bindings': [{'channelOrigin': o, 'tunnel': tun[t]} for o, t in c['bindings']]}
        return {'k': k, 'current': cur, 'op': c['op'], 'given': c['given'], 'via': c['via'], 'init': c['init'],
                'world': {'before': c['before'], 'resolved': [{'channelOrigin': o, 'tunnel': 'cloudflare'} for o in c['resolved']]}}
    if k == 'C':
        raw = {'addresses': c['addresses'] + ([5, None] if c['junk'] else [])}
        if c['stored'] != 'nocf':
            raw['cloudflare'] = {} if c['stored'] == 'missing' else {'via': c['stored']}
        return {'k': k, 'world': {'file': json.dumps(raw), 'ok': c['ok'], 'resolved': [{'channelOrigin': o, 'tunnel': t} for o, t in c['resolved']]}}
    if k == 'R':
        devs = [{key: v for key, v in d.items() if v != 'U'} for d in c['devices']]
        return {'k': k, 'world': {'file': json.dumps({'devices': devs}), 'ids': c['ids']}}
    if k == 'H':
        return {'k': k, 'error': c['error']}
    if k == 'S':
        return {'k': k, 'user': c['user'], 'engines': c['engines']}
    if k == 'B':
        return {'k': k, 'folder': c['folder'], 'world': {'folder': c['folder'], 'st': c['st'], 'mf': c['mf'], 'ct': c['ct'], 'why': c['why'], 'coded': c['coded']}}
    if k == 'D':
        return {'k': k, 'origins': c['origins'], 'shape': c['shape'], 'binds': c['binds']}
    raise ValueError(k)


def host_tunnel(a):
    """The host's tunnelOfAddress answer letter is computed in harness.rs (host_tunnel); this side only lists addresses."""
    return a


def harness_line(c):
    k = c['k']
    if k == 'A':
        return ' '.join(['A', hl(c['argv']), hx(c['name'])])
    if k == 'P':
        bind = [t for o, tn in c['bindings'] for t in (hx(o), tn)]
        return ' '.join(['P', hl(c['addresses']), {None: 'n', 'cloudflare': 'c', 'proxy': 'p'}[c['cvia']], b(c['enabled']), b(c['has_web']),
                         str(len(c['bindings'])), *bind, {'add': 'a', 'remove': 'r', 'via': 'v'}[c['op']], hl(c['given']),
                         {None: 'n', 'cloudflare': 'c', 'proxy': 'p'}[c['via']], b(c['init']), hl(c['before']), hl(c['resolved'])])
    if k == 'C':
        stored = c['stored'] if is_text(c['stored']) and c['stored'] not in ('missing', 'nocf') else ''
        bind = [t for o, tn in c['resolved'] for t in (hx(o), 't' if tn == 'tailscale' else 'c')]
        return ' '.join(['C', hx(stored), hl(c['addresses']), b(c['ok']), str(len(c['resolved'])), *bind])
    if k == 'R':
        parts = ['R', str(len(c['devices']))]
        for d in c['devices']:
            truthy = lambda v: v not in ('U', None, '', 0, False)
            origin = d['webOrigin'] if is_text(d['webOrigin']) and d['webOrigin'] != 'U' else ''
            saved = d['webOriginId'] if isinstance(d['webOriginId'], int) and not isinstance(d['webOriginId'], bool) else None
            now = c['ids'].get(origin) if origin else None
            parts += [b(truthy(d['revokedAt'])), b(truthy(d['webCredential'])), b(is_text(d['id']) and d['id'] != 'U'),
                      hx(d['id'] if is_text(d['id']) and d['id'] != 'U' else ''), hx(d['name'] if is_text(d['name']) and d['name'] != 'U' else ''),
                      hx(origin), '-' if saved is None else str(saved), '-' if now is None else str(now)]
        return ' '.join(parts)
    if k == 'H':
        return f"H {hx(c['error'])}"
    if k == 'S':
        e = c['engines']
        rows = [] if e is None else [t for name, info in e.items() for t in (hx(name), hx(info['state']), b(info['available']), ox(info.get('version')), hx(info['detail']))]
        return ' '.join(['S', b(e is not None), hx(c['user']), str(0 if e is None else len(e)), *rows])
    if k == 'B':
        return ' '.join(['B', hx(c['folder']), c['st'], c['mf'], c['ct'], hx(c['why'])])
    if k == 'D':
        return ' '.join(['D', hl(c['origins']), c['shape'], hl(c['binds'])])
    raise ValueError(k)


# ---------------------------------------------------------------- build / run
def command(a, **kw):
    return subprocess.run(a, text=True, capture_output=True, timeout=900, **kw)


def checked(a, **kw):
    p = command(a, **kw)
    if p.returncode:
        raise RuntimeError(f'{a[0]} failed ({p.returncode})\n{p.stdout[-3000:]}\n{p.stderr[-3000:]}')
    return p.stdout


def build(backend, tag, source=None):
    out = WORK / tag
    out.mkdir(exist_ok=True)
    root, manifest = HERE / 'root.pruv', HERE / 'pruv.json'
    if source is not None:
        root = out / 'root.pruv'
        root.write_text(source)
        manifest = out / 'pruv.json'
        manifest.write_text((HERE / 'pruv.json').read_text())
    generated = out / 'sol.rs'
    pruvc = os.environ.get('PRUVC_RS', str(ROOT / 'pruvc-rs/target/release/pruvc'))
    a = [pruvc, str(root), '--manifest', str(manifest), '--backend', backend]
    extra = []
    rustc = os.environ.get('RUSTC', shutil.which('rustc') or str(Path.home() / '.cargo/bin/rustc'))
    if backend == 'llvm':
        ll = out / 'sol.ll'
        checked(a + ['--emit', 'll', '-o', str(ll), '--rust-bindings', str(generated)])
        clang = os.environ.get('CLANG', shutil.which('clang') or 'clang')
        extra = ['--cfg', 'llvm', *bench_link_args(clang, ll, ROOT / 'pruvc/runtime.c', rustc=rustc)]
    else:
        checked(a + ['--emit', 'rs', '-o', str(generated)])
    main = out / 'main.rs'
    main.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', str(generated)).replace('@HAND@', str(HERE / 'hand/hostcli.rs')))
    exe = out / 'runner'
    checked([rustc, '-O', '--edition', '2021', str(main), '-o', str(exe), *extra])
    return exe


def judged_cases():
    cases = gen_cases()
    lair = lair_copy()
    (WORK / 'cases.json').write_text(json.dumps([judge_case(c) for c in cases]))
    p = command(['node', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.json')])
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    expect = p.stdout.split('\n')[:-1]
    assert len(expect) == len(cases), (len(expect), len(cases))
    for cs, e in zip(cases, expect):
        assert not e.startswith('ERR'), (cs, e)
        cs['line'] = harness_line(cs)
        cs['want'] = e
    return cases


def output(exe, lane, lines, n=1):
    text = checked([str(exe), lane, str(n)], input=''.join(l + '\n' for l in lines))
    rows = [l.split('\t') for l in text.splitlines()]
    if len(rows) != len(lines):
        raise RuntimeError(f'{lane}: {len(rows)} answers for {len(lines)} cases')
    return rows


def diffs(exe, lane, cases):
    rows = output(exe, lane, [c['line'] for c in cases])
    return [(i, c['k'], c['want'][:90], r[0][:90]) for i, (c, r) in enumerate(zip(cases, rows)) if c['want'] != r[0]]


MUTANTS = {
    'origin_port_cap': ('(port < 1 || port > 65535)', '(port < 1 || port > 65536)'),
    'origin_default_port': ('origin_text("https://", text, p, h, port, 443)', 'origin_text("https://", text, p, h, port, 444)'),
    'space_nbsp': ('if c == 194 && k + 1 < n && t[k + 1] == 160 { return 2; }', 'if false { return 2; }'),
    'space_bom': ('(c == 239 && d == 187 && e == 191)', '(c == 239 && d == 187 && e == 190)'),
    'space_before_2028': ('(c >= 128 && c <= 138) || c == 168', '(c >= 128 && c <= 138) || c == 167'),
    'parse_first_value': ('flag_value(vec_get::<String>(argv, at))', 'flag_value(a)'),
    'parse_empty_value_on': ('if e < len(a) && is_char_boundary(a, i64(e + 1)) {', 'if e + 1 < len(a) && is_char_boundary(a, i64(e + 1)) {'),
    'require_untrimmed': ('return Some(string_from(t));', 'return Some(string_from(view(v)));'),
    'addr_blank_ok': ('if len(js_trimmed(raw)) == 0 {', 'if len(raw) == 0 {'),
    'addr_comma_in_item': ('&& raw[k] != 44 && space_at(raw, k) == 0', '&& space_at(raw, k) == 0'),
    'addr_dup_kept': ('if !list_has(out, origin) {', 'if true {'),
    'addr_cap_9': ('if len(out) > 8 {', 'if len(out) > 9 {'),
    'addr_bare_fine': ('FlagVal::On => { return addr_fail(AddrErr::Usage); },', 'FlagVal::On => { return addr_fail(AddrErr::Fine); },'),
    'via_missing_ok': ('if external { return ViaOut { err: ViaErr::Missing', 'if false { return ViaOut { err: ViaErr::Missing'),
    'via_external_first': ('None => { return ViaOut { err: ViaErr::Bad, via: None }; },', 'None => { if !external { return ViaOut { err: ViaErr::NotExternal, via: None }; } return ViaOut { err: ViaErr::Bad, via: None }; },'),
    'via_proxy_name': ('string_eq(v, "proxy")', 'string_eq(v, "proxy ")'),
    'cf_bindings_ignored': ('if vec_get::<BindingRow>(bindings, i).tunnel == Tunnel::Cloudflare {', 'if false {'),
    'plan_via_blocked_off': ('if current.cf_origin {', 'if false {'),
    'plan_via_same_stored': ('if effective_via(current.via) == v {', 'if current.via == Some(v) {'),
    'plan_notice_text': ('"이미 "', '"이미"'),
    'plan_add_cap_9': ('if len(addresses) > 8 {', 'if len(addresses) > 9 {'),
    'plan_add_init_ignored': ('if !init && effective_via(current.via) != v {', 'if effective_via(current.via) != v {'),
    'plan_add_no_enable': ('new_via = Some(v);\n        enabled = true;', 'new_via = Some(v);'),
    'plan_add_enabled_unseen': ('|| enabled != current.enabled;', ';'),
    'plan_add_dup': ('if !list_has(addresses, vec_get::<String>(given, i)) {', 'if true {'),
    'plan_remove_bindings_kept': ('if set_contains::<ref str>(drop, vec_get::<String>(current.binding_origins, b)) {', 'if false {'),
    'plan_remove_changed_bindings': ('let changed: bool = len(removed_addresses) > 0 || len(removed_bindings) > 0;', 'let changed: bool = len(removed_addresses) > 0;'),
    'opened_reason': ('if removed_bindings > 0 && bindings_left == 0 {', 'if bindings_left == 0 {'),
    'opened_no_dedupe': ('if fresh && !set_contains::<ref str>(old,', 'if !set_contains::<ref str>(old,'),
    'stop_sep': ('", "', '","'),
    'drop_empty_kept': ('if len(kept) == 0 {\n    return Dropped { action: DropAction::Removed', 'if false {\n    return Dropped { action: DropAction::Removed'),
    'drop_no_bindings': ('if len(origins) == 0 || !has_bindings {', 'if len(origins) == 0 {'),
    'conf_proxy_cloudflare': ('if string_eq(stored, "proxy") {', 'if string_eq(stored, "Proxy") {'),
    'conf_binding_external': ('if row.tunnel == Tunnel::Cloudflare {\n        external = true;', 'if false {\n        external = true;'),
    'conf_not_ok_read': ('if resolved_ok {', 'if true {'),
    'conf_no_dedupe': ('if fresh {\n        origins = push_text', 'if true {\n        origins = push_text'),
    'cleanup_revoked_ignored': ('if revoked || !credential || !id_text {', 'if !credential || !id_text {'),
    'cleanup_same_id': ('if now != saved {', 'if now == saved {'),
    'cleanup_origin_ignored': ('if len(origin) == 0 {\n        return Some(Reason::NoRecord);', 'if false {\n        return Some(Reason::NoRecord);'),
    'notrun_second_text': (' || has_text(error, "이 서버 잠금 메타데이터가 없어")', ''),
    'steps_empty_version': ('if len(v) > 0 {', 'if true {'),
    'steps_none_label': ('  if string_eq(engine, "none") { return move s; }\n', ''),
    'steps_login_label': ('" 의 공식 로그인 명령"', '" 의 공식 로그인명령"'),
    'steps_available_ignored': ('if string_eq(state, "ready") && row.available {', 'if string_eq(state, "ready") {'),
    'steps_have_ignored': ('if !have {', 'if false {'),
    'backup_empty_folder': ('if len(folder) == 0 {', 'if false {'),
    'backup_notdir_failed': ('StatFact::NotDir => { return with_folder(BackupKind::Unknown,', 'StatFact::NotDir => { return with_folder(BackupKind::Failed,'),
    'backup_bad_unknown': ('return BackupOut { kind: BackupKind::Failed, error: Some(move e), detail: Some(string_from(folder)) };', 'return BackupOut { kind: BackupKind::Unknown, error: Some(move e), detail: Some(string_from(folder)) };'),
    'backup_content_what': ('"백업 내용"', '"백업내용"'),
}


def run_mutants(cases):
    src = (HERE / 'root.pruv').read_text()
    failed = False
    killed = 0
    for name, (before, after) in MUTANTS.items():
        assert src.count(before) == 1, (name, src.count(before))
        try:
            exe = build('rust', f'mut_{name}', src.replace(before, after))
        except RuntimeError as err:
            print(f'mutant {name}: rejected ({str(err)[-80:]!r})')
            killed += 1
            continue
        try:
            hits = len(diffs(exe, 'pruv', cases))
            how = 'detected (%d cases)' % hits if hits else 'SURVIVED'
        except RuntimeError as err:    # a contract panic in the runner is a kill too
            hits = 1
            how = 'detected (runner panic: %s)' % re.sub(r'\s+', ' ', err.args[0].split('panicked at')[-1])[:110]
        print(f'mutant {name}: {how}', flush=True)
        killed += hits > 0
        failed |= hits == 0
        shutil.rmtree(WORK / f'mut_{name}', ignore_errors=True)
    print(f'mutants: {killed}/{len(MUTANTS)} killed')
    return failed


def structure():
    def shapes(file):
        src = (HERE / file).read_text()
        fns = []
        for vis, name, params in re.findall(r'^(pub )?fn (\w+)\(([^)]*)\)', src, re.M):
            if vis:
                fns.append((name, re.findall(r'(?:^|,)\s*(?:(?:mut|take|inout) )?(\w+)\s*:', params)))
        types = []
        for kind, name, body in re.findall(r'^pub (enum|struct) (\w+)\s*\{([^}]*)}', src, re.M):
            types.append((kind, name, re.findall(r'(\w+)\s*:', body) if kind == 'struct' else re.findall(r'(\w+)\s*(?:\([^)]*\))?\s*(?:,|$)', body.strip())))
        return fns, sorted(types)
    h, p = shapes('hand/hostcli.rs'), shapes('root.pruv')
    print(f'structure: {len(p[0])} entries, {len(p[1])} types; entry shape/order diff = {int(h != p)}')
    if h != p:
        for a, b2 in zip(h[0] + h[1], p[0] + p[1]):
            if a != b2:
                print('  hand', a, '\n  pruv', b2)
                break
        print('  counts', len(h[0]), len(p[0]), len(h[1]), len(p[1]))
    return h != p


# ---------------------------------------------------------------- perf (smoke)
def perf_cells():
    cells = [('parse_M', 'QA 2000', 200), ('parse_L', 'QA 20000', 20), ('plan_remove_M', 'QL', 2000), ('plan_add_via_tiny', 'QT', 200000),
             ('opened_M', 'QO', 300), ('steps_tiny', 'QS', 200000), ('via_tiny', 'QV', 200000), ('cleanup_tiny', 'QC', 200000),
             ('backup_tiny', 'QB', 200000)]
    return [(name, {'line': line}, n) for name, line, n in cells]


def smoke(binaries, rounds):
    rows = []
    for backend, exe in binaries.items():
        for name, cs, n in perf_cells():
            samples = {'hand': [], 'pruv': []}
            for i in range(rounds):
                for lane in (('hand', 'pruv') if i % 2 == 0 else ('pruv', 'hand')):
                    ans, *nums = output(exe, lane, [cs['line']], n)[0]
                    samples[lane].append((ans, list(map(int, nums))))
            if len({a for lane in samples.values() for a, _ in lane}) != 1:
                raise RuntimeError(f'smoke answers differ {backend}/{name}')
            for metric, h, p in zip(('ns', 'allocs', 'peak_bytes'), *[map(statistics.median, zip(*[x for _, x in samples[l]])) for l in ('hand', 'pruv')]):
                ratio = p / h if h else (float('inf') if p else 1)
                rows.append(dict(backend=backend, cell=name, metric=metric, hand=h, pruv=p, ratio=ratio if ratio != float('inf') else 'inf'))
                print(f'smoke {backend}/{name} {metric}: {p}/{h} = {ratio:.4f}x', flush=True)
    (WORK / 'smoke.json').write_text(json.dumps(rows, indent=1) + '\n')


def main():
    WORK.mkdir(exist_ok=True)
    (WORK / 'tmp').mkdir(exist_ok=True)
    os.environ['TMPDIR'] = str(WORK / 'tmp')
    failed = False
    if args.only in (None, 'structure'):
        failed |= structure()
    if args.only == 'structure':
        return failed
    cases = judged_cases() if args.only != 'perf' else []
    if cases:
        print(f'judged: {len(cases)} cases {dict(Counter(c["k"] for c in cases))}', flush=True)
    binaries = {}
    for backend in (('rust',) if args.only == 'mutants' else ('rust', 'llvm')):
        try:
            binaries[backend] = build(backend, backend)
        except RuntimeError as err:
            print(f'rs/{backend}: {err}', flush=True)
            failed = True
            continue
        if args.only in (None, 'cases'):
            for lane in ('hand', 'pruv'):
                d = diffs(binaries[backend], lane, cases)
                print(f'rs/{backend}/{lane}: {len(cases)} cases, {len(d)} unexplained differences', d[:6], flush=True)
                failed |= bool(d)
    if args.only in (None, 'mutants') and 'rust' in binaries:
        failed |= run_mutants(cases)
    if args.only in (None, 'perf') and binaries:
        smoke(binaries, args.rounds)
    return failed


if __name__ == '__main__':
    sys.exit(1 if main() else 0)
