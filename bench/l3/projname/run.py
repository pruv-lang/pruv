"""LMAP-ET runner: generated cases (rename names and targets, project names, outside / add / ensure / remove over random
worlds) judged by Node on the Lair source at 5ee126a9, hand Rust and Pruv compared on rs/rust and rs/llvm (every entry
runs on both); mutants of root.pruv; a smoke perf cell of rename_code (L 100,000 names), project_name (L 100,000 paths)
and ensure_pick (M 1,000 calls over 200 projects) against hand.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, json, os, posixpath, random, re, shutil, subprocess, unicodedata
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LIB = HERE.parent / 'lib'
LAIR = Path('/Users/spica4345/Projects/lair')
LAIR_COMMIT = '5ee126a9'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)
LANES = c.PAIRS

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=20000, help='random cases per kind (R, T, P, D; O / A / E get half)')
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--lair-copy', help='a folder holding the two src/ files at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, HAND = HERE / 'root.pruv', HERE / 'hand/projname.rs'

# The exact source lines judged, in order: (path, first line, last line, sha256[:16] of the lines at LAIR_COMMIT).
# rename.ts 11-73 (NAME_MAX_BYTES .. planRenameTarget; 1-10 are the comment and imports), projects.ts 10-134 (ProjectDeps
# .. removeProjectRecord; 1-9 are the comment and imports). The imports are the stub header.
PIECES = [
    ('src/backend/project-relocate/rename.ts', 11, 73, 'bf72d9dfdbc611b2'),
    ('src/backend/requests/projects.ts', 10, 134, '092228a58e86d5a9'),
]
# What the port does not take (README "Host"): the sibling modules' answers read from the case's world.
HEADER = r'''import { basename, dirname, join, isAbsolute } from 'node:path';
import { randomUUID } from 'node:crypto';
let W: any = {};
export function setWorld(w: any) { W = w ?? {}; }
export class WireError extends Error { w: any; constructor(w: any, _ko?: string) { super(); this.w = w; } }
const wire = (key: string, args?: unknown) => ({ key, args });
const lstatSync = (p: string, _o?: unknown) => (W.dirs ?? []).includes(p) ? { isDirectory: () => true }
  : (W.files ?? []).includes(p) ? { isDirectory: () => false } : undefined;
const canonicalPath = (p: string) => (W.canon ?? {})[p] ?? p;
const samePath = (a: string, b: string) => a === b;
const inside = (a: string, b: string) => b === a || b.startsWith(a + '/');
const within = inside;
const broadKind = (p: string, _d: string) => (W.broad ?? []).includes(p) ? 'x' : null;
const realFolderName = (n: string) => (W.reserved ?? []).includes(n) ? n + '_' : n;
'''
# spec.ts: the port's rules. KD-1: trim strips ASCII whitespace only (TS trim also strips Unicode spaces).
# KD-2: the case-only check folds ASCII letters only (TS toLowerCase folds every script). KD-3: a UTF-16 cut inside a
# surrogate pair drops the whole pair (TS keeps a lone high surrogate, which Buffer writes as EF BF BD).
SPEC_TAIL = ("function cut(s: string, n: number): string { const t = s.slice(0, n); "
             "return t.length === n && s.length > n && /[\\uD800-\\uDBFF]$/.test(t) ? t.slice(0, -1) : t; }\n"
             "function lower(s: string): string { return s.replace(/[A-Z]/g, ch => ch.toLowerCase()); }\n")
SPEC_EDITS = [
    ("const name = input.normalize('NFC').trim();",
     "const name = input.normalize('NFC').replace(/^[\\t\\n\\v\\f\\r ]+|[\\t\\n\\v\\f\\r ]+$/g, '');", 1),
    ('if (name.toLowerCase() === current.toLowerCase())', 'if (lower(name) === lower(current))', 1),
    ("return name.slice(0, 255) || '프로젝트';", "return cut(name, 255) || '프로젝트';", 1),
]


def source_text(path):
    if args.lair_copy:
        return (Path(args.lair_copy) / path).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{path}'], capture_output=True, text=True,
                          check=True).stdout


def lair_copy():
    """lair.ts (stub header + the judged lines as of LAIR_COMMIT), spec.ts (lair.ts + SPEC_EDITS + helpers)"""
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    texts, parts = {}, []
    for path, a, b, h in PIECES:
        if path not in texts:
            texts[path] = source_text(path).split('\n')
        w = '\n'.join(texts[path][a - 1:b])
        assert hashlib.sha256(w.encode()).hexdigest()[:16] == h, (path, a, b)
        parts.append(w)
    print(f'source: {sum(b - a + 1 for _, a, b, _ in PIECES)} lines in {len(PIECES)} pieces match {LAIR_COMMIT}')
    s = HEADER + '\n' + '\n\n'.join(parts) + '\n'
    (dst / 'lair.ts').write_text(s)
    for old, new, k in SPEC_EDITS:
        assert s.count(old) == k, old
        s = s.replace(old, new)
    (dst / 'spec.ts').write_text(s + SPEC_TAIL)
    return dst


# ---------------------------------------------------------------- cases
EMOJI = '\U0001F600'
WS = ' \t\n\x0b\x0c\r'
CHARS = ['a', 'a', 'b', 'A', 'Z', 'é', 'É', '한', 'ß', 'Σ', 'σ', ' ', '.', '-', '_', EMOJI, 'é', '가',
         '/', '\\', '<', '>', ':', '"', '|', '?', '*', '\x00', '\x1f', '\x7f', '\x80', '\x85', '\x9f', ' ',
         ' ', '\t', ' ', '　', '﻿', ' ']
RARE = set('/\\<>:"|?*') | {'\x00', '\x1f', '\x7f', '\x80', '\x85', '\x9f', ' ', ' ', '\t'}


def word(r, n):
    out = []
    while len(out) < n:
        ch = r.choice(CHARS)
        if ch in RARE and r.random() < 0.7:
            ch = 'a'
        out.append(ch)
    return ''.join(out)


def raw_name(r):
    k = r.random()
    if k < 0.1:
        return r.choice(['', ' ', '.', '..', ' . ', '...', '\t..\n', 'a.', 'a ', ' a ', '　x', 'x﻿',
                         'CON', 'con', 'NUL.txt', 'new', 'New', 'NEW', 'ÉCOLE', 'école', 'Straße', 'STRASSE', 'ΣΑ', 'σα'])
    if k < 0.25:  # around 255 bytes
        base = r.choice(['a', 'é', '한', EMOJI])
        n = 255 // len(base.encode()) + r.randint(-2, 1)
        s = base * max(n, 0)
        return s + r.choice(['', 'b', 'bb', ' ', 'é']) if r.random() < 0.5 else s
    s = word(r, r.randint(1, 12))
    if r.random() < 0.3:
        s = r.choice(WS + ' 　') * r.randint(1, 2) + s
    if r.random() < 0.3:
        s = s + r.choice(WS + ' 　') * r.randint(1, 2)
    return s


def nfc(s):
    return unicodedata.normalize('NFC', s)


def ascii_trim(s):
    return s.strip(WS)


def inside(a, b):
    return b == a or b.startswith(a + '/')


def case_variant(r, s):
    return ''.join(ch.swapcase() if r.random() < 0.5 else ch for ch in s)


def r_case(r):
    name = raw_name(r)
    t = ascii_trim(nfc(name))
    cur = r.choice([t, case_variant(r, t), raw_name(r), nfc(t), t + 'x', 'proj'])
    return {'p': 'R', 'input': name, 'current': cur, 'reserved': [t] if r.random() < 0.15 else []}


PATHS = ['/h/p', '/h/p/sub', '/h/q', '/h/new', '/h/new/x', '/h', '/h/p2', '/other', '/h/ws', '/h/ws/a', '/d', '/d/x',
         '/h/p/data', '/h/pa']


def t_case(r):
    frm = r.choice(['/h/p', '/h/p', '/h/p2', '/h/ws', '/d/x', '/h/proj'])
    name = r.choice(['new', 'new', 'q', ' new ', 'p', 'P', 'p2', 'pa', 'ws', 'NEW']) if r.random() < 0.8 else raw_name(r)
    to_name = ascii_trim(nfc(name))
    to = posixpath.normpath(posixpath.join(posixpath.dirname(frm), to_name)) if to_name not in ('', '.', '..') else frm
    projects = []
    for i in range(r.randint(0, 4)):
        p = {'id': r.choice(['self', f'p{i}', f'p{i}']), 'path': r.choice(PATHS)}
        if r.random() < 0.4:
            p['folders'] = [{'path': r.choice(PATHS)} for _ in range(r.randint(0, 2))]
        projects.append(p)
    world = {'dirs': [frm] if r.random() < 0.88 else [], 'files': [], 'canon': {}, 'broad': [], 'reserved': []}
    if r.random() < 0.08:
        world['canon'][frm] = '/real' + frm
    if r.random() < 0.2:
        world[r.choice(['dirs', 'files'])].append(to)
    if r.random() < 0.08:
        world['broad'].append(to)
    if r.random() < 0.06:
        world['reserved'].append(to_name)
    return {'p': 'T', 'world': world, 'ws': r.choice(['/h/ws', '/h/ws', None, '', '/h']),
            'data': r.choice(['/d', '/d', '/h/p/data', '/h']), 'projects': projects, 'id': 'self', 'from': frm,
            'name': name, 'to': to}


def p_case(r):
    k = r.random()
    if k < 0.08:
        return {'p': 'P', 'path': r.choice(['', '/', '//', '///', 'a', 'a/', '/a//', '\x00', '/\x00/', '/x/ ',
                                            '/x/\x85\x85', 'a/b/c', '/a/b/'])}
    if k < 0.35:  # a name around 255 UTF-16 units, a pair or a control at the cut sometimes
        n = 255 + r.randint(-3, 2)
        name = 'a' * (n - 1) + r.choice([EMOJI, EMOJI + 'b', 'é', '\x01', ' ', '한', '', 'bb'])
        if r.random() < 0.3:
            name = ''.join(r.choice(['a', EMOJI, '\x07', '한']) for _ in range(r.randint(120, 260)))
        return {'p': 'P', 'path': r.choice(['/h/', '', 'x/']) + name + r.choice(['', '/', '//'])}
    segs = [word(r, r.randint(0, 8)) for _ in range(r.randint(1, 4))]
    return {'p': 'P', 'path': r.choice(['/', '']) + '/'.join(segs) + r.choice(['', '', '/'])}


def o_case(r):
    path = r.choice(['/h/p', '/h/p/sub', '/h/q/x', '/h/ws/a', 'rel/p', '/other/y', '/h', '/h/pa'])
    projects = [{'id': f'p{i}', 'path': r.choice(PATHS)} for i in range(r.randint(0, 4))]
    return {'p': 'O', 'ws': r.choice(['/h/ws', '/h/ws', None, '', '/h']), 'projects': projects,
            'history': [r.choice(PATHS) for _ in range(r.randint(0, 3))], 'path': path}


def a_case(r, kind):
    projects = [{'id': f'p{i}', 'path': r.choice(PATHS)} for i in range(r.randint(0, 5))]
    return {'p': kind, 'projects': projects, 'path': r.choice(PATHS + ['/h/p/sub/deep', '/z']),
            'max': r.choice([100, 100, len(projects), len(projects) + 1, 0])}


def d_case(r):
    projects = [{'id': f'p{i}', 'path': f'/h/p{i}'} for i in range(r.randint(0, 3))]
    sessions = []
    for i in range(r.randint(0, 7)):
        s = {'id': f's{i}'}
        if r.random() < 0.8:
            s['projectId'] = r.choice(['p0', 'p0', 'p1', 'gone'])
        if r.random() < 0.25:
            s['temporary'] = r.choice([True, True, False])
        if r.random() < 0.5:
            s['runAs'] = {'personId': r.choice(['ann', 'bob', 'cy', '', '한'])}
        sessions.append(s)
    return {'p': 'D', 'projects': projects, 'sessions': sessions, 'projectId': r.choice(['p0', 'p0', 'p1', 'gone']),
            'active': [s['id'] for s in sessions if r.random() < 0.4],
            'home': [r.choice(['ann', 'dee', 'bob', 'eve']) for _ in range(r.randint(0, 3))]}


def gen_cases():
    r = random.Random(args.seed)
    n = args.random
    cases = [r_case(r) for _ in range(n)] + [t_case(r) for _ in range(n)] + [p_case(r) for _ in range(n)]
    cases += [o_case(r) for _ in range(n // 2)] + [a_case(r, 'A') for _ in range(n // 2)]
    cases += [a_case(r, 'E') for _ in range(n // 2)] + [d_case(r) for _ in range(n)]
    return cases


# ---------------------------------------------------------------- harness encoding (README "Entries")
def hx(s):
    return s.encode('utf-8').hex() or '-'


def ints(v):
    return ','.join(str(x) for x in v) if v else '_'


def texts(v):
    return ','.join(hx(x) for x in v) if v else '_'


def b(v):
    return '1' if v else '0'


def harness_line(cs):
    p = cs['p']
    if p == 'R':
        t = ascii_trim(nfc(cs['input']))
        return f"R {hx(nfc(cs['input']))} {hx(nfc(cs['current']))} {b(t in cs['reserved'])}"
    if p == 'T':
        w, frm, to = cs['world'], cs['from'], cs['to']
        t = ascii_trim(nfc(cs['name']))
        real = frm in w['dirs'] and w['canon'].get(frm, frm) == frm
        paths = [[x['path']] + [f['path'] for f in x.get('folders', [])] for x in cs['projects']]
        return ' '.join(['T', hx(nfc(posixpath.basename(frm))), hx(nfc(cs['name'])), b(t in w['reserved']), b(real),
                         b(cs['ws'] and inside(frm, cs['ws'])), b(inside(frm, cs['data'])), b(inside(cs['data'], frm)),
                         texts([x['id'] for x in cs['projects']]), hx(cs['id']),
                         ints([int(any(inside(frm, q) for q in ps)) for ps in paths]),
                         ints([int(any(inside(to, q) for q in ps)) for ps in paths]),
                         b(to in w['dirs'] or to in w['files']), b(to in w['broad'])])
    if p == 'P':
        return f"P {hx(cs['path'])}"
    if p == 'O':
        ws, path = cs['ws'], cs['path']
        return ' '.join(['O', b(ws), b(path.startswith('/')), b(ws and inside(ws, path)),
                         ints([int(inside(x['path'], path)) for x in cs['projects']]),
                         ints([int(inside(h, path)) for h in cs['history']])])
    if p == 'A':
        return f"A {texts([x['path'] for x in cs['projects']])} {hx(cs['path'])} {len(cs['projects'])} {cs['max']}"
    if p == 'E':
        return (f"E {texts([x['path'] for x in cs['projects']])} "
                f"{ints([int(inside(x['path'], cs['path'])) for x in cs['projects']])} {hx(cs['path'])} "
                f"{len(cs['projects'])} {cs['max']}")
    ss = cs['sessions']
    return ' '.join(['D', b(cs['projectId'] in [x['id'] for x in cs['projects']]), ints([int('projectId' in s) for s in ss]),
                     texts([s.get('projectId', '') for s in ss]), hx(cs['projectId']),
                     ints([int(bool(s.get('temporary'))) for s in ss]), ints([int('runAs' in s) for s in ss]),
                     texts([s['runAs']['personId'] if 'runAs' in s else '' for s in ss]),
                     ints([int(s['id'] in cs['active']) for s in ss]), texts(cs['home'])])


OUTIMPL = ('impl Ints for sol::pruv_owned::PruvOwned<i64> { fn ints(&self) -> &[i64] { self.as_slice() } }\n'
           'impl Text for sol::pruv_owned::PruvOwned<u8> { fn text(&self) -> &[u8] { self.as_slice() } }')


def build(backend, tag, root=None):
    """root: optional mutant root.pruv. Returns (exe, err)."""
    root = root or ROOT
    out = WORK / tag
    out.mkdir(exist_ok=True)
    sol = g.compile_pruv('rs', str(root), str(out), backend, ['--lib', str(LIB)])
    if sol['rc']:
        return None, sol['errors'] or sol['stderr']
    extra = []
    if sol['ll']:
        extra, err = g.build_llvm_objects(sol['ll'], 'projname', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs']).replace('@HAND@', str(HAND))
                       .replace('@OUTIMPL@', OUTIMPL if sol['ll'] else ''))
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-3000:])
    return exe, None


def judged_cases():
    cases = gen_cases()
    (WORK / 'cases.json').write_text(json.dumps(cases, ensure_ascii=False))
    lair = lair_copy()
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.json')], capture_output=True,
                       text=True, env={**os.environ, 'TZ': 'UTC'})
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    expect = p.stdout.split('\n')[:-1]
    assert len(expect) == len(cases), (len(expect), len(cases))
    (WORK / 'cases.txt').write_text('\n'.join(harness_line(cs) for cs in cases) + '\n')
    return cases, expect


def kd_of(cs):
    """which known difference a TS != spec case falls under"""
    if cs['p'] == 'P':
        return 'KD-3'
    t = cs['input'] if cs['p'] == 'R' else cs['name']
    return 'KD-1' if nfc(t).strip() != ascii_trim(nfc(t)) else 'KD-2'


def compare(exe, cases, expect, lanes=('hand', 'pruv')):
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=1200)
    if p.returncode:
        return None, p.stderr[-500:]
    got = p.stdout.split('\n')[:-1]
    assert len(got) == len(cases)
    diffs, kd = [], {}
    for cs, e, line in zip(cases, expect, got):
        h, s = line.split('\t')
        ts, want = e.split('\t')
        if ts != want:
            k = f"{kd_of(cs)}:{cs['p']}"
            kd[k] = kd.get(k, 0) + 1
        res = {'hand': h, 'pruv': s}
        for lane in lanes:
            if res[lane] != want:
                diffs.append((lane, cs, want, res[lane]))
    return (diffs, kd), None


def run_cases(cases, expect):
    failed = False
    for _, backend in LANES:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        res, err = compare(exe, cases, expect)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        diffs, kd = res
        by, per = {}, {}
        for lane, cs, _, _ in diffs:
            by[f"{lane}:{cs['p']}"] = by.get(f"{lane}:{cs['p']}", 0) + 1
        for cs in cases:
            per[cs['p']] = per.get(cs['p'], 0) + 1
        print(f'rs/{backend}: {len(cases)} cases {per}, {len(diffs)} unexplained differences {by}; '
              f'TS != spec (KD-1 Unicode trim / KD-2 non-ASCII case / KD-3 lone surrogate): {sum(kd.values())} {kd}')
        for lane, cs, want, got in diffs[:10]:
            print('  DIFF', lane, json.dumps(cs, ensure_ascii=False)[:900], '\n    want', want[:400], '\n    got ', got[:400])
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits of root.pruv)
MUTANTS = [
    ('ws_vt', 'return c == 32 || (c >= 9 && c <= 13);', 'return c == 32 || (c >= 9 && c <= 12);'),
    ('dot_two', '(n == 2 && name[0] == 46 && name[1] == 46)', '(n == 2 && name[0] == 46)'),
    ('control_c1', 'if s[i] == 194 && i + 1 < len(s) && s[i + 1] >= 128 && s[i + 1] <= 159 {',
     'if s[i] == 194 && i + 1 < len(s) && s[i + 1] >= 128 && s[i + 1] <= 158 {'),
    ('order_forbidden', '} else if found == 0 && is_forbidden(name[i]) {', '} else if is_forbidden(name[i]) {'),
    ('trailing_space', 'if name[n - 1] == 46 || name[n - 1] == 32 {', 'if name[n - 1] == 46 {'),
    ('too_long_ge', 'if n > name_max_bytes() {', 'if n >= name_max_bytes() {'),
    ('case_only_off', 'if k == n {\n      return CASE_ONLY;', 'if k == n + 1 {\n      return CASE_ONLY;'),
    ('self_skip', 'if !string_eq(vec_get::<String>(ids, k), id) {', 'if true {'),
    ('target_order', 'if to_exists {\n    return EXISTS;\n  }\n  if broad {\n    return BROAD;',
     'if broad {\n    return BROAD;\n  }\n  if to_exists {\n    return EXISTS;'),
    ('cut_pair', 'if c >= 240 {\n        u = 2;', 'if c >= 248 {\n        u = 2;'),
    ('history_first', 'return p + h;', 'return h;'),
    ('ensure_within', 'if string_eq(vec_get::<String>(paths, k), path) || within[k] != 0 {',
     'if string_eq(vec_get::<String>(paths, k), path) {'),
    ('limit_le', 'return count < max;', 'return count <= max;'),
    ('unlink_temp', 'if temporary[i] == 0 {\n        f = f + UNLINK;', 'if temporary[i] != 0 {\n        f = f + UNLINK;'),
    ('home_dedup', 'if set_insert::<String>(inout seen, move h) {', 'if set_insert::<String>(inout seen, move h) || true {'),
]
VERIFY_CODES = {'ensures', 'assert', 'requires', 'invariant_entry', 'invariant_preserved', 'decreases', 'call_requires'}


def run_mutants(cases, expect):
    mdir = WORK / 'mutants'
    mdir.mkdir(exist_ok=True)
    results = []
    src = ROOT.read_text()
    for name, old, new in MUTANTS:
        assert src.count(old) == 1, name
        d = mdir / name
        if d.exists():
            shutil.rmtree(d)
        d.mkdir(parents=True)
        (d / 'root.pruv').write_text(src.replace(old, new))
        exe, err = build('rust', f'mut_{name}', d / 'root.pruv')
        if err:
            # only a verifier diagnostic kills; a compiler that did not run or crashed is BROKEN, not a kill
            code = err[0].get('code') if isinstance(err, list) and err and isinstance(err[0], dict) else None
            status = f'rejected ({code})' if code in VERIFY_CODES else f'BROKEN ({str(err)[:160]})'
        else:
            res, rerr = compare(exe, cases, expect, lanes=('pruv',))
            status = 'detected (runner failed)' if rerr else f'detected ({len(res[0])} cases)' if res[0] else 'SURVIVED'
        results.append({'mutant': name, 'status': status})
        print(f'mutant {name}: {status}', flush=True)
    (WORK / 'mutants.out.json').write_text(json.dumps(results, indent=1))
    return any(r['status'] == 'SURVIVED' or r['status'].startswith('BROKEN') for r in results)


# ---------------------------------------------------------------- perf (smoke, loaded)
def run_perf():
    failed = False
    for _, backend in LANES:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        p = subprocess.run([str(exe), 'perf', str(args.rounds)], capture_output=True, text=True, timeout=1800)
        if p.returncode:
            print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); failed = True; continue
        rows = {}
        for line in p.stdout.splitlines():
            j = json.loads(line)
            rows[(j['lane'], j['n'])] = j
        print(f'\nrs/{backend} perf, smoke, loaded (median ns per call over {args.rounds} rounds; ratio = Pruv / hand; allocs per round)')
        for (lane, n), j in rows.items():
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                print(f"  {lane[:-5]:<17} n={n:<7} pruv {j['per_call_ns']:>10} hand {h['per_call_ns']:>10} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']}"
                      f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}")
                failed |= j['check'] != h['check']
    return failed


def check_structure():
    """the pub fn names of root.pruv and the hand, in file order (same entries, same order)"""
    pat = re.compile(r'^pub fn (\w+)', re.M)
    pv, hd = pat.findall(ROOT.read_text()), pat.findall(HAND.read_text())
    print(f'structure: {len(pv)} pub fns in root.pruv, {len(hd)} in hand, '
          + ('same names in the same order' if pv == hd else f'DIFFER {pv} != {hd}'))
    return pv != hd


failed = check_structure()
if args.only in (None, 'cases', 'mutants'):
    cases, expect = judged_cases()
    if args.only in (None, 'cases'):
        failed |= run_cases(cases, expect)
    if args.only in (None, 'mutants'):
        failed |= run_mutants(cases, expect)
if args.only in (None, 'perf'):
    failed |= run_perf()
sys.exit(1 if failed else 0)
