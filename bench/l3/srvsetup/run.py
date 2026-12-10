#!/usr/bin/env python3
"""LMAP-UA runner: generated cases (boundaries + random) judged by Node on the exact Lair 5144fa1c7 source lines of
src/server/install.ts (defaultInstallPrefix, defaultBinDir, absoluteFlag, cmdInstall verdict order, the onPath line) and
src/server/settings.ts (validPort, defaultSettings, normalizeFields, the host id checks, defaultHostName); hand Rust and Pruv
compared on rs/rust and rs/llvm; mutants of root.pruv; structure check; smoke perf cells with allocs and peak heap.
usage: run.py [--only cases|mutants|structure|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import argparse, hashlib, json, os, posixpath, random, re, shutil, statistics, subprocess, sys
from collections import Counter
from pathlib import Path

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
WORK = HERE / 'work'
sys.path.insert(0, str(ROOT / 'tests'))
from llvm_lto import bench_link_args

LAIR = os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair'))
COMMIT = '5144fa1c7'
INSTALL_TS = 'src/server/install.ts'
SETTINGS_TS = 'src/server/settings.ts'
SLICES_SHA = '8c77dd4176b7acb104b477eb1b73b121fc96b82418a6ffe361d4dc769437e633'  # sha256 of the joined install.ts + settings.ts slices at COMMIT (set after the first run)

INSTALL_PREAMBLE = r'''import { delimiter, dirname, isAbsolute, join, resolve } from 'node:path';
const bytes = (s: string) => Buffer.byteLength(s, 'utf8');
let HOME = ''; let UID = 1000; let ENV: any = {}; let OUT = '';
const process: any = { pid: 1, get env() { return ENV; }, getuid: () => UID };
const console: any = { log: (s: string) => { OUT = s; } };
const @HOMEDIR@;
let K: any = null; let STAT = new Map<string, string>(); let calls = { man: 0, lay: 0 }; let did = { copy: false, cur: false, bin: false };
const readBuildInfo = () => K.info;
const describeInstall = (_i: any) => K.installDir === null ? null : { installDir: K.installDir };
const readCurrentTarget = (_p: string) => K.cur.kind === 3 ? K.cur.folder : null;
const verifyPackageManifest = async (p: string) => { const first = calls.man++ === 0; return { ok: first ? K.manifestOk : (p === K.target ? K.existingOk : true), errors: ['e'], entries: [], files: 0 }; };
const verifyRequiredLayout = async (p: string, _pl: string) => { const first = calls.lay++ === 0; return { ok: first ? K.layoutOk : (p === K.target ? K.reusedOk : true), errors: ['e'] }; };
const lstatSync = (p: string): any => { const s = STAT.get(p); if (!s) { const e: any = new Error('ENOENT'); e.code = 'ENOENT'; throw e; } return { isSymbolicLink: () => s === 'link' }; };
const readlinkSync = (_p: string) => K.bin.target;
const existsSync = (p: string) => p === K.target && K.targetOnDisk;
const mkdirSync = (..._a: any[]) => {}; const rmSync = (..._a: any[]) => {}; const copyFileSync = (..._a: any[]) => {}; const chmodSync = (..._a: any[]) => {};
const renameSync = (_a: string, b: string) => { if (b === K.target) did.copy = true; if (b === K.currentLink) did.cur = true; };
const symlinkSync = (a: string, b: string) => { if (b === K.binLink) did.bin = true; };
'''
HOME_TS = "homedir = () => HOME"
HOME_SPEC = "homedir = () => (HOME.startsWith('/') && bytes(HOME) <= 1000000) ? HOME : '/'"

INSTALL_WRAPPERS = r'''
export function absoluteRun(flag: any, fallback: string) {
  const flags = new Map<string, string | true>(); if (flag.kind === 1) flags.set('p', true); if (flag.kind === 2) flags.set('p', flag.text);
  try { return hx(absoluteFlag(flags, 'p', fallback)); } catch { return '-'; }
}
export function prefixRun(xdg: string | null, home: string) {
  HOME = home; ENV = xdg === null ? {} : { XDG_DATA_HOME: xdg };
  return hx(defaultInstallPrefix());
}
export function binDirRun(home: string) { HOME = home; return hx(defaultBinDir()); }
export function onPathRun(PATHENV: string, binDir: string) {
  const process: any = { env: { PATH: PATHENV } };
  @ONPATH@
  return onPath;
}
const hx = (s: string) => 'x' + Buffer.from(s, 'utf8').toString('hex');
const BAD = ['root로', '--prefix', '--bin-dir', '서버 꾸러미가 아니야', 'build 이름', '꾸러미 확인표 검사', '필수 파일이 빠졌어. 설치하지', '가 링크가 아니야', 'versions/<버전>',
  '이미 다른 버전', '확인표와 달라. 손으로', '필수 파일이 빠졌어. 손으로', '덮어쓰지'];
export async function installRun(c: any) {
  const folder = `${c.release}-${c.build}`;
  const prefix = c.prefix; const binLink = join('/b', 'lair');
  K = { info: c.hasInfo ? { build: c.build, release: c.release, root: c.root, platform: 'linux', version: 'v' } : null, installDir: c.installDir, manifestOk: c.manifestOk, layoutOk: c.layoutOk,
    existingOk: c.existingOk, reusedOk: c.reusedOk, cur: c.cur, bin: c.bin, targetOnDisk: c.targetOnDisk, target: join(prefix, 'versions', folder), currentLink: join(prefix, 'current'), binLink };
  UID = c.uidRoot ? 0 : 1000; ENV = {}; HOME = '/h'; OUT = ''; calls = { man: 0, lay: 0 }; did = { copy: false, cur: false, bin: false };
  STAT = new Map();
  if (c.cur.kind === 1) STAT.set(K.currentLink, 'dir'); else if (c.cur.kind >= 2) STAT.set(K.currentLink, 'link');
  if (c.bin.kind === 1) STAT.set(binLink, 'file'); else if (c.bin.kind === 2) STAT.set(binLink, 'link');
  const flags = new Map<string, string | true>();
  flags.set('prefix', c.prefixOk ? prefix : (c.prefixTrue ? true : 'rel/p')); flags.set('bin-dir', c.binDirOk ? '/b' : 'rel/b');
  let bad = '-'; let action = 1;
  try { await cmdInstall(flags); action = JSON.parse(OUT).action === 'installed' ? 0 : 1; }
  catch (e: any) {
    const i = BAD.findIndex(t => String(e.message).includes(t));
    if (i < 0) throw e;
    bad = String(i);
    if (i === 12) action = (did.copy || did.cur || did.bin) ? 0 : 1;
  }
  return `${bad}:${did.copy ? 1 : 0}${did.cur ? 1 : 0}${did.bin ? 1 : 0}:${action}`;
}
'''

SETTINGS_PREAMBLE = r'''type RemoteSettings = any;
const DEFAULT_TAILSCALE_PORT = 47881; const DEFAULT_CLOUDFLARE_PORT = 47882;
const hostname = () => '';
'''
SETTINGS_WRAPPERS = r'''
export { validPort, defaultSettings, normalizeFields };
export function hostCheck(hostId: string, fileId: string | undefined) {
  try { @CHK1@ } catch { return '0'; }
  @FIXED@
  const parsed: any = { hostId: fileId };
  try {
  @CHK2@
  } catch { return '1'; }
  return '-';
}
export function hostNameRun(host: string) {
  const hostname = () => host;
  @HOSTNAME@
  return defaultHostName();
}
'''

# (name, first line starts with, end rule): None = the one line, ('exact', text) = through the first later line equal to the first
# line's indent + text
SLICE_RULES = {
    'FOLDER_PART': (INSTALL_TS, 'const FOLDER_PART = ', None),
    'DEFPREFIX': (INSTALL_TS, 'export function defaultInstallPrefix(', ('exact', '}')),
    'DEFBIN': (INSTALL_TS, 'export function defaultBinDir(', ('exact', '}')),
    'ABSFLAG': (INSTALL_TS, 'function absoluteFlag(', ('exact', '}')),
    'COPYTREE': (INSTALL_TS, 'function copyTree(', ('exact', '}')),
    'LSTAT': (INSTALL_TS, 'function lstatOrNull(', ('exact', '}')),
    'CMD': (INSTALL_TS, 'export async function cmdInstall(', ('exact', '}')),
    'ONPATH': (INSTALL_TS, 'const onPath = (process.env.PATH', None),
    'HOST_ID': (SETTINGS_TS, 'const HOST_ID = ', None),
    'VALIDPORT': (SETTINGS_TS, 'function validPort(', ('exact', '}')),
    'DEFSET': (SETTINGS_TS, 'function defaultSettings(', ('exact', '}')),
    'NORM': (SETTINGS_TS, 'function normalizeFields(', ('exact', '}')),
    'CHK1': (SETTINGS_TS, 'if (!HOST_ID.test(hostId)) throw', None),
    'FIXED': (SETTINGS_TS, 'const fixedHostId = hostId.toLowerCase();', None),
    'CHK2': (SETTINGS_TS, "if (typeof parsed.hostId === 'string' && ", ('exact', '}')),
    'HOSTNAME': (SETTINGS_TS, 'export function defaultHostName(', ('exact', '}')),
}

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'structure', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=1500)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--lair-copy', help='a folder holding the Lair files at the pinned commit (lanes without the Lair repo)')
args = ap.parse_args()


def lair_text(f):
    if args.lair_copy:
        return (Path(args.lair_copy) / f).read_text()
    return subprocess.run(['git', '-C', LAIR, 'show', f'{COMMIT}:{f}'], capture_output=True, text=True, check=True).stdout


def slice_lines(lines, first, rule):
    i = next(k for k, l in enumerate(lines) if l.strip().startswith(first))
    if rule is None:
        return [lines[i]]
    ind = lines[i][:len(lines[i]) - len(lines[i].lstrip())]
    j = i + 1
    while lines[j] != ind + rule[1]:
        j += 1
    return lines[i:j + 1]


def lair_copy():
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir(parents=True)
    texts = {f: lair_text(f).split('\n') for f in (INSTALL_TS, SETTINGS_TS)}
    parts = {name: '\n'.join(slice_lines(texts[f], first, rule)).replace('export ', '', 1) if name != 'CMD' else '\n'.join(slice_lines(texts[f], first, rule))
             for name, (f, first, rule) in SLICE_RULES.items()}
    joined = '\n---\n'.join(parts[n] for n in SLICE_RULES)
    sha = hashlib.sha256(joined.encode()).hexdigest()
    if SLICES_SHA is not None:
        assert sha == SLICES_SHA, ('install.ts / settings.ts slices changed', sha)
    (WORK / 'slices.sha').write_text(sha + '\n')
    # `export` is dropped from the helper slices; keep it where the wrappers call them
    install_body = '\n'.join(parts[n] for n in ('FOLDER_PART', 'DEFPREFIX', 'DEFBIN', 'ABSFLAG', 'COPYTREE', 'LSTAT', 'CMD'))
    wrappers = INSTALL_WRAPPERS.replace('@ONPATH@', parts['ONPATH'])
    spec_body, spec_wrappers = install_body, wrappers
    for old, new in (("!isAbsolute(value))", "!isAbsolute(value) || bytes(value) > 1000000)"),):
        assert spec_body.count(old) == 1, old
        spec_body = spec_body.replace(old, new)
    old = "xdg && isAbsolute(xdg) ?"
    assert spec_body.count(old) == 1
    spec_body = spec_body.replace(old, "xdg && isAbsolute(xdg) && bytes(xdg) <= 1000000 ?")
    old = "item && isAbsolute(item) &&"
    assert spec_wrappers.count(old) == 1
    spec_wrappers = spec_wrappers.replace(old, "item && isAbsolute(item) && bytes(item) <= 1000000 &&")
    (dst / 'install_ts.ts').write_text(INSTALL_PREAMBLE.replace('@HOMEDIR@', HOME_TS) + install_body + '\n' + wrappers)
    (dst / 'install_spec.ts').write_text(INSTALL_PREAMBLE.replace('@HOMEDIR@', HOME_SPEC) + spec_body + '\n' + spec_wrappers)
    sw = SETTINGS_WRAPPERS
    for name in ('CHK1', 'FIXED', 'CHK2', 'HOSTNAME'):
        sw = sw.replace(f'@{name}@', parts[name])
    (dst / 'settings_ts.ts').write_text(SETTINGS_PREAMBLE + '\n'.join(parts[n] for n in ('HOST_ID', 'VALIDPORT', 'DEFSET', 'NORM')) + '\n' + sw)
    return dst


# ---------------------------------------------------------------- cases
def hx(s):
    return 'x' + s.encode('utf-8').hex()


def b(x):
    return '1' if x else '0'


def optx(v):
    return '-' if v is None else hx(v)


BIG = '/' + 'a' * 1000000          # 1,000,001 bytes: over the bound
EDGE = '/' + 'a' * 999999          # exactly 1,000,000 bytes: still usable
ABS = ['/a', '/a/b', '/a/b/', '/', '//a', '/a//b', '/a/./b', '/a/../b', '/..', '/a b', '/é/한', '/a/b/c/d', '/p', '/h', '/x/y']
RELS = ['', 'rel', '.', '..', 'a/b', '~/x', ' /a']
PREFIXES = ['/p', '/opt/lair', '/', '/a b', '/é', '/x/y/z']
BUILDS = ['1.2.3', 'x', 'abc-DEF_9+1.x', '', 'a/b', 'a b', 'é', 'a' * 80, 'a' * 81, '.', '..', '-', '+', 'b\n']
RELEASES = ['1.0.0', 'v2', 'r', '', 'a/b', '..', '../x', 'é', '1.0.0 ']


def normal(prefix, *rest):
    p = posixpath.normpath(prefix + '/' + '/'.join(rest))
    return '/' + p.lstrip('/')


def gen_flag(r):
    kind = r.choice([0, 1, 2, 2, 2])
    text = r.choice(ABS + RELS) if kind == 2 else None
    fallback = r.choice(ABS + RELS[:3])
    return {'k': 'A', 'flag': {'kind': kind, 'text': text}, 'fallback': fallback}


def gen_prefix(r):
    xdg = None if r.random() < 0.25 else r.choice(ABS + RELS)
    home = r.choice(ABS + RELS)
    return {'k': 'P', 'xdg': xdg, 'home': home, 'rel': (xdg is None or not xdg.startswith('/')) and not home.startswith('/')}


def gen_bindir(r):
    home = r.choice(ABS + RELS)
    return {'k': 'H', 'home': home, 'rel': not home.startswith('/')}


def gen_path(r):
    bin_dir = r.choice(['/a/b', '/h/.local/bin', '/', '/é/한', '/usr/bin', '/a b'])
    pool = [bin_dir, bin_dir + '/', bin_dir + '/.', bin_dir + '/x/..', '', 'rel', 'a/b', '/other', bin_dir[:-1] + 'z', '/zz' + bin_dir[3:], '//' + bin_dir.lstrip('/'), '/usr/local/bin', ':', '/h/.local/bin/']
    items = [r.choice(pool) for _ in range(r.choice([0, 1, 2, 3, 5, 8]))]
    return {'k': 'N', 'path': ':'.join(items), 'binDir': bin_dir}


def gen_install(r):
    prefix = r.choice(PREFIXES)
    good = r.random() < 0.55
    build, release = (r.choice(BUILDS[:3]), r.choice(RELEASES[:3])) if good else (r.choice(BUILDS), r.choice(RELEASES))
    folder = f'{release}-{build}'
    target = normal(prefix, 'versions', folder)
    root = target if r.random() < 0.45 else r.choice(['/r', '/r/x', prefix + '/other'])
    install_dir = r.choice([prefix, prefix, None, '/else'])
    t = lambda p=0.9: r.random() < p
    ck = r.choice([0, 0, 1, 2, 3, 3])
    cur = {'kind': ck, 'folder': folder if r.random() < 0.7 else r.choice(['other-1', folder + 'x', 'é'])}
    wanted = normal(prefix, 'current', 'bin', 'lair')
    bk = r.choice([0, 0, 1, 2, 2])
    bin_ = {'kind': bk, 'target': wanted if r.random() < 0.6 else r.choice(['/else/lair', '', wanted + '/'])}
    return {'k': 'I', 'rel': False, 'uidRoot': r.random() < 0.06, 'prefixOk': t(0.95), 'prefixTrue': r.random() < 0.5, 'binDirOk': t(0.95), 'hasInfo': t(0.95),
            'build': build, 'release': release, 'root': root, 'installDir': install_dir, 'manifestOk': t(), 'layoutOk': t(), 'cur': cur,
            'targetOnDisk': r.random() < 0.5, 'existingOk': t(), 'reusedOk': t(), 'bin': bin_, 'prefix': prefix}


# raw JSON text of a port field and the host token for Number(value): `i<n>` an integer with |n| <= 2^53, else `o`
PORTS = [('2000', 'i2000'), ('1023', 'i1023'), ('1024', 'i1024'), ('65535', 'i65535'), ('65536', 'i65536'), ('0', 'i0'), ('-1', 'i-1'), ('47881', 'i47881'),
         ('"2000"', 'i2000'), ('" 2000 "', 'i2000'), ('"0x800"', 'i2048'), ('"1e3"', 'i1000'), ('""', 'i0'), ('null', 'i0'), ('true', 'i1'), ('false', 'i0'),
         ('[2000]', 'i2000'), ('[]', 'i0'), ('{}', 'o'), ('[1,2]', 'o'), ('"abc"', 'o'), ('2.5', 'o'), ('1e300', 'o'), ('9007199254740993', 'i9007199254740992'),
         ('"1_000"', 'o'), ('"1024.0"', 'i1024'), ('"-0"', 'i0'), ('"+2000"', 'i2000'), ('"2000n"', 'o'), ('4.0e3', 'i4000'), ('"\\u00a02000"', 'i2000'),
         ('["2000"]', 'i2000'), ('[[2000]]', 'i2000'), ('"٢٠٠٠"', 'o'), ('"Infinity"', 'o'), ('-5', 'i-5'), ('"0b11111111111"', 'i2047'), ('"0o2000"', 'i1024'),
         ('1023.9999', 'o'), ('"65535.0"', 'i65535'), ('"\\n2000\\t"', 'i2000'), ('"1 000"', 'o')]
NAMES = ['', ' ', '  x  ', ' ', '﻿', ' x ', '​', '᠎', '\u0085', ' y ', '\t\n', 'é', '한 국', 'x ', 'host-1', ' a b ', '　z']
VIAS = ['cloudflare', 'proxy', 'Cloudflare', '', 'x', None, 1, True]
HOSTNAMES = ['Lair server', 'mac', 'a b']


def jv_bool(v):
    return 'b1' if v is True else 'b0' if v is False else 'o'


def jv_text(v):
    return 't' + v.encode('utf-8').hex() if isinstance(v, str) else 'o'


def child(parent, key):
    return (parent.get(key), True) if isinstance(parent, dict) and key in parent else (None, False)


def gen_fields(r):
    raw = {}
    toks = {}
    for key, kinds in (('enabled', 'b'), ('hostName', 't'), ('tailscale', 'bp'), ('cloudflare', 'bpv'), ('push', 'b')):
        if r.random() < 0.15:
            toks[key] = None
            continue
        if kinds == 'b':
            raw[key] = r.choice([True, False, None, 0, 'no', [], {}])
        elif kinds == 't':
            raw[key] = r.choice(NAMES + [None, 3, True])
        else:
            if r.random() < 0.12:
                raw[key] = r.choice([None, 'x', 5, [], True])
                continue
            o = {}
            if r.random() < 0.8:
                o['enabled'] = r.choice([True, False, None, 0, 'no'])
            if r.random() < 0.8:
                rawjson, _ = r.choice(PORTS)
                o['port'] = ('port', rawjson)
            if 'v' in kinds and r.random() < 0.7:
                o['via'] = r.choice(VIAS)
            raw[key] = o
    # the host reads each field with the same optional chaining as Lair
    def get(path):
        parent, key = path
        v = raw.get(parent) if parent else None
        return v

    text = lambda parent, key: json.dumps(raw[parent][key]) if parent in raw and isinstance(raw[parent], dict) and key in raw[parent] and not isinstance(raw[parent][key], tuple) else None
    # build the JSON text with the port fields spliced in as their raw JSON
    def dump(v):
        if isinstance(v, dict):
            return '{' + ','.join(json.dumps(k) + ':' + (v[k][1] if isinstance(v[k], tuple) else dump(v[k])) for k in v) + '}'
        return json.dumps(v)
    rawjson = dump(raw)

    def sub(parent, key):
        o = raw.get(parent)
        if isinstance(o, dict) and key in o:
            return o[key]
        return None
    def port_tok(parent):
        v = sub(parent, 'port')
        if v is None:
            return 'o'
        return dict(PORTS)[v[1]]
    tokens = [jv_bool(raw.get('enabled')), jv_text(raw.get('hostName')), jv_bool(sub('tailscale', 'enabled')), port_tok('tailscale'),
              jv_bool(sub('cloudflare', 'enabled')), port_tok('cloudflare'), jv_text(sub('cloudflare', 'via')), jv_bool(sub('push', 'enabled'))]
    return {'k': 'F', 'rel': False, 'raw': rawjson, 'tokens': tokens, 'name': r.choice(HOSTNAMES)}


ROWS = [('"s"', 't'), ('1', 'o'), ('null', 'o'), ('true', 'o'), ('{}', 'o'), ('[]', 'o'), ('"é한"', 't'), ('""', 't'), ('["a"]', 'o'), ('0', 'o')]


def gen_kept(r):
    rows, toks = [], []
    for i in range(r.choice([0, 1, 2, 4, 7])):
        text, kind = r.choice(ROWS)
        if kind == 't':
            s = f'r{i}' + json.loads(text)
            rows.append(json.dumps(s))
            toks.append('t' + s.encode().hex())
        else:
            rows.append(text)
            toks.append('o')
    if r.random() < 0.8:
        return {'k': 'K', 'rel': False, 'arr': True, 'raw': '[' + ','.join(rows) + ']', 'rows': toks}
    junk = r.choice(['"x"', '{}', 'null', '5', '{"0":"a"}', 'true'])   # not an array: Lair keeps nothing whatever the rows would be
    return {'k': 'K', 'rel': False, 'arr': False, 'raw': junk, 'rows': toks}


def gen_port(r):
    rawjson, tok = r.choice(PORTS)
    return {'k': 'T', 'rel': False, 'raw': rawjson, 'tok': tok, 'fallback': r.choice([47881, 47882, 1024, 65535, 1, 7000])}


UUID = '0123abcd-4567-89ef-0123-456789abcdef'
IDS = [UUID, UUID.upper(), '0123ABcd-4567-89Ef-0123-456789abCDef', UUID[:-1], UUID + 'a', UUID.replace('-', '_', 1), UUID.replace('0', 'g', 1), UUID.replace('-', ''),
       '', UUID + '\n', UUID[:8] + '-' + UUID[9:13] + UUID[13:], 'é' + UUID[1:], UUID[:35] + 'é', ' ' + UUID[1:], UUID.replace('a', 'K', 1)]
FILES = [None, UUID, UUID.upper(), UUID.replace('0123', '0124'), '', UUID + ' ', UUID.replace('a', 'K', 1), UUID.replace('b', 'B'), 'x']


def gen_hostid(r):
    return {'k': 'C', 'rel': False, 'id': r.choice(IDS), 'file': r.choice(FILES)}


HOSTS = ['mac', 'mac.local', '.local', 'a.local.local', 'x.LOCAL', 'local', '.localx', 'é.local', '', 'Lair.local\n', 'host.local ', 'a.local', 'l.local', '한.local', '..local', 'x.loca']


def gen_cases():
    r = random.Random(args.seed)
    gens = [gen_flag] * 3 + [gen_prefix] * 2 + [gen_bindir, gen_path] * 2 + [gen_install] * 10 + [gen_port] * 2 + [gen_fields] * 4 + [gen_kept] * 2 + [gen_hostid] * 2
    cases = [r.choice(gens)(r) for _ in range(args.random)]
    cases += [{'k': 'D', 'rel': False, 'name': n} for n in HOSTNAMES + ['', 'é']]
    cases += [{'k': 'X', 'rel': False, 'host': h} for h in HOSTS]
    cases += [{'k': 'T', 'rel': False, 'raw': a, 'tok': t, 'fallback': 47881} for a, t in PORTS]
    # exhaustive verdict order: every single failing input on an otherwise good install
    good = gen_install(random.Random(3))
    base = {**good, 'uidRoot': False, 'prefixOk': True, 'binDirOk': True, 'hasInfo': True, 'build': '1.2.3', 'release': '1.0.0', 'prefix': '/p', 'root': '/r', 'installDir': None,
            'manifestOk': True, 'layoutOk': True, 'cur': {'kind': 0, 'folder': ''}, 'targetOnDisk': False, 'existingOk': True, 'reusedOk': True, 'bin': {'kind': 0, 'target': ''}}
    folder = '1.0.0-1.2.3'
    wanted = '/p/current/bin/lair'
    variants = [{}, {'uidRoot': True}, {'prefixOk': False}, {'binDirOk': False}, {'hasInfo': False}, {'build': 'a b'}, {'manifestOk': False}, {'layoutOk': False},
                {'cur': {'kind': 1, 'folder': ''}}, {'cur': {'kind': 2, 'folder': ''}}, {'cur': {'kind': 3, 'folder': 'zz'}}, {'cur': {'kind': 3, 'folder': folder}},
                {'targetOnDisk': True}, {'targetOnDisk': True, 'existingOk': False}, {'targetOnDisk': True, 'reusedOk': False},
                {'installDir': '/p', 'root': '/p/versions/' + folder}, {'installDir': '/p', 'root': '/p/versions/' + folder, 'targetOnDisk': True, 'existingOk': False},
                {'installDir': '/q', 'root': '/p/versions/' + folder}, {'installDir': '/p', 'root': '/p/versions/other'},
                {'bin': {'kind': 1, 'target': ''}}, {'bin': {'kind': 2, 'target': wanted}}, {'bin': {'kind': 2, 'target': '/else'}},
                {'cur': {'kind': 3, 'folder': folder}, 'bin': {'kind': 2, 'target': wanted}, 'installDir': '/p', 'root': '/p/versions/' + folder},
                {'cur': {'kind': 3, 'folder': folder}, 'bin': {'kind': 2, 'target': wanted}, 'targetOnDisk': True},
                {'cur': {'kind': 3, 'folder': folder}, 'bin': {'kind': 1, 'target': ''}}, {'prefix': '/', 'bin': {'kind': 2, 'target': '/current/bin/lair'}}]
    for v in variants:
        cases.append({**base, **v})
    # boundaries of the 1,000,000 byte bound (KD-4)
    cases.append({'k': 'A', 'rel': False, 'big': True, 'flag': {'kind': 2, 'text': BIG}, 'fallback': '/a'})
    cases.append({'k': 'A', 'rel': False, 'flag': {'kind': 2, 'text': EDGE}, 'fallback': '/a'})
    cases.append({'k': 'P', 'rel': False, 'big': True, 'xdg': BIG, 'home': '/h'})
    cases.append({'k': 'P', 'rel': False, 'xdg': EDGE[:-12], 'home': '/h'})
    cases.append({'k': 'P', 'rel': False, 'big': True, 'xdg': None, 'home': BIG})
    cases.append({'k': 'H', 'rel': False, 'big': True, 'home': BIG})
    cases.append({'k': 'N', 'rel': False, 'big': True, 'path': '/x:' + BIG, 'binDir': BIG})
    cases.append({'k': 'N', 'rel': False, 'path': '/x:' + EDGE, 'binDir': EDGE})
    return cases


# ---------------------------------------------------------------- harness lines (README.md "Entries")
def harness_line(cs):
    k = cs['k']
    if k == 'A':
        f = cs['flag']
        return ' '.join(['A', str(f['kind'])] + ([hx(f['text'])] if f['kind'] == 2 else []) + [hx(cs['fallback'])])
    if k == 'P':
        return ' '.join(['P', optx(cs['xdg']), hx(cs['home'])])
    if k == 'H':
        return ' '.join(['H', hx(cs['home'])])
    if k == 'N':
        return ' '.join(['N', hx(cs['path']), '58', hx(cs['binDir'])])
    if k == 'I':
        cur = [str(cs['cur']['kind'])] + ([hx(cs['cur']['folder'])] if cs['cur']['kind'] == 3 else [])
        bin_ = [str(cs['bin']['kind'])] + ([hx(cs['bin']['target'])] if cs['bin']['kind'] == 2 else [])
        return ' '.join(['I', b(cs['uidRoot']), b(cs['prefixOk']), b(cs['binDirOk']), b(cs['hasInfo']), hx(cs['build']), hx(cs['release']), hx(cs['root']), optx(cs['installDir']),
                         b(cs['manifestOk']), b(cs['layoutOk'])] + cur + [b(cs['targetOnDisk']), b(cs['existingOk']), b(cs['reusedOk'])] + bin_ + [hx(cs['prefix'])])
    if k == 'T':
        return f"T {cs['tok']} {cs['fallback']}"
    if k == 'D':
        return f"D {hx(cs['name'])}"
    if k == 'F':
        return ' '.join(['F'] + cs['tokens'] + [hx(cs['name'])])
    if k == 'K':
        return ' '.join(['K', b(cs['arr']), str(len(cs['rows']))] + cs['rows'])
    if k == 'C':
        return ' '.join(['C', hx(cs['id']), optx(cs['file'])])
    if k == 'X':
        return f"X {hx(cs['host'])}"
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
    main.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', str(generated)).replace('@HAND@', str(HERE / 'hand/srvsetup.rs')))
    exe = out / 'runner'
    checked([rustc, '-O', '--edition', '2021', str(main), '-o', str(exe), *extra])
    return exe


def judged_cases():
    cases = gen_cases()
    (WORK / 'cases.json').write_text(json.dumps(cases))
    lair = lair_copy()
    p = command(['node', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.json')])
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    expect = p.stdout.split('\n')[:-1]
    assert len(expect) == len(cases), (len(expect), len(cases))
    bad = [(cs, e) for cs, e in zip(cases, expect) if e.split('\t')[2] == 'UNEXPLAINED']
    assert not bad, f'ts != spec outside the KDs: {[(c["k"], e[:200]) for c, e in bad[:3]]}'
    for cs, e in zip(cases, expect):
        want, spec_row, kd = e.split('\t')
        cs['line'] = harness_line(cs)
        cs['want'] = spec_row
        cs['kd'] = kd
    return cases


def output(exe, lane, lines, n=1):
    text = checked([str(exe), lane, str(n)], input=''.join(l + '\n' for l in lines))
    rows = [l.split('\t') for l in text.splitlines()]
    if len(rows) != len(lines):
        raise RuntimeError(f'{lane}: {len(rows)} answers for {len(lines)} cases')
    return rows


def diffs(exe, lane, cases):
    rows = output(exe, lane, [c['line'] for c in cases])
    return [(i, c['k'], c['want'][:80], r[0][:80]) for i, (c, r) in enumerate(zip(cases, rows)) if c['want'] != r[0]]


MUTANTS = {
    'ins_root_ignored': ('if i.uid_root { return refused(InstBad::Root); }', ''),
    'ins_bin_dir_ignored': ('if !i.bin_dir_ok { return refused(InstBad::BadBinDir); }', ''),
    'ins_info_ignored': ('if !i.has_info { return refused(InstBad::NoInfo); }', ''),
    'ins_layout_ignored': ('if !i.layout_ok { return refused(InstBad::Layout); }', ''),
    'ins_other_version': ('if !string_eq(f, string_to_str(folder)) { return refused(InstBad::OtherVersion); }', 'if false { return refused(InstBad::OtherVersion); }'),
    'ins_in_place_root': ('&& string_eq(view(i.root), string_to_str(target))', ''),
    'ins_existing_layout': ('if !i.reused_ok { return refused(InstBad::ExistingLayout); }', ''),
    'ins_link_current_always': ('Cur::Absent => { link_current = true; },', 'Cur::Absent => {},'),
    'ins_bin_not_link': ('Bin::NotLink => { taken = true; },', 'Bin::NotLink => {},'),
    'ins_wanted': ('join_under(view(i.prefix), "current/bin/lair")', 'join_under(view(i.prefix), "current/bin")'),
    'ins_action': ('if copy_tree || link_current || link_bin { action = Action::Installed; }', 'if copy_tree || link_current { action = Action::Installed; }'),
    'folder_plus': ('c == 46 || c == 95 || c == 43 || c == 45', 'c == 46 || c == 95 || c == 45'),
    'folder_len': ('if len(build) == 0 || len(build) > 80 { return false; }', 'if len(build) == 0 || len(build) > 81 { return false; }'),
    'flag_relative_ok': ('if !usable(t) { return FlagOut::Bad; }', 'if len(t) == 0 { return FlagOut::Bad; }'),
    'prefix_xdg_any': ('if usable(x) { return join_under(x, "lair-server"); }', 'if len(x) > 0 { return join_under(x, "lair-server"); }'),
    'prefix_dir': ('None => { return join_under(home, ".local/share/lair-server"); },', 'None => { return join_under(home, ".local/share/lair"); },'),
    'bin_dir_share': ('join_under(home, ".local/bin")', 'join_under(home, ".local/share")'),
    'join_unusable': ('if usable(base) {\n    text = string_push_str(move text, base);\n  }', 'text = string_push_str(move text, base);'),
    'on_path_last': ('if i == len(path_env) || i64(path_env[i]) == i64(sep) {', 'if i < len(path_env) && i64(path_env[i]) == i64(sep) {'),
    'on_path_resolve': ('return string_eq(r, bin_dir);', 'return len(r) == len(bin_dir);'),
    'port_min': ('if n >= 1024 && n <= 65535 { return u32(n); }', 'if n >= 1023 && n <= 65535 { return u32(n); }'),
    'port_max': ('if n >= 1024 && n <= 65535 { return u32(n); }', 'if n >= 1024 && n <= 65536 { return u32(n); }'),
    'not_false_other': ('JVal::Other => { return true; },', 'JVal::Other => { return false; },'),
    'is_true_flip': ('fn is_true(v: JVal) -> bool\n{\n  match v {\n    JVal::Bool(b) => { return b; },', 'fn is_true(v: JVal) -> bool\n{\n  match v {\n    JVal::Bool(b) => { return !b; },'),
    'name_blank_kept': ('if len(tr) == 0 { return string_from(host_name); }', ''),
    'via_proxy': ('if string_eq(t, "proxy") { return Via::Proxy; }', ''),
    'kept_arr_ignored': ('if !addresses_arr { return move kept; }', ''),
    'kept_text_only': ('fn row_is_text(row: JRow) -> bool\n{\n  match row.v {\n    JVal::Text(t) => { return true; },', 'fn row_is_text(row: JRow) -> bool\n{\n  match row.v {\n    JVal::Text(t) => { return false; },'),
    'hostid_len': ('if len(t) != 36 { return false; }', 'if len(t) != 35 { return false; }'),
    'hostid_dash': ('if i == 8 || i == 13 || i == 18 || i == 23 {', 'if i == 8 || i == 13 || i == 18 {'),
    'hostid_fold': ('if c >= 65 && c <= 90 { return c + 32; }', ''),
    'hostid_mismatch': ('if !same_fold(f, host_id) { return Some(HostBad::Mismatch); }', ''),
    'host_local_len': ('if len(host) >= 6 &&', 'if len(host) >= 7 &&'),
    'host_empty': ('if cut == 0 { return string_from("Lair server"); }', ''),
}


def run_mutants(cases):
    src = (HERE / 'root.pruv').read_text()
    failed = False
    for name, (before, after) in MUTANTS.items():
        assert src.count(before) == 1, (name, src.count(before))
        try:
            exe = build('rust', f'mut_{name}', src.replace(before, after))
        except RuntimeError as err:
            print(f'mutant {name}: rejected ({str(err)[-80:]!r})')
            continue
        hits = len(diffs(exe, 'pruv', cases))
        print(f'mutant {name}: {"detected (%d cases)" % hits if hits else "SURVIVED"}', flush=True)
        failed |= hits == 0
    return failed


def structure():
    def shapes(file):
        src = (HERE / file).read_text()
        m = re.search(r'^// -+ install\.ts$', src, re.M)
        src = src[m.start():]
        fns = []
        for vis, name, params in re.findall(r'^(pub )?fn (\w+)\(([^)]*)\)', src, re.M):
            if vis:
                fns.append((name, re.findall(r'(?:^|,)\s*(?:(?:mut|take) )?(\w+)\s*:', params)))
        types = []
        for kind, name, body in re.findall(r'^pub (enum|struct) (\w+)\s*\{([^}]*)}', src, re.M):
            types.append((kind, name, re.findall(r'(\w+)\s*:', body) if kind == 'struct' else re.findall(r'(\w+)\s*(?:\([^)]*\))?\s*(?:,|$)', body.strip())))
        return fns, types
    h, p = shapes('hand/srvsetup.rs'), shapes('root.pruv')
    print(f'structure: {len(p[0])} entries, {len(p[1])} types; entry shape/order diff = {int(h != p)}')
    if h != p:
        for a, b2 in zip(h[0] + h[1], p[0] + p[1]):
            if a != b2:
                print('  hand', a, '\n  pruv', b2)
                break
    return h != p


# ---------------------------------------------------------------- perf (smoke)
def perf_cells():
    r = random.Random(7)
    base = {'uidRoot': False, 'prefixOk': True, 'binDirOk': True, 'hasInfo': True, 'build': '1.2.3', 'release': '1.0.0', 'prefix': '/p', 'root': '/r', 'installDir': None,
            'manifestOk': True, 'layoutOk': True, 'cur': {'kind': 0, 'folder': ''}, 'targetOnDisk': False, 'existingOk': True, 'reusedOk': True, 'bin': {'kind': 0, 'target': ''}}
    folder = '1.0.0-1.2.3'
    path = ':'.join(f'/usr/local/opt/pkg{k}/bin' for k in range(199)) + ':/h/.local/bin'
    rows = []
    for i in range(2000):
        rows.append(f'r{i}-é한' if i % 3 else None)
    cells = [
        ('install_plan_new', {'k': 'I', **base}, 20000),
        ('install_plan_done', {'k': 'I', **base, 'cur': {'kind': 3, 'folder': folder}, 'installDir': '/p', 'root': '/p/versions/' + folder,
                               'bin': {'kind': 2, 'target': '/p/current/bin/lair'}}, 20000),
        ('install_plan_root', {'k': 'I', **base, 'uidRoot': True}, 200000),
        ('on_path_M', {'k': 'N', 'path': path, 'binDir': '/h/.local/bin'}, 200),
        ('default_prefix', {'k': 'P', 'xdg': None, 'home': '/Users/someone'}, 100000),
        ('absolute_flag', {'k': 'A', 'flag': {'kind': 2, 'text': '/a/./b/../c'}, 'fallback': '/x'}, 100000),
        ('normalize_tiny', {'k': 'F', 'tokens': ['b1', 't' + ' Lair host '.encode().hex(), 'b1', 'i2000', 'b1', 'i47882', 't' + b'proxy'.hex(), 'b1'], 'name': 'mac'}, 50000),
        ('kept_M', {'k': 'K', 'arr': True, 'rows': ['o' if x is None else 't' + x.encode().hex() for x in rows]}, 100),
        ('kept_L', {'k': 'K', 'arr': True, 'rows': ['o' if x is None else 't' + x.encode().hex() for x in rows * 10]}, 10),  # GAPFIX-11
        ('host_id_tiny', {'k': 'C', 'id': '0123ABCD-4567-89ef-0123-456789abcdef', 'file': '0123abcd-4567-89ef-0123-456789abcdef'}, 200000),
        ('host_name_tiny', {'k': 'X', 'host': 'some-machine.local'}, 100000),
    ]
    for name, cs, n in cells:
        cs['name'] = name
        cs['n'] = n
        cs['line'] = harness_line(cs)
    return cells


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
        print(f'judged: {len(cases)} cases {dict(Counter(c["k"] for c in cases))} KD {dict(Counter(c["kd"] for c in cases if c["kd"]))}', flush=True)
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
                print(f'rs/{backend}/{lane}: {len(cases)} cases, {len(d)} unexplained differences', d[:5], flush=True)
                failed |= bool(d)
    if args.only in (None, 'mutants') and 'rust' in binaries:
        failed |= run_mutants(cases)
    if args.only in (None, 'perf') and binaries:
        smoke(binaries, args.rounds)
    return failed


if __name__ == '__main__':
    sys.exit(main())
