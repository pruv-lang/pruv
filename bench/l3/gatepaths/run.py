#!/usr/bin/env python3
"""LMAP-UP / LMAP-YR runner: generated cases (boundaries + random) judged by Node on the exact Lair lines of src/host/request-gate.ts at
dc75b4738 (LMAP-O form, see assemble.py), hand Rust and Pruv compared on rs/rust and rs/llvm; mutants of root.pruv; the fn
structure against hand; smoke perf cells (time, allocations, peak heap) against hand.
usage: run.py [--only cases|mutants|structure|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import argparse, json, os, random, re, shutil, statistics, subprocess, sys
from pathlib import Path

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
WORK = HERE / 'work'
sys.path.insert(0, str(ROOT / 'tests'))
sys.path.insert(0, str(HERE))
from llvm_lto import bench_link_args
import assemble

LAIR = os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair'))
COMMIT = 'dc75b4738'

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'structure', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=3000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--lair-copy', help='a folder holding the Lair files of assemble.FILES at the pinned commit (lanes without the Lair repo)')
args = ap.parse_args()
WORK.mkdir(exist_ok=True)


# ---------------------------------------------------------------- the Lair copy and the judge pieces
def lair_copy():
    dst = WORK / 'lair'
    shutil.rmtree(dst, ignore_errors=True)
    if args.lair_copy:
        shutil.copytree(Path(args.lair_copy).resolve(), dst)
    else:
        assemble.fetch(LAIR, COMMIT, dst)
    return dst


def check_cuts(lair):
    """LMAP-O form: every piece the judge runs is a run of consecutive lines of the Lair file."""
    gate, pieces, count = assemble.build(lair)
    src = (lair / assemble.GATE).read_text().split('\n')
    for piece in pieces:
        assert any(src[i:i + len(piece)] == piece for i in range(len(src))), f'judge piece is not a run of Lair lines: {piece[0]}'
    return len(pieces), count


def tables(lair):
    p = subprocess.run(['node', '--no-warnings', str(HERE / 'judge.mjs'), str(lair), '--tables'], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    t = json.loads(p.stdout)
    assert len(t['viewKinds']) == 70 and len(t['policyKinds']) == 309 and 'recovery-read' in t['viewKinds'], (len(t['viewKinds']), len(t['policyKinds']))
    return t


# ---------------------------------------------------------------- cases
EXTRA_CH = ['', 'lair:', 'lair:unknown', 'remote:unknown', 'toString', 'constructor', 'hasOwnProperty', '__proto__', 'valueOf', 'lair:request ', 'Lair:request',
            'lair:REQUEST', 'internal:unknown', 'lair:remote-enable ', '가나다']
WORDS = ['status', 'set', 'list', 'counts', 'open', 'pull', 'presence', 'close', 'push', 'save', 'read-github', 'skills-list', 'replace', 'scripts', 'exists',
         'check-ignored', 'preview', 'apply', 'create', 'trash', 'read', 'get', 'search', 'tree', 'locate', 'find', 'quick', 'update', 'check', 'refresh', '', 'x', 'List', 'LIST',
         'listing', 'readme', 'getx', 'xget', ' list', 'list ', '가나다', 'status ', 'Status', 'sets', 'quickly', 'opened', 'tree-x', 'finder', 'statuses', 'previews',
         'recovery-read', 'recovery-read ', 'Recovery-read', 'recovery-rea']


def gen_requests(r, t, extra=()):
    kinds = list(WORDS) + t['viewKinds'] + t['readMark'] + t['policyKinds'] + t['hostAdmin'] + t['comment'] + t['coedit'] + t['browser'] + list(extra)
    out = [None, {}, {'kind': ''}, {'kind': 'skills-list', 'refresh': True}, {'kind': 'skills-list', 'refresh': False}, {'kind': 'skills-list', 'refresh': 'true'},
           {'kind': 'skills-list'}, {'kind': 'read-github', 'seen': True}, {'kind': 'read-github', 'seen': 'true'}, {'kind': 'read-github', 'seen': 1},
           {'kind': 'read-github', 'seen': False}, {'kind': 'read-github', 'seen': '1'}, {'kind': 'read-github'}, {'kind': 'replace', 'mode': 'preview'},
           {'kind': 'replace', 'mode': 'apply'}, {'kind': 'replace'}, {'action': 'status'}, {'action': 'check'}, {'action': 'x'}, {'action': ''},
           {'preventSleep': True}, {'preventSleep': False}, {'preventSleep': None}, {'preventSleep': 0}, {'kind': 'status', 'preventSleep': True}]
    for a in t['browser']:
        out.append({'action': a})
    for k in kinds:
        out.append({'kind': k})
        out.append({'action': k})
    return out


def gen_group_cases(r, t, out):
    for s in t['viewKinds'] + t['readMark'] + t['policyKinds'] + WORDS + ['', 'view', 'change', 'toString', '__proto__']:
        for v in (s, s + 'x', s[:-1], s.upper(), ' ' + s):
            out.append({'k': 'K', 's': v})
    for kind in WORDS + t['hostAdmin'] + t['comment'] + t['coedit']:
        for mode in (None, 'preview', 'apply', 'Preview', ''):
            out.append({'k': 'R', 'kind': kind, 'mode': mode})
    for pre in ['list', 'read', 'get', 'search', 'tree', 'locate', 'find', 'status', 'preview', 'quick', 'open', 'scripts', 'exists', 'check-ignored', 'replace']:
        for suf in ['', 'x', '-x', 'ing', ' ', 'Z', '가']:
            for mode in (None, 'preview', 'apply'):
                out.append({'k': 'R', 'kind': pre + suf, 'mode': mode})
                out.append({'k': 'R', 'kind': suf + pre, 'mode': mode})
    chans = list(dict.fromkeys(t['channels'] + t['grades'] + t['onlyIf'] + EXTRA_CH))
    reqs = gen_requests(r, t)
    for ch in chans:
        out.append({'k': 'I', 'channel': ch})
        for req in (None, {}, {'kind': 'list'}, {'kind': 'status'}, {'kind': 'set'}, {'action': 'status'}):
            out.append({'k': 'L', 'channel': ch, 'req': req})
    fn_rows = ['lair:request', 'lair:common-rules', 'lair:memory', 'lair:common-memory', 'lair:project-rules', 'lair:project-files', 'lair:comments', 'lair:coedit',
               'lair:changes', 'remote:speech', 'remote:host-admin', 'remote:screen-settings', 'remote:update', 'remote:browser']
    for ch in fn_rows:
        for req in reqs:
            out.append({'k': 'L', 'channel': ch, 'req': req})
    for _ in range(args.random):
        out.append({'k': 'L', 'channel': r.choice(chans + fn_rows), 'req': r.choice(reqs)})
    # the verdict: every channel against every origin combination
    for ch in chans:
        for bits in range(32):
            out.append({'k': 'V', 'remote': bool(bits & 1), 'part': bool(bits & 2), 'full': bool(bits & 4), 'phone': bool(bits & 8), 'web': bool(bits & 16),
                        'channel': ch, 'req': {'kind': 'list'} if ch in fn_rows else None})
    for ch in fn_rows + ['lair:remote-host-options']:
        for req in r.sample(reqs, 30) + [{'preventSleep': True}, {'kind': 'skills-list', 'refresh': True}]:
            for full in (False, True):
                out.append({'k': 'V', 'remote': True, 'part': False, 'full': full, 'phone': False, 'web': False, 'channel': ch, 'req': req})
    for ch in t['onlyIf']:
        for req in (None, {}, {'preventSleep': True}, {'preventSleep': None}):
            for phone in (False, True):
                for web in (False, True):
                    out.append({'k': 'V', 'remote': True, 'part': False, 'full': True, 'phone': phone, 'web': web, 'channel': ch, 'req': req})
    for full in (False, True):
        for part in (False, True):
            out.append({'k': 'O', 'full': full, 'part': part})
    names = []
    for n, key in enumerate(['RUN_KINDS', 'RUN_PROVIDERS', 'SESSION_READS', 'FILE_TARGET_CHANNELS', 'PROJECT_VIEW_ACTIONS', 'PROJECT_EDIT_ACTIONS', 'COLLAB_CHANNELS']):
        for s in t['sets'][key] + chans[:40] + WORDS + ['anthropic', 'openai', 'OpenAI', 'google', 'send ', 'toString']:
            out.append({'k': 'S', 'n': n, 's': s})
            if s:
                out.append({'k': 'S', 'n': n, 's': s + 'x'})
                out.append({'k': 'S', 'n': n, 's': s[:-1]})


PATHISH = ['path', 'abs', 'real', 'root', 'folder', 'dir', 'file', 'files', 'existing', 'from', 'to', 'text', 'after', 'lineText', 'replacement', 'query', 'include',
           'exclude', 'name', 'title', 'message', 'content', 'id', 'kind', 'x']
AFFIX = ['', 'Path', 'x', 'X', '_', '-', '1', 'get', 'target', 'My', '가', '😀', 'ſ', '\u212a', ' ']


def gen_key_cases(r, t, out):
    keys = set(PATHISH + t['contentKeys'])
    for a in PATHISH:
        for p in AFFIX:
            for q in AFFIX:
                keys.add(p + a + q)
                keys.add(p + a.upper() + q)
                keys.add(p + a.capitalize() + q)
    keys |= {'', 'filesx', 'xfiles', 'FILES', 'Files', 'file', 'files s', 'tO', 'To', 'TO', 'toX', 'xto', 'frOm', 'EXISTING', 'existingFile', 'abspath', 'realpath', 'ROOT',
             'Dir', 'folders', 'projectRoot', 'rootPath', 'filepath', 'file_path', 'files\n', 'to\n', 'files\u2028', 'toString', 'constructor'}
    for k in sorted(keys):
        out.append({'k': 'Y', 's': k})
    for _ in range(args.random):
        out.append({'k': 'Y', 's': ''.join(r.choice(['p', 'a', 't', 'h', 'ab', 'real', 'root', 'folder', 'dir', 'file', 's', 'from', 'to', 'existing', 'A', 'ROOT', 'x', '가', '😀', '_', ' '])
                                          for _ in range(r.randint(0, 5)))})


UUID = ['11111111-2222-3333-4444-555555555555', 'aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee', 'id', '', '가-나', 'x/y']
PATHS = ['/a/b', '/a/b/', '/a/b//', '/a/b\\', '/a\\b', '/a/b/c', '/a/b2', '/a/B', '/a', '/', '//', '', '.', '/a/./b', 'C:\\a\\b', 'C:\\a\\b\\', 'C:/a/b', 'c:\\a\\b',
         '\\\\srv\\share\\x', '/데이터/폴더', '/데이터/폴더/', '/😀/x', '/😀', '/é', '/e\u0301', 'a/b', 'a', 'x/', '/private/a/b', '/private/a/b/', '/Users/x/proj', '/Users/x/proj/sub',
         '/work/alpha', '/work/alpha/', '/a b/c d', '/a/b ', ' /a/b', '/a/b/..', '/a/b/.', '/////', '/a//b', '/a/b/\\']


def project_sets(r):
    sets = [[], [{'id': UUID[0], 'path': '/a/b', 'real': '/a/b'}]]
    for _ in range(20):
        n = r.choice([1, 1, 2, 2, 3, 4])
        ps = []
        for i in range(n):
            p = r.choice(PATHS)
            ps.append({'id': r.choice(UUID[:2] + ['p%d' % i]), 'path': p, 'real': p if r.random() < 0.4 else r.choice(PATHS)})
        sets.append(ps)
    sets.append([{'id': 'p1', 'path': '/a/b', 'real': '/private/a/b'}, {'id': 'p2', 'path': '/a/b/c', 'real': '/a/b/c'}, {'id': 'p3', 'path': '/a/bb', 'real': '/a/bb/'}])
    sets.append([{'id': 'p1', 'path': '/a/😀', 'real': '/a/가나다라'}, {'id': 'p2', 'path': '/a/가나다라마', 'real': '/a/😀😀'}])
    sets.append([{'id': 'p1', 'path': 'C:\\w\\p', 'real': 'C:\\w\\p'}, {'id': 'p2', 'path': '/w/p', 'real': '/w/p'}])
    sets.append([{'id': 'p1', 'path': 'C:\\w/p', 'real': 'C:\\w/p'}])
    sets.append([{'id': 'p1', 'path': '/a\\b', 'real': '/a\\b\\'}, {'id': 'p2', 'path': '\\\\srv\\x\\', 'real': '\\\\srv\\x'}])
    sets.append([{'id': 'p1', 'path': '😀😀😀', 'real': '😀😀😀'}, {'id': 'p2', 'path': '😀가가가', 'real': '😀가가가'}])
    sets.append([{'id': 'p1', 'path': 'ab', 'real': 'ab'}, {'id': 'p2', 'path': 'bc', 'real': 'bcd'}, {'id': 'p3', 'path': 'cd', 'real': 'cd'}])
    return sets


def texts_for(r, ps):
    roots = [x for p in ps for x in (p['path'], p['real'])]
    base = ['', '/', '/a', '/a/b', '/a/b/c', '/shared/x/y', '/shared/', '/etc/passwd', 'relative/x', 'C:\\z', 'C:/z', '\\\\h\\s', 'plain text', '가나다', '😀', '/a/b\\c',
            '/a/b/c\\d/e', '/a/b\\', '/a/b/', '/a/bc', '/a/b\\😀\\가']
    out = list(base)
    for rt in roots:
        stripped = re.sub(r'[\\/]+$', '', rt)
        for suf in ['', '/', '\\', '/x', '\\x', '/x/y', '\\x\\y', 'x', '/x\\y/z', '/가/😀', '\\가\\😀', '/', '//x']:
            out.append(rt + suf)
            out.append(stripped + suf)
        out.append('see ' + rt + ' and ' + stripped + '/f and ' + rt + rt)
        out.append('가' + stripped + '😀' + stripped + '/x')
    for a in roots:
        for b in roots:
            for k in range(1, len(b)):
                if a and a.endswith(b[:k]):
                    out.append(a + b[k:])
    for _ in range(6):
        v = [r.choice(roots + ['/z', '가', '😀', ' ', '/', '\\', 'x']) for _ in range(r.randint(1, 5))] if roots else ['x']
        out.append(''.join(v))
    return out


def gen_path_cases(r, t, out):
    for i in UUID:
        for p in PATHS:
            out.append({'k': 'U', 'id': i, 'path': p})
    keys = ['', 'path', 'absPath', 'root', 'message', 'text', 'query', 'title', 'dir', 'to', 'from', 'files', 'name', 'lineText', 'x', '가', 'realPath', 'existing', 'include']
    for ps in project_sets(r):
        out.append({'k': 'Z', 'projs': ps})
        for text in texts_for(r, ps):
            for key in r.sample(keys, 2) + ['', 'path', 'message']:
                out.append({'k': 'H', 'text': text, 'key': key, 'projs': ps})
                out.append({'k': 'E', 'text': text, 'key': key, 'projs': ps})
        for p in ps:
            virt = '/shared/%s/%s' % (p['id'], (re.split(r'[\\/]+', p['path'])[-1:] or [''])[0] or 'project')
            for suf in ['', '/', '/x', '/x/y', 'x', '\\x', '//x', '/가/😀']:
                for key in ['', 'path', 'dir', 'message', 'text']:
                    out.append({'k': 'E', 'text': virt + suf, 'key': key, 'projs': ps})
                    out.append({'k': 'H', 'text': virt + suf, 'key': key, 'projs': ps})
    for s in [None, '', '.', './', '/', '//', '..', 'a', './a', '././.', '\\', '.\\.', ' ', '. ', '.. ', '.a', 'a.', './/./', '/.', '/./.', '가', '😀', '\\.', '.\\', '..\\', '/..']:
        out.append({'k': 'P', 's': s})
    for _ in range(300):
        out.append({'k': 'P', 's': ''.join(r.choice(['.', '/', '\\', 'a', '..', ' ']) for _ in range(r.randint(0, 8)))})
    titles = [None, '', ' ', 't', 'hello', '  hello  ', '가나다', '😀', '😀😀😀', 'a😀b', '\u00a0x\u00a0', '\ufeffx', '\u2028x\u2029', '\t\nx\r', 'é', 'e\u0301', 'x' * 100, '가' * 100, '😀' * 50,
              '\u3000가\u3000', '   \n  ', '\u180ex', '\u200bx', 'a b c', 'ab😀', 'a😀', '😀a']
    for title in titles:
        for mx in [0, 1, 2, 3, 4, 5, 6, 7, 8, 10, 40, 80, 100, 200]:
            out.append({'k': 'T', 'title': title, 'max': mx})
    for _ in range(300):
        out.append({'k': 'T', 'title': ''.join(r.choice(['a', '가', '😀', ' ', '\u00a0', 'é', '\n', 'xy']) for _ in range(r.randint(0, 12))), 'max': r.randint(0, 20)})


def gen_admin_cases(t, out):
    for a in t['hostAdmin'] + WORDS + ['', 'toString', '__proto__', 'constructor', 'hasOwnProperty']:
        for v in dict.fromkeys((a, a + 'x', a + ' ', ' ' + a, a[:-1], a.upper(), a.capitalize())):
            out.append({'k': 'A', 's': v})


# LMAPWXWY-T1: inputs the random generators rarely make. Lone surrogates are host-side (the harness text is UTF-8).
ODD = [chr(c) for c in range(32)] + ['"', '\\', '\u2028', '\u2029', '\ufeff']


def gen_fixed_cases(t, out):
    def odd(s):
        return [s + c for c in ODD] + [c + s for c in ODD]
    base_path = '/a/b'
    projs = [{'id': 'p1', 'path': base_path, 'real': base_path}]
    for k in ['', 'list', 'recovery-read', 'mark-seen', 'set'] + ODD:
        for v in [k] + (odd(k) if k not in ODD else []):
            out.append({'k': 'K', 's': v})
            out.append({'k': 'R', 'kind': v, 'mode': None})
            out.append({'k': 'L', 'channel': 'lair:request', 'req': {'kind': v}})
            out.append({'k': 'V', 'remote': True, 'part': False, 'full': False, 'phone': False, 'web': False, 'channel': 'lair:request', 'req': {'kind': v}})
    for ch in ['', 'lair:request', 'lair:notes-list', 'lair:remote-enable', 'remote:host-admin']:
        for v in [ch] + odd(ch):
            out.append({'k': 'I', 'channel': v})
            out.append({'k': 'L', 'channel': v, 'req': {'kind': 'list'}})
            out.append({'k': 'V', 'remote': True, 'part': False, 'full': True, 'phone': False, 'web': False, 'channel': v, 'req': None})
    for a in [''] + t['hostAdmin']:
        for v in [a] + odd(a):
            out.append({'k': 'A', 's': v})
            out.append({'k': 'L', 'channel': 'remote:host-admin', 'req': {'kind': v}})
    for key in ['', 'path', 'files', 'to', 'text']:
        for v in [key] + odd(key):
            out.append({'k': 'Y', 's': v})
            out.append({'k': 'H', 'text': base_path + '/x', 'key': v, 'projs': projs})
    for v in [''] + odd(base_path):
        ps = [{'id': 'p1', 'path': v, 'real': v}]
        out.append({'k': 'U', 'id': 'p1', 'path': v})
        out.append({'k': 'Z', 'projs': ps})
        out.append({'k': 'H', 'text': v + '/x ' + base_path, 'key': 'message', 'projs': ps})
        out.append({'k': 'E', 'text': '/shared/p1/b/x', 'key': 'path', 'projs': ps})
        out.append({'k': 'P', 's': v})
        out.append({'k': 'T', 'title': v, 'max': 4})
    for c in ODD:
        out.append({'k': 'P', 's': c})
        out.append({'k': 'T', 'title': c + 'ab' + c, 'max': 10})
    out.append({'k': 'Z', 'projs': []})
    out.append({'k': 'H', 'text': base_path, 'key': '', 'projs': []})
    out.append({'k': 'E', 'text': '/shared/p1/b', 'key': '', 'projs': []})


def gen_cases(lair):
    r = random.Random(args.seed)
    t = tables(lair)
    out = []
    gen_group_cases(r, t, out)
    gen_key_cases(r, t, out)
    gen_path_cases(r, t, out)
    gen_admin_cases(t, out)
    before = len(out)
    gen_fixed_cases(t, out)
    print(f'cases: {len(out) - before} fixed (LMAPWXWY-T1) after {before} generated')
    return out


# ---------------------------------------------------------------- judging
def run_node(lair, cases):
    (WORK / 'cases.json').write_text(json.dumps(cases))
    p = subprocess.run(['node', '--no-warnings', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.json')], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    return [x.split('\t') for x in p.stdout.split('\n')[:-1]], p.stderr.strip()


def judged_cases():
    lair = lair_copy()
    pieces, lines = check_cuts(lair)
    print(f'judge: {pieces} pieces, {lines} lines, each a run of lines of the Lair copy at {COMMIT}')
    cases = gen_cases(lair)
    rows, note = run_node(lair, cases)
    assert len(rows) == len(cases), (len(rows), len(cases))
    (WORK / 'cases.txt').write_text('\n'.join(x[1] for x in rows) + '\n')
    expect = [x[0] for x in rows]
    kinds = {}
    for case in cases:
        kinds[case['k']] = kinds.get(case['k'], 0) + 1
    print(f'judge: {len(cases)} cases by kind {dict(sorted(kinds.items()))}' + (f' ({note})' if note else ''))
    return cases, expect


# ---------------------------------------------------------------- build / run
def command(a, **kw):
    return subprocess.run(a, text=True, capture_output=True, timeout=900, **kw)


def checked(a, **kw):
    p = command(a, **kw)
    if p.returncode:
        raise RuntimeError(f'{a[0]} failed ({p.returncode})\n{p.stdout[-3000:]}\n{p.stderr[-3000:]}')
    return p.stdout


def build(backend, tag, source=None):
    """-> (exe, None) or (None, compile error json)"""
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
        p = command(a + ['--emit', 'll', '-o', str(ll), '--rust-bindings', str(generated)])
        if p.returncode:
            return None, (p.stdout or p.stderr)[-1500:]
        clang = os.environ.get('CLANG', shutil.which('clang') or 'clang')
        extra = ['--cfg', 'llvm', *bench_link_args(clang, ll, ROOT / 'pruvc/runtime.c', rustc=rustc)]
    else:
        p = command(a + ['--emit', 'rs', '-o', str(generated)])
        if p.returncode:
            return None, (p.stdout or p.stderr)[-1500:]
    main = out / 'main.rs'
    main.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', str(generated)).replace('@HAND@', str(HERE / 'hand')))
    exe = out / 'runner'
    checked([rustc, '-O', '--edition', '2021', str(main), '-o', str(exe), *extra])
    return exe, None


def build_backend(backend):
    return build(backend, f'rs_{backend}')


def compare(exe, expect, lanes=('hand', 'pruv')):
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=900)
    if p.returncode:
        return None, p.stderr[-500:]
    got = p.stdout.splitlines()
    if len(got) != len(expect):
        return None, f'{len(got)} answers for {len(expect)} cases'
    diffs = []
    for i, (e, line) in enumerate(zip(expect, got)):
        h, s = line.split('\t')
        for lane, ans in (('hand', h), ('pruv', s)):
            if lane in lanes and ans != e:
                diffs.append((lane, i, e, ans))
    return diffs, None


def run_cases(cases, expect):
    failed = False
    for backend in ('rust', 'llvm'):
        exe, err = build_backend(backend)
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        diffs, err = compare(exe, expect)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        by = {}
        for d in diffs:
            by[d[0]] = by.get(d[0], 0) + 1
        print(f'rs/{backend}: {len(cases)} cases, {len(diffs)} unexplained differences {by} (hand and Pruv judged against spec)')
        for d in diffs[:12]:
            print('  DIFF', d[0], d[1], 'want', d[2][:100], 'got', d[3][:100], json.dumps(cases[d[1]], ensure_ascii=False)[:260])
        failed |= bool(diffs)
    return failed



# ---------------------------------------------------------------- mutants (string edits of root.pruv)
MUTANTS = [
    ('path_key_file_unanchored', [('(i + 4 == n && has_at(key, i, "file"))', 'has_at(key, i, "file")', 1)]),
    ('path_key_to_unanchored', [('hit = i + 2 == n && has_at(key, i, "to");', 'hit = has_at(key, i, "to");', 1)]),
    ('path_key_files_unanchored', [('(i + 5 == n && has_at(key, i, "files"))', 'has_at(key, i, "files")', 1)]),
    ('path_key_no_fold', [('let c: u8 = lower(key[i]);', 'let c: u8 = key[i];', 1)]),
    ('lower_upper_edge', [('if c >= 65 && c <= 90 {\n    return c + 32;', 'if c >= 66 && c <= 90 {\n    return c + 32;', 1)]),
    ('content_key_no_query', [('|| same(key, "query")', '', 1)]),
    ('strip_end_slash_only', [('while e > 0 && is_sep(s[e - 1])', 'while e > 0 && s[e - 1] == 47', 1)]),
    ('virtual_root_fallback', [('out = push_range(move out, "project", 0, 7);', 'out = push_range(move out, "proj", 0, 4);', 1)]),
    ('virtual_root_segment_slash_only', [('while s > 0 && !is_sep(path[s - 1])', 'while s > 0 && path[s - 1] != 47', 1)]),
    ('units_astral_one', [('if b >= 240 {\n        n = n + 1;', 'if b >= 250 {\n        n = n + 1;', 1)]),
    ('longer_first_reversed', [('return i64(units(b.root)) - i64(units(a.root));', 'return i64(units(a.root)) - i64(units(b.root));', 1)]),
    ('longer_first_bytes', [('return i64(units(b.root)) - i64(units(a.root));', 'return i64(len(b.root)) - i64(len(a.root));', 1)]),
    ('hide_roots_no_dedupe', [('if !same(p.path, p.real_path) {', 'if true {', 1)]),
    ('hide_start_slash_only', [('is_sep(text[rl]) {', 'text[rl] == 47 {', 1)]),
    ('hide_keep_backslash', [('if t[i] == 92 {\n      o = push_range(move o, t, start, i);\n      o = push_range(move o, "/", 0, 1);', 'if t[i] == 92 {\n      o = push_range(move o, t, start, i);\n      o = push_range(move o, "\\\\", 0, 1);', 1)]),
    ('hide_no_shared_guard', [('&& !starts(text, "/shared/")', '', 1)]),
    ('hide_text_branch_any_key', [('if len(key) > 0 && !pk {', 'if !pk {', 1)]),
    ('hide_empty_root_allowed', [('if len(r.root) > 0 && contains_at_all(out, r.root)', 'if contains_at_all(out, r.root)', 1)]),
    ('replace_step_one', [('      out = push_range(move out, virt, 0, len(virt));\n      i = i + rl;', '      out = push_range(move out, virt, 0, len(virt));\n      i = i + 1;', 1)]),
    ('absolute_drive_backslash_only', [('(s[2] == 92 || s[2] == 47)', '(s[2] == 92)', 1)]),
    ('absolute_unc_one', [('return n >= 2 && s[0] == 92 && s[1] == 92;', 'return n >= 1 && s[0] == 92;', 1)]),
    ('reveal_sep_back_only', [('if has_back && !has_fwd {', 'if has_back {', 1)]),
    ('reveal_slice_off_by_one', [('out = push_range(move out, text, vl + 1, len(text));', 'out = push_range(move out, text, vl, len(text));', 1)]),
    ('project_root_dot_two', [('if j - i != 1 || p[i] != 46 {', 'if j - i > 2 || p[i] != 46 {', 1)]),
    ('clip_edge_ge', [('if u + w > max {', 'if u + w >= max {', 1)]),
    ('clip_astral_one_unit', [('    if c >= 240 {\n      w = 2;', '    if c >= 250 {\n      w = 2;', 1)]),
    ('outside_and', [('return !full || participant;', 'return !full && participant;', 1)]),
    ('remote_only_speech_and', [('return !(phone || web_trusted);', 'return !(phone && web_trusted);', 1)]),
    ('verdict_view_only_inverted', [('if !full && g != Group::View {', 'if !full && g == Group::View {', 1)]),
    ('comments_view_counts_dropped', [('kind_is(a, "list") || kind_is(a, "counts")', 'kind_is(a, "list")', 1)]),
    ('read_action_open_dropped', [('|| starts(kind, "quick") || starts(kind, "open") {', '|| starts(kind, "quick") {', 1)]),
    ('read_action_replace_ignores_preview', [('if same(kind, "replace") && preview {', 'if same(kind, "replace") {', 1)]),
    ('view_table_key_dropped', [('"lair:notes-list", "lair:note-read", ', '"lair:notes-lisx", "lair:note-read", ', 1)]),
    ('run_kind_dropped', [('|| same(kind, "participant-key")', '', 1)]),
    ('view_table_recovery_read_dropped', [('"recovery-read", ', '"recovery-reaX", ', 1)]),
    ('admin_cli_status_change', [('true, false, true,\n    true, false', 'true, true, true,\n    true, false', 1)]),
    ('admin_non_key_some', [('    i = i + 1;\n  }\n  return None;\n}\n\n// ---------------------------------------------------------------- readAction', '    i = i + 1;\n  }\n  return Some(Access::View);\n}\n\n// ---------------------------------------------------------------- readAction', 1)]),
]


def run_mutants(cases, expect):
    src = (HERE / 'root.pruv').read_text()
    results = []
    for name, edits in MUTANTS:
        m = src
        for old, new, count in edits:
            assert m.count(old) == count, (name, old, m.count(old))
            m = m.replace(old, new)
        exe, err = build('rust', f'mut_{name}', m)
        if err:
            mm = re.search(r'"code": ?"(\w+)"', err)
            code = mm.group(1) if mm else err.strip()[:60]
            status = f'rejected ({code})'
        else:
            res, rerr = compare(exe, expect, lanes=('pruv',))
            status = 'detected (runner failed)' if rerr else f'detected ({len(res)} cases)' if res else 'SURVIVED'
        results.append({'mutant': name, 'status': status})
        print(f'mutant {name}: {status}', flush=True)
        shutil.rmtree(WORK / f'mut_{name}', ignore_errors=True)
    (WORK / 'mutants.json').write_text(json.dumps(results, indent=1))
    killed = sum(1 for r in results if r['status'] != 'SURVIVED')
    print(f'mutants: {killed}/{len(results)} killed')
    return any(r['status'] == 'SURVIVED' for r in results)


# ---------------------------------------------------------------- structure (fn names and order against hand)
def run_structure():
    pruv_t = (HERE / 'root.pruv').read_text()
    hand_t = (HERE / 'hand' / 'gatepaths.rs').read_text()
    pruv = re.findall(r'^(?:pub )?fn (\w+)', pruv_t, re.M)
    hand = re.findall(r'^(?:pub )?fn (\w+)', hand_t, re.M)
    pub_p = re.findall(r'^pub fn (\w+)', pruv_t, re.M)
    pub_h = re.findall(r'^pub fn (\w+)', hand_t, re.M)
    same = pruv == hand and pub_p == pub_h
    print(f'structure: {len(pruv)} fns, {len(pub_p)} pub; diff vs hand = {0 if same else 1}'
          + ('' if same else f'\n  pruv {pruv} {pub_p}\n  hand {hand} {pub_h}'))
    return not same


# ---------------------------------------------------------------- perf (smoke)
def run_perf():
    allrows = []
    for backend in ('rust', 'llvm'):
        exe, err = build_backend(backend)
        if err:
            print(f'rs/{backend}: off ({err[:160]})'); continue
        print(f'\nrs/{backend} perf, smoke (median ns over {args.rounds} alternating rounds; ratio = Pruv / hand)')
        p = subprocess.run([str(exe), 'perf', str(args.rounds)], capture_output=True, text=True, timeout=3600)
        if p.returncode:
            print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); continue
        for line in p.stdout.splitlines():
            j = json.loads(line)
            ratio = j['pruv_ns'] / max(j['hand_ns'], 1)
            allrows.append({'backend': backend, **j, 'ratio': round(ratio, 3)})
            print(f"  {j['cell']:<12} calls={j['n']:<7} pruv {j['pruv_ns']:>12} hand {j['hand_ns']:>12} ratio {ratio:6.3f}"
                  f" allocs {j['pruv_allocs']}/{j['hand_allocs']} peak {j['pruv_peak']}/{j['hand_peak']} {j['check']}")
    (WORK / 'perf.json').write_text(json.dumps(allrows, indent=1))


failed = False
if args.only in (None, 'structure'):
    failed |= run_structure()
if args.only in (None, 'cases', 'mutants'):
    cases, expect = judged_cases()
    if args.only in (None, 'cases'):
        failed |= run_cases(cases, expect)
    if args.only in (None, 'mutants'):
        failed |= run_mutants(cases, expect)
if args.only in (None, 'perf'):
    run_perf()
sys.exit(1 if failed else 0)
