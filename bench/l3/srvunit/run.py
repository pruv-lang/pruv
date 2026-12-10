#!/usr/bin/env python3
"""LMAP-UC runner: generated cases (boundaries + random) judged by Node on the exact Lair 5144fa1c7 lines of src/server/service-unit.ts
(8 to the end, behind a stub preamble); hand Rust and Pruv compared on rs/rust and rs/llvm; mutants of root.pruv; structure check;
smoke perf cells with allocs and peak heap.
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
COMMIT = '5144fa1c7'
SRC = 'src/server/service-unit.ts'

PREAMBLE = r'''import { posix } from 'node:path';
const W = () => (globalThis as any).__w;
const delimiter = ':';
const { dirname, isAbsolute, join, resolve } = posix;
const homedir = () => '/home/u';
const userInfo = () => ({ username: W().user ?? 'u' });
const __filename = '/x/service-unit.js';
const fail = (code: any, stderr = '') => ({ code, stdout: '', stderr });
const execFile = (cmd: string, args: string[], _o: any, cb: any) => {
  const w = W(); w.calls.push(cmd + ' ' + args.join(' '));
  const a = args.join(' ');
  let r: any;
  if (cmd === 'loginctl') r = w.linger ?? { code: 0, stdout: 'Linger=yes\n' };
  else if (a === '--user show-environment') r = w.supported === false ? fail(w.missing ? 'ENOENT' : 1, 'no bus') : { code: 0, stdout: '' };
  else if (a.includes('is-enabled')) r = w.enabled ?? { code: 0, stdout: 'enabled\n' };
  else if (a.includes('is-active')) r = w.active ?? { code: 0, stdout: 'active\n' };
  else if (a.includes('NRestarts')) r = w.restarts ?? { code: 0, stdout: '0\n' };
  else if (a.includes('MainPID')) { const p = w.polls; r = { code: 0, stdout: p.length ? p[Math.min(w.mainIx++, p.length - 1)].main : '' }; }
  else if (a.includes('--user stop')) r = w.stop ?? { code: 0, stdout: '' };
  else if (a.includes('daemon-reload')) r = w.reload ?? { code: 0, stdout: '' };
  else if (a.includes('disable')) r = w.disable ?? { code: 0, stdout: '' };
  else if (a.includes('enable')) r = w.enable ?? { code: 0, stdout: '' };
  else r = { code: 0, stdout: '' };
  queueMicrotask(() => {
    if (r.code === 0) cb(null, r.stdout, r.stderr ?? '');
    else cb(Object.assign(new Error(r.stderr || 'failed'), { code: r.code }), r.stdout ?? '', r.stderr ?? '');
  });
};
const lstatSync = (_p: string) => { if (W().file === null || W().file === undefined) throw Object.assign(new Error('nf'), { code: 'ENOENT' }); return { isFile: () => true }; };
const readFileSync = (_p: string, _e: string) => W().file;
const mkdirSync = (p: string, _o: any) => { W().calls.push('mkdir ' + p); };
const writeFileSync = (p: string, _t: string, _o: any) => { W().calls.push('write'); };
const renameSync = (_a: string, _b: string) => { W().calls.push('rename'); };
const rmSync = (p: string, _o: any) => { W().calls.push('rm'); };
const resolveDataDirectory = (p: string): Promise<{ path: string }> => {
  const t = (W().resolve ?? {})[p];
  if (t === null) return Promise.reject(new Error('gone'));
  return Promise.resolve({ path: t ?? p });
};
const readBuildInfo = () => W().info ?? null;
const describeInstall = (info: any) => (info ? W().install ?? null : null);
const queryManagementSocket = async (_d: string, _c: string): Promise<any> => {
  const w = W();
  if (!w.liveDone) { w.liveDone = true; return w.live ?? { ok: false }; }
  return w.polls.length ? w.polls[Math.min(w.respIx++, w.polls.length - 1)].resp : { ok: false };
};
(process as any).getuid = () => W().uid ?? 1000;
Date.now = () => (W().tick += 10000);
(globalThis as any).setTimeout = (f: any, _ms: number) => { queueMicrotask(f); return 0 as any; };
'''

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'structure', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=1500)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--lair-copy', help='a folder holding src/server/service-unit.ts at the pinned commit (lanes without the Lair repo)')
args = ap.parse_args()


def lair_text():
    if args.lair_copy:
        return (Path(args.lair_copy) / SRC).read_text()
    return subprocess.run(['git', '-C', LAIR, 'show', f'{COMMIT}:{SRC}'], capture_output=True, text=True, check=True).stdout


def lair_copy():
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir(parents=True)
    lines = lair_text().split('\n')
    assert lines[0].startswith("import { execFile } from 'node:child_process'"), 'header moved'
    assert lines[8].startswith("export const SERVICE_UNIT_NAME"), lines[8]
    body = '\n'.join(lines[8:])
    (dst / 'blocks_ts.ts').write_text(PREAMBLE + body)
    (dst / 'body.sha').write_text(hashlib.sha256(body.encode()).hexdigest())
    return dst


# ---------------------------------------------------------------- cases
def hx(s):
    return 'x' + s.encode('utf-8').hex()


def ox(s):
    return '-' if s is None else hx(s)


def b(x):
    return '1' if x else '0'


ALPHA = ['a', 'b', 'x', '-', '=', '/', ' ', ' ', '\t', '"', '"', '\\', '%', '%', '$', '$', '1', 'é', '한', '\u00a0', '\u2028', '\u2029', '\u3000', '\ufeff', '\u200a', '😀', '\n', '\r', '\v']
CONTROLS = ['\x00', '\n', '\x1f', '\x7f', '\t', '\r']


def rand_text(r, n, alpha=ALPHA):
    return ''.join(r.choice(alpha) for _ in range(n))


def quoted(w):
    return '"' + w.replace('\\', '\\\\').replace('"', '\\"').replace('%', '%%').replace('$', '$$') + '"'


WORDS = ['', 'a', 'a b', '"', '\\', '%', '$', '%%', '$$', '"quoted"', 'back\\slash', '100%', '$HOME', 'é한😀', 'tab\there', 'x=y', '--data-dir=/d', '--data-dir=', '/opt/lair/bin/lair']


def gen_cases():
    r = random.Random(args.seed)
    cs = []
    # parseExecStart
    texts = ['', ' ', '""', '"', '\\', '"\\', '"\\"', '"\\""', 'a', 'a b', ' a  b ', '"a b"', '"a"b', 'a"b c"d', '%%', '%', '%%%', '%%%%', '$$', '$%', '%$', '"%%"', '"$$"', 'a%%b', '\\"', '"a\\\\b"',
             '"a\\%b"', '"%\\%"', 'a\u00a0b', 'a\u2028b', 'a\u2029b', 'a\u3000b', 'a\ufeffb', 'a\u200ab', 'a\u200bb', 'a\u180eb', 'a\u0085b', '\t\n\r\v\fa', '"\u00e9\\\u00e9"', '"\\😀"', '😀 "😀"', 'ExecStart', '--data-dir=/x', '"--data-dir=/x y"',
             '"a" "b"', '"a""b"', '""""', '" "', '"" ""', 'a "', '%"%"', '"%" "%"', '$"$$"']
    for t in texts:
        cs.append({'k': 'E', 'value': t})
    for _ in range(args.random):
        if r.random() < 0.5:
            cs.append({'k': 'E', 'value': rand_text(r, r.choice([1, 2, 3, 5, 8, 14, 30]))})
        else:
            ws = [r.choice(WORDS) if r.random() < 0.6 else rand_text(r, r.choice([1, 2, 4, 9]), ALPHA[:24]) for _ in range(r.choice([1, 2, 3, 5, 9]))]
            sep = r.choice([' ', '  ', '\t', ' \n '])
            cs.append({'k': 'E', 'value': sep.join(quoted(w.replace('\n', ' ').replace('\r', ' ')) for w in ws)})
    # serializeEnvironment
    for name in ['PATH', '', 'A=B', 'x"y', 'é']:
        for value in WORDS + ['/usr/bin:/bin', 'a\nb', 'a\x00b', 'a\x7fb', 'a\x1fb', 'a\x20b', '\x80']:
            cs.append({'k': 'V', 'name': name, 'value': value})
    for _ in range(300):
        cs.append({'k': 'V', 'name': rand_text(r, r.choice([0, 1, 4])), 'value': rand_text(r, r.choice([0, 3, 9, 20]), ALPHA[:24] + (CONTROLS if r.random() < 0.3 else []))})
    # servicePathValue
    items = ['/usr/bin', '/bin', '/usr/local/bin', 'rel', '', '/a', '/a/', '//', '/opt/é', '.', '/x y', '/usr/bin/', '/b', '~/bin', '/a', '/bin']
    for path in ['', ':', '::', '/', '/usr/bin', '/usr/local/bin:/usr/bin:/bin', '/bin:/usr/bin', 'rel:/a:rel', '/a:/a:/a', '\u00e9:/\u00e9', ':/a:']:
        cs.append({'k': 'P', 'path': path})
    for _ in range(300):
        cs.append({'k': 'P', 'path': ':'.join(r.choice(items) for _ in range(r.choice([0, 1, 2, 4, 7, 12])))})
    # renderUnit
    for words in [[], ['/opt/lair'], ['/opt/lair', 'x y'], ['a"b', 'c\\d', '%', '$'], ['é한'], ['bad\nword'], ['\x00'], ['a\x7f']]:
        for dir in ['/data/lair', '/d d', '/d"q', '/d\\x', '/d%', '/d$', '', '/d\nx', '/é']:
            for path in ['/usr/bin:/bin', '', '/a"b', '/a%b', '/a\nb', '/é']:
                cs.append({'k': 'R', 'words': words, 'dir': dir, 'path': path})
    for _ in range(300):
        cs.append({'k': 'R', 'words': [r.choice(WORDS) if r.random() < 0.7 else rand_text(r, 5, ALPHA[:24]) for _ in range(r.choice([0, 1, 2, 3, 6]))],
                   'dir': rand_text(r, r.choice([0, 3, 8]), ALPHA[:24]), 'path': r.choice(['/usr/bin:/bin', rand_text(r, 6, ALPHA[:24])])})
    # readUnitFile (the text part)
    heads = ['', '[Unit]\n', '# c\n[Service]\nType=simple\n', 'ExecStart=\n', 'xExecStart=/a\n', ' ExecStart=/a\n', 'ExecStart /a\n']
    execs = ['ExecStart=', 'ExecStart= ', 'ExecStart="/opt/lair" "host" "serve" "--data-dir=/data/lair"', 'ExecStart=/a --data-dir=/x', 'ExecStart="/a" "--data-dir=/x" "--data-dir=/y"',
             'ExecStart="/a" "--data-dir=/x', 'ExecStart="/a\\', 'ExecStart=--data-dir=', 'ExecStart="--data-dir="', 'ExecStart=a "" b', 'ExecStart="é" "--data-dir=/é한"',
             'ExecStart=a  \t b\r', 'ExecStart=%% $$', 'ExecStart="--data-dir=/d%%x$$y"', 'ExecStart=\u00a0a', 'ExecStart=--data-dir=/a\u2028--data-dir=/b']
    tails = ['', '\n', '\r\n', 'Restart=no\n', 'ExecStart=/second --data-dir=/z\n']
    for h in heads:
        for e in execs:
            for t in tails:
                cs.append({'k': 'U', 'text': h + e + t})
    for t in ['', '\n', 'ExecStart', 'ExecStart=', '\nExecStart=a', 'a\r\nExecStart=a\r\n', '[Service]\nexecstart=/a\n']:
        cs.append({'k': 'U', 'text': t})
    # readServiceStatus pieces
    outs = ['', 'yes\n', 'no\n', 'Linger=yes\n', 'Linger=no\n', 'Linger=yes', 'Linger=no', 'Linger=maybe\n', 'Linger=yes \n', ' Linger=yes\n', 'linger=yes\n', 'Linger=yes\nLinger=no\n', 'Linger=maybe\nLinger=no\n',
            'A=1\r\nLinger=no\r\n', 'Linger=no\rx', 'Linger=yes\u2028', 'x\u2029Linger=no', '\u2028Linger=yes\u2029', 'Linger=yes\u0085', 'Linger=no\u00a0', 'Linger=yes\n\nLinger=no', 'Linger=\n', 'Linger=yesx', 'xLinger=no',
            'Linger=no\x00', 'Linger=yes\u2028x\nLinger=no']
    enabled = ['', 'enabled\n', 'disabled\n', 'enabled', '  enabled  \n', '\n', 'static\n', '\u00a0enabled\u3000', 'unknown', ' \t\n', 'not-found\n', 'e\u00e9\n', 'a b \n', '\ufeffenabled\ufeff', '\u200benabled']
    restarts = ['', '0\n', '12\n', '  7  ', '-3', '+5', '+', '-', '5x', 'x5', '0x10', '1e3', '007', '1.5', '9007199254740991', '123456789012345', '- 5', '+ 5', '\u00a05', '5\u00a0', '\u30005', '--5', '5-3', '٣', '٣4', '1 2', '\n\n8\n', 'NaN', 'Infinity', '0000000000000000000000000000005']
    users = ['u', 'alice', 'a b', 'é한', 'x"y', '']
    for lc in [0, 1, -1]:
        for lo in outs:
            cs.append({'k': 'S', 'lcode': lc, 'lout': lo, 'eout': r.choice(enabled), 'aout': r.choice(enabled), 'rout': r.choice(restarts), 'user': r.choice(users)})
    for e in enabled:
        for a in enabled[:6]:
            cs.append({'k': 'S', 'lcode': 0, 'lout': 'Linger=no\n', 'eout': e, 'aout': a, 'rout': '1', 'user': 'u'})
    for x in restarts:
        cs.append({'k': 'S', 'lcode': 0, 'lout': 'Linger=yes\n', 'eout': 'enabled', 'aout': 'active', 'rout': x, 'user': 'u'})
    for _ in range(300):
        cs.append({'k': 'S', 'lcode': r.choice([0, 0, 1, -1]), 'lout': r.choice(outs) if r.random() < 0.5 else rand_text(r, 14, ['L', 'i', 'n', 'g', 'e', 'r', '=', 'y', 'e', 's', 'n', 'o', '\n', '\r', '\u2028']),
                   'eout': rand_text(r, r.choice([0, 3, 8]), ALPHA[:24]), 'aout': rand_text(r, r.choice([0, 3, 8]), ALPHA[:24]),
                   'rout': rand_text(r, r.choice([0, 3, 8]), ['1', '2', '9', '0', '-', '+', ' ', 'x', '\n', '\u00a0']), 'user': r.choice(users)})
    # describeSetupSteps
    d = '/data/lair'
    file_texts = {'none': None, 'same': 'ExecStart="/i" "host" "serve" "--data-dir=/data/lair"\n', 'other': 'ExecStart="/i" "--data-dir=/data/old"\n', 'nodir': 'ExecStart="/i" "host"\n', 'bad': 'ExecStart="/i" "--data-dir=/x\n', 'noexec': '[Service]\n'}
    for info in (False, True):
        for inst in ('none', 'same', 'other', 'null'):
            for sup in (False, True):
                for fk, ft in file_texts.items():
                    for res in 'sor':
                        for en in ('enabled\n', 'disabled\n', '', ' enabled'):
                            for lg in ('Linger=yes\n', 'Linger=no\n', 'zz'):
                                if r.random() > 0.35 and not (fk in ('same', 'none') and en == 'enabled\n'):
                                    continue
                                cs.append({'k': 'D', 'dir': d, 'info': info, 'inst': inst, 'sup': sup, 'file': ft, 'res': res, 'enabled': en, 'lcode': r.choice([0, 0, 1]), 'lout': lg})
    # installService
    ex = {'same': 'ExecStart="/i" "--data-dir=/raw/lair"\n', 'old': 'ExecStart="/i" "--data-dir=/data/old"\n', 'nodir': 'ExecStart="/i"\n', 'bad': 'ExecStart="/i" "--data-dir=/x\n', 'none': None}
    actives = ['active\n', 'activating\n', 'inactive\n', 'failed\n', ' active ', '', 'Active\n', 'active\nx', '\u00a0activating\u00a0', 'reloading\n']
    for _ in range(args.random + 800):
        fk = r.choice(list(ex))
        polls = []
        for _ in range(r.choice([1, 1, 2, 3, 4])):
            polls.append({'running': r.random() < 0.5, 'pid': r.choice([None, 100, 101, 7]), 'main': r.choice(['100\n', '101\n', '0\n', '', 'x', ' 7 ', '+100', '7 8\n'])})
        cs.append({'k': 'I', 'root': r.random() < 0.08, 'replace': r.random() < 0.5, 'no_start': r.random() < 0.3, 'installed': r.random() < 0.9, 'sup': r.random() < 0.9,
                   'live_running': r.random() < 0.3, 'live_service': r.choice([None, 'n', 'systemd', 'other', '']), 'file': ex[fk], 'res': r.choice('sor'),
                   'dir': r.choice([d, d, d, d, '/d\nx', '/d with space']), 'active': r.choice(actives), 'stop': r.choice([0, 0, 0, 1, -1, 5]),
                   'reload': r.choice([0, 0, 0, 1, -1]), 'enable': r.choice([0, 0, 0, 1, -1]), 'polls': polls})
    # one hit per refusal in order, and the gate grid
    for root in (False, True):
        for installed in (False, True):
            for sup in (False, True):
                for live in (None, 'systemd', 'x'):
                    for fk in ('none', 'same', 'old'):
                        for replace in (False, True):
                            for act in ('active\n', 'inactive\n'):
                                for ns in (False, True):
                                    cs.append({'k': 'I', 'root': root, 'replace': replace, 'no_start': ns, 'installed': installed, 'sup': sup, 'live_running': live is not None or sup, 'live_service': live,
                                               'file': ex[fk], 'res': 's', 'dir': d, 'active': act, 'stop': 0, 'reload': 0, 'enable': 0, 'polls': [{'running': True, 'pid': 100, 'main': '100\n'}]})
    # uninstallService and dispatch
    for sup in (False, True):
        for file in (False, True):
            for dc in (0, 1, -1):
                for rc in (0, 1, -1):
                    cs.append({'k': 'N', 'sup': sup, 'file': file, 'disable': dc, 'reload': rc})
    for pr in (False, True):
        for sub in [None, 'install', 'status', 'uninstall', '', 'Install', 'install ', 'help', 'x']:
            cs.append({'k': 'C', 'print': pr, 'sub': sub})
    return cs


def world_of(c):
    k = c['k']
    if k == 'S':
        return {'linger': {'code': None if c['lcode'] == -1 else c['lcode'], 'stdout': c['lout']}, 'enabled': {'code': 0, 'stdout': c['eout']}, 'active': {'code': 0, 'stdout': c['aout']},
                'restarts': {'code': 0, 'stdout': c['rout']}, 'user': c['user'], 'supported': True}
    if k == 'D':
        d = c['dir']
        info = {'root': '/inst'} if c['info'] else None
        inst = {'none': None, 'same': {'installDir': '/inst', 'currentTarget': 'v1', 'runningFolder': 'v1'}, 'other': {'installDir': '/inst', 'currentTarget': 'v2', 'runningFolder': 'v1'},
                'null': {'installDir': '/inst', 'currentTarget': None, 'runningFolder': 'v1'}}[c['inst']]
        res = {}
        text = c['file']
        if text is not None:
            m_ = re.search(r'--data-dir=([^"\s]*)', text)
            if m_:
                res[m_.group(1)] = {'s': d, 'o': '/elsewhere', 'r': None}[c['res']]
        return {'supported': c['sup'], 'info': info, 'install': inst, 'file': text, 'resolve': res,
                'enabled': {'code': 0, 'stdout': c['enabled']}, 'linger': {'code': c['lcode'], 'stdout': c['lout']}, 'user': 'u'}
    if k == 'I':
        d = c['dir']
        text = c['file']
        res = {}
        if text is not None:
            m_ = re.search(r'--data-dir=([^"\s]*)', text)
            if m_ and m_.group(1):
                res[m_.group(1)] = {'s': d, 'o': '/elsewhere', 'r': None}[c['res']]
        live = {'ok': True, 'running': True}
        ls = c['live_service']
        if ls == 'n':
            live['service'] = None
        elif ls is not None:
            live['service'] = ls
        if not c['live_running']:
            live = r_pick(c, [{'ok': True}, {'ok': False, 'running': True}, {'ok': False}])
        code = lambda x: None if x == -1 else x
        w = {'uid': 0 if c['root'] else 1000, 'info': {'root': '/inst'}, 'install': {'installDir': '/inst', 'currentTarget': 'v1', 'runningFolder': 'v1'} if c['installed'] else None,
             'supported': c['sup'], 'live': live, 'file': text, 'resolve': res, 'active': {'code': 0, 'stdout': c['active']},
             'stop': {'code': code(c['stop']), 'stdout': '', 'stderr': 'boom'}, 'reload': {'code': code(c['reload']), 'stdout': '', 'stderr': 'boom'},
             'enable': {'code': code(c['enable']), 'stdout': '', 'stderr': 'boom'}, 'polls': [{'resp': ({'ok': True, 'running': True, **({'pid': p['pid']} if p['pid'] is not None else {})} if p['running'] else {'ok': True}), 'main': p['main']} for p in c['polls']],
             'user': 'u'}
        return w
    if k == 'N':
        return {'supported': c['sup'], 'file': '[Service]\n' if c['file'] else None, 'disable': {'code': None if c['disable'] == -1 else c['disable'], 'stderr': 'x'},
                'reload': {'code': None if c['reload'] == -1 else c['reload'], 'stderr': 'x'}, 'user': 'u'}
    if k == 'C':
        return {'uid': 0, 'supported': False, 'info': None, 'install': None, 'user': 'u'}
    return None


def r_pick(c, options):
    return options[hash(json.dumps(c, sort_keys=True)) % len(options)] if False else options[sum(map(ord, json.dumps(c, sort_keys=True))) % len(options)]


def judge_case(c):
    k = c['k']
    out = {'k': k}
    for key in ('value', 'name', 'path', 'words', 'dir', 'text'):
        if key in c and k in ('E', 'V', 'P', 'R', 'U'):
            out[key] = c[key]
    if k == 'D':
        out['dir'] = c['dir']
    if k == 'I':
        out['flags'] = [['data-dir', c['dir']]] + ([['replace', True]] if c['replace'] else []) + ([['no-start', True]] if c['no_start'] else [])
    if k == 'C':
        out['print'] = c['print']
        out['sub'] = c['sub']
    w = world_of(c)
    if w is not None:
        out['world'] = w
    return out


def harness_line(c):
    k = c['k']
    if k == 'E':
        return f"E {hx(c['value'])}"
    if k == 'V':
        return f"V {hx(c['name'])} {hx(c['value'])}"
    if k == 'P':
        return f"P {hx(c['path'])}"
    if k == 'R':
        return ' '.join(['R', str(len(c['words'])), *map(hx, c['words']), hx(c['dir']), hx(c['path'])])
    if k == 'U':
        return f"U {hx(c['text'])}"
    if k == 'S':
        return f"S {c['lcode']} {hx(c['lout'])} {hx(c['eout'])} {hx(c['aout'])} {hx(c['rout'])} {hx(c['user'])}"
    if k == 'D':
        cur = {'none': None, 'same': 'v1', 'other': 'v2', 'null': None}[c['inst']]
        return ' '.join(['D', hx(c['dir']), b(c['info']), b(c['inst'] in ('same', 'other', 'null')), ox(cur), hx('v1'), b(c['sup']), b(c['file'] is not None), hx(c['file'] or ''),
                         c['res'], hx(c['enabled']), str(c['lcode']), hx(c['lout'])])
    if k == 'I':
        ls = c['live_service']
        polls = [t for p in c['polls'] for t in (b(p['running']), '-' if p['pid'] is None else str(p['pid']), hx(p['main']))]
        return ' '.join(['I', b(c['root']), b(c['replace']), b(c['no_start']), b(c['installed']), b(c['sup']), b(c['live_running']), '-' if ls in (None, 'n') else hx(ls),
                         b(c['file'] is not None), hx(c['file'] or ''), c['res'], hx(c['dir']), hx(c['active']), str(c['stop']), str(c['reload']), str(c['enable']), str(len(c['polls'])), *polls])
    if k == 'N':
        return f"N {b(c['sup'])} {b(c['file'])} {c['disable']} {c['reload']}"
    if k == 'C':
        return f"C {b(c['print'])} {ox(c['sub'])}"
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
    main.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', str(generated)).replace('@HAND@', str(HERE / 'hand/srvunit.rs')))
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
    'space_no_2029': ('|| c == 8232 || c == 8233 || c == 8239', '|| c == 8232 || c == 8239'),
    'space_no_nbsp': ('|| c == 32 || c == 160 || c == 5760', '|| c == 32 || c == 5760'),
    'space_no_bom': ('|| c == 12288 || c == 65279;\n}\n\n// ------------------------------------------------------------------ parseExecStart', '|| c == 12288;\n}\n\n// ------------------------------------------------------------------ parseExecStart'),
    'space_range_8202': ('(8192 <= c && c <= 8202)', '(8192 <= c && c <= 8201)'),
    'quote_sticky': ('in_quote = !in_quote;', 'in_quote = true;'),
    'escape_outside_quote': ('u == 92 && in_quote', 'u == 92'),
    'skip_percent_only': ('if u == 37 || u == 36 {\n            skip = u;', 'if u == 37 {\n            skip = u;'),
    'quoted_empty_word_lost': ('        in_word = true;\n        if u == 34 {', '        if u == 34 {'),
    'unterminated_ok': ('ok = !in_quote && !bad;', 'ok = !bad;'),
    'env_percent_plain': ('(c == 92 || c == 34 || c == 37) && is_char_boundary(v, i)', '(c == 92 || c == 34) && is_char_boundary(v, i)'),
    'env_name_unchecked': ('if has_control(name) || has_control(value) {', 'if has_control(value) {'),
    'path_relative_kept': ('if len(item) == 0 || item[0] != 47 || seen_has(acc.seen, item) {', 'if len(item) == 0 || seen_has(acc.seen, item) {'),
    'path_dedup_off': ('item[0] != 47 || seen_has(acc.seen, item) {', 'item[0] != 47 || false {'),
    'path_fallback_swapped': ('add_path(inout acc, "/usr/local/bin");\n  add_path(inout acc, "/usr/bin");', 'add_path(inout acc, "/usr/bin");\n  add_path(inout acc, "/usr/local/bin");'),
    'path_no_bin': ('  add_path(inout acc, "/bin");\n', ''),
    'render_timeout': ('TimeoutStopSec=180', 'TimeoutStopSec=181'),
    'render_serve': ('string_from("serve")', 'string_from("server")'),
    'render_data_dir_flag': ('"--data-dir=", inout bad', '"--data-dir ", inout bad'),
    'render_prevent_status': ('RestartPreventExitStatus=78', 'RestartPreventExitStatus=77'),
    'render_service_env': ('Environment=LAIR_SERVICE=systemd', 'Environment=LAIR_SERVICE=system'),
    'render_trailing_newline': ('WantedBy=default.target\\n"', 'WantedBy=default.target"'),
    'render_path_name': ('environment_line("PATH", path_value)', 'environment_line("Path", path_value)'),
    'unit_empty_line_lost': ('if i - start >= 10 && eq_range(text, start, "ExecStart=", 0, 10) {\n        return unit_line(subview(text, start, i));', 'if i - start >= 11 && eq_range(text, start, "ExecStart=", 0, 10) {\n        return unit_line(subview(text, start, i));'),
    'unit_last_line_empty': ('if len(text) - start >= 10 && eq_range(text, start, "ExecStart=", 0, 10) {\n    return unit_line(subview(text, start, len(text)));', 'if len(text) - start >= 11 && eq_range(text, start, "ExecStart=", 0, 10) {\n    return unit_line(subview(text, start, len(text)));'),
    'unit_data_dir_empty': ('if len(w) >= 11 && eq_range(w, 0, "--data-dir=", 0, 11) {', 'if len(w) > 11 && eq_range(w, 0, "--data-dir=", 0, 11) {'),
    'unit_not_first_dir': ('Some(d) => { return Some(move d); }', 'Some(d) => { if k > 0 { return Some(move d); } }'),
    'linger_cr_not_end': ('if b == 10 || b == 13 {\n      w = 1;', 'if b == 10 {\n      w = 1;'),
    'linger_no_2029': ('(stdout[i + 2] == 168 || stdout[i + 2] == 169)', '(stdout[i + 2] == 168)'),
    'linger_code_ignored': ('if code != 0 {\n    return Linger::Unknown;', 'if false {\n    return Linger::Unknown;'),
    'linger_no_length': ('if b - a == 9 && eq_range(text, a, "Linger=no"', 'if b - a == 8 && eq_range(text, a, "Linger=no"'),
    'linger_last_line': ('  return linger_line(stdout, start, len(stdout));', '  return Linger::Unknown;'),
    'restarts_plus_sign': ('(u == 43 || u == 45)', '(u == 45)'),
    'restarts_negative': ('negative = u == 45;', 'negative = false;'),
    'restarts_space_inside': ('if !started && js_space(u) {', 'if js_space(u) {'),
    'trimmed_empty_blank': ('if bad || len(out) == 0 {', 'if bad {'),
    'trimmed_inner_space': ('        out = push_s(move out, string_to_str(pending), inout bad);\n', ''),
    'linger_command_text': ('"sudo loginctl enable-linger "', '"sudo loginctl enable-linger"'),
    'steps_current_ignored': ('else if !option_is(install.current, install.running) {', 'else if false {'),
    'steps_enabled_text': ('!str_same(svc.enabled, "enabled")', '!str_same(svc.enabled, "enable")'),
    'steps_pointed_ignored': ('else if !option_is(svc.pointed, data_dir) {', 'else if false {'),
    'steps_linger_unknown_todo': ('state: StepState::Unknown, why: StepWhy::LingerUnknown', 'state: StepState::Todo, why: StepWhy::LingerUnknown'),
    'steps_no_systemd_continues': ('why: StepWhy::NoSystemd });\n    return move rows;', 'why: StepWhy::NoSystemd });'),
    'plan_root_first': ('if root {\n    return plan_stop(InstallStop::Root);', 'if false {\n    return plan_stop(InstallStop::Root);'),
    'plan_live_systemd_ok': ('live_running && !option_is(live_service, "systemd")', 'live_running'),
    'plan_replaced_same': ('let replaced: bool = present && !same_folder;', 'let replaced: bool = !same_folder;'),
    'plan_activating_ignored': ('str_same(t, "active") || str_same(t, "activating")', 'str_same(t, "active")'),
    'plan_no_start_ignored': ('if no_start {\n        return plan_stop(InstallStop::NoStartWhileActive);', 'if false {\n        return plan_stop(InstallStop::NoStartWhileActive);'),
    'plan_replace_flag': ('    if !replace {\n      return plan_stop(InstallStop::OtherUnit);', '    if false {\n      return plan_stop(InstallStop::OtherUnit);'),
    'steps_stop_old_unchecked': ('if stop_old && stop_code != 0 {', 'if stop_code != 0 {'),
    'steps_enable_first': ('  if reload_code != 0 {\n    return InstallStep::ReloadFailed;\n  }\n  if enable_code != 0 {\n    return InstallStep::EnableFailed;\n  }', '  if enable_code != 0 {\n    return InstallStep::EnableFailed;\n  }\n  if reload_code != 0 {\n    return InstallStep::ReloadFailed;\n  }'),
    'confirm_running_ignored': ('Some(m) => { return running && p == m; }', 'Some(m) => { return p == m; }'),
    'confirm_missing_main': ('None => { return false; }\n      }\n    }\n    None => { return false; }', 'None => { return running; }\n      }\n    }\n    None => { return false; }'),
    'uninstall_no_unit_ignored': ('if !present {\n    return UninstallPlan::NoUnit;', 'if false {\n    return UninstallPlan::NoUnit;'),
    'uninstall_disable_first': ('  if disable_code != 0 {\n    return UninstallPlan::DisableFailed;\n  }\n  if reload_code != 0 {\n    return UninstallPlan::ReloadFailed;\n  }', '  if reload_code != 0 {\n    return UninstallPlan::ReloadFailed;\n  }\n  if disable_code != 0 {\n    return UninstallPlan::DisableFailed;\n  }'),
    'sub_print_last': ('if print {\n    return Sub::Print;', 'if false {\n    return Sub::Print;'),
    'sub_status_name': ('option_is(sub, "status")', 'option_is(sub, "state")'),
    'sub_uninstall_name': ('option_is(sub, "uninstall")', 'option_is(sub, "uninstal")'),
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
            if vis and name not in ('has_control', 'push_escaped', 'serialize_exec_start'):    # textout's pieces: Pruv keeps them private (README)
                fns.append((name, re.findall(r'(?:^|,)\s*(?:(?:mut|take|inout) )?(\w+)\s*:', params)))
        types = []
        for kind, name, body in re.findall(r'^pub (enum|struct) (\w+)\s*\{([^}]*)}', src, re.M):
            types.append((kind, name, re.findall(r'(\w+)\s*:', body) if kind == 'struct' else re.findall(r'(\w+)\s*(?:\([^)]*\))?\s*(?:,|$)', body.strip())))
        return fns, sorted(types)
    h, p = shapes('hand/srvunit.rs'), shapes('root.pruv')
    print(f'structure: {len(p[0])} entries, {len(p[1])} types; entry shape/order diff = {int(h != p)}')
    if h != p:
        for a, b2 in zip(h[0] + h[1], p[0] + p[1]):
            if a != b2:
                print('  hand', a, '\n  pruv', b2)
                break
    return h != p


# ---------------------------------------------------------------- perf (smoke)
def perf_cells():
    cells = [('parse_M', 'QP 2000', 100), ('parse_L', 'QP 20000', 10), ('render_M', 'QR 200', 1000), ('path_M', 'QV 2000', 40),
             ('unit_M', 'QU 2000', 300), ('steps_tiny', 'QS', 200000), ('plan_tiny', 'QI', 200000)]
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
    sys.exit(main())
