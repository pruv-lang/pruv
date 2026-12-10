"""LMAP-EO / LMAP-ZJ runner: generated cases (boundaries + random + fixed) judged by Node on the Lair source lines at
dc75b4738, hand Rust and Pruv compared on rs/rust and rs/llvm; mutants of root.pruv; smoke perf cells (map_items L,
needles L, move_key L, narrow_sql M, table_verdict L) against hand.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, json, os, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
REPO = HERE.parents[2]
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = 'dc75b4738'
FILE = 'src/backend/store-relocate.ts'
DEPS = ['src/backend/path-compare.ts', 'src/backend/project-relocate/map.ts']
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)
sys.path.insert(0, str(REPO / 'tests'))
import llvm_lto  # noqa: E402

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=3000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--lair-copy', help=f'a folder holding {FILE} and {DEPS} at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST = HERE / 'root.pruv', HERE / 'pruv.json'

# The judged source: lines 36-285 (`type Json` .. the end of relocateRows), exact text pinned by sha256; the import lines
# 5-9 are replaced by PREAMBLE (WireError / wire stand-ins and path-compare's withinPath from the copied file).
SPAN = (36, 285)
SPAN_SHA = 'b8a21d587609196f2e591a4944b288cede743023e1e6b6f9c08802f25b2658b3'
FIRST = 'type Json = Record<string, unknown>;'
PREAMBLE = '''type DatabaseSync = any; type Session = any; type SessionFolder = any; type WorktreeRecord = any; type Project = any;
type PathMap = (path: string) => string;
export class WireError extends Error { key: string; constructor(key: string, message: string) { super(message); this.key = key; } }
const wire = (key: string) => key;
import { withinPath as realWithinPath } from './src/backend/path-compare.ts';
'''
WITHIN_TS = 'const withinPath = realWithinPath;\n'
# README.md KD-1: the spec says "not inside" when either side is not absolute (TS resolves it against process.cwd()).
WITHIN_SPEC = ("const withinPath = (a: string, b: string) => a.startsWith('/') && b.startsWith('/') && "
               "realWithinPath(a, b);\n")
TAIL = '\nexport { mapText, mapPathItems, needles, narrow, insideKey, moveKeys };\n'


def lair_text(f):
    if args.lair_copy:
        return (Path(args.lair_copy) / f).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{f}'], capture_output=True, text=True,
                          check=True).stdout


def lair_copy():
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    for f in DEPS:
        p = dst / f
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_text(re.sub(r"from '(\.{1,2}/[^']+?)(?<!\.ts)'", r"from '\1.ts'", lair_text(f)))
    lines = lair_text(FILE).split('\n')
    block = '\n'.join(lines[SPAN[0] - 1:SPAN[1]]) + '\n'
    assert hashlib.sha256(block.encode()).hexdigest() == SPAN_SHA, 'judged lines changed'
    assert block.split('\n')[0] == FIRST
    (dst / 'relocrows.ts').write_text(PREAMBLE + WITHIN_TS + block + TAIL)
    (dst / 'spec_relocrows.ts').write_text(PREAMBLE + WITHIN_SPEC + block + TAIL)
    return dst


# ---------------------------------------------------------------- cases
NFC_E, NFD_E = '\u00e9', 'e\u0301'
FROMS = ['/w', '/w', '/w', '/w/a', '/w/', '/', '/w/./a', '/w/a/..', '//w', '/w' + NFC_E, '/w' + NFD_E, '/w\\x', 'rel', '']
TOS = ['/n', '/n', '/n/b', '/', '/n/', '/w/a', 'rel2', '', '/n/' + NFC_E]
SUFS = ['', '/', '/a', '/a/', '/a/b', '/./a', '/../a', '/..\\a', '/a/..', '//a', '/' + NFC_E, '/' + NFD_E, 'x', '\\a']
OTHERS = ['/o', '/o/a', '/wa', '/wa/b', 'w/a', 'a', '', '/n/a', '/n', '/w"q', '/w\\a']


def path_for(r, f):
    if r.random() < 0.75:
        return (f + r.choice(SUFS)) if f else r.choice(SUFS)
    return r.choice(OTHERS)


def item_list(r, f, n=None, modes=(0, 1, 2)):
    n = r.choice([0, 1, 2, 3, 5]) if n is None else n
    return {'paths': [path_for(r, f) for _ in range(n)], 'modes': [r.choice(modes) for _ in range(n)],
            'shapes': [r.randrange(6) for _ in range(n)]}


NEEDLE_FROMS = ['/w', '', '/', '\\', '/w\\a/b', '/w/a\\b', '"', '/w"q', '/w\\"', '/w\n', '/w\r\t\b\f', '/w\u0001\u001f\u007f',
                '/w\u0000', '/w' + NFC_E, '/w' + NFD_E, '/w/' + NFC_E + '\\' + NFD_E, '/사진', '/\u1100\u1161', 'C:\\x\\y',
                '/w\u2028', '/\U0001f600', '/w\\\\a', '/a/b/c\\d\\e']
RECORDS = ['obj', 'obj', 'obj', 'obj', 'arr', 'null', 'num', 'bad']
SOURCE_RECORDS = [
    lambda p: {'mode': 'reference', 'path': p}, lambda p: {'mode': 'reference', 'path': p},
    lambda p: {'mode': 'copy', 'path': p}, lambda p: {'mode': 'link', 'path': p}, lambda p: {'path': p},
    lambda p: {'mode': 'reference', 'path': 7}, lambda p: [p], lambda p: None, lambda p: '{',
]


def gen_one(r, k):
    f, t = r.choice(FROMS), r.choice(TOS)
    cs = {'k': k, 'from': f, 'to': t}
    if k == 'T':
        cs['value'] = path_for(r, f)
    elif k == 'I':
        cs.update(item_list(r, f), keep=r.choice([0, 1]))
    elif k == 'U':
        cs['cp'] = r.random() < 0.7
        cs['key'] = path_for(r, f) if r.random() < 0.7 else None
        cs['dir'] = path_for(r, f) if r.random() < 0.7 else None
        for fld in ('att', 'files', 'docs'):
            if r.random() < 0.6:
                cs[fld] = item_list(r, f)
    elif k == 'D':
        cs['write'] = r.random() < 0.85
        cs['root'] = path_for(r, f) if r.random() < 0.7 else None
        if r.random() < 0.7:
            cs['dirs'] = item_list(r, f, modes=(0, 0, 2))
    elif k == 'H':
        cs['pp'] = path_for(r, f)
        cs['folder'] = r.random() < 0.6
        cs['root'] = path_for(r, f)
        cs['path'] = path_for(r, f) if r.random() < 0.6 else None
        if r.random() < 0.6:
            cs['pend'] = item_list(r, f, modes=(0, 1))
    elif k == 'N':
        cs['from'] = r.choice(NEEDLE_FROMS) if r.random() < 0.6 else ''.join(
            r.choice(['/', '\\', 'a', NFC_E, NFD_E, '"', '\n', '\u0003', '한', '\u1112\u1161\u11ab'])
            for _ in range(r.randint(0, 8)))
    elif k == 'K':
        cs['key'] = path_for(r, f)
    elif k == 'S':
        cs['sources'] = [{'id': f's{j}', 'record': rec(r.choice(SOURCE_RECORDS)(path_for(r, f)))}
                         for j in range(r.choice([0, 1, 2, 4]))]
    elif k == 'P':
        cs['pid'], cs['projectId'] = r.choice(['P1', 'P2', '', 'p1']), r.choice(['P1', 'P2', '', 'P1 '])
    elif k == 'R':
        cs['table'] = tb = r.choice([0, 1, 2])
        pool = [path_for(r, f) for _ in range(5)] + [path_for(r, t) for _ in range(3)]
        n = r.choice([0, 1, 2, 3, 4, 6])
        keys = [r.choice(pool) for _ in range(n)]
        if tb != 1:
            keys = list(dict.fromkeys(keys))
        rows = [{'key': key, 'rec': r.choice(RECORDS)} for key in keys]
        cs[['settings', 'checkpoints', 'gaps'][tb]] = rows
    elif k == 'G':
        if r.random() < 0.8:
            cs['rule'] = r.choice([0, 0, 1, 3])
        if r.random() < 0.8:
            cs['app'] = r.choice(RECORDS)
    return cs


def rec(v):
    return v if isinstance(v, str) else json.dumps(v)


def gen_cases():
    r = random.Random(args.seed)
    cases = [gen_one(r, r.choice('TIUDHNKSRG')) for _ in range(args.random)]
    cases += [gen_one(r, 'P') for _ in range(40)]
    # boundaries: every from / to / suffix for mapText; every needle base; row tables with a conflict
    for f in FROMS:
        for t in TOS[:4] + ['rel2', '']:
            for s in SUFS:
                cases.append({'k': 'T', 'from': f, 'to': t, 'value': (f + s) if f else s})
                cases.append({'k': 'K', 'from': f, 'to': t, 'key': (f + s) if f else s})
    for f in NEEDLE_FROMS:
        cases.append({'k': 'N', 'from': f, 'to': '/n'})
    for tb, name in enumerate(['settings', 'checkpoints', 'gaps']):
        for rows in ([{'key': '/w/a', 'rec': 'obj'}, {'key': '/n/a', 'rec': 'obj'}],
                     [{'key': '/w/a', 'rec': 'bad'}, {'key': '/n/a', 'rec': 'obj'}],
                     [{'key': '/w/a', 'rec': 'obj'}, {'key': '/w/b', 'rec': 'arr'}],
                     [{'key': '/w/a', 'rec': 'null'}, {'key': '/w/b', 'rec': 'obj'}, {'key': '/n/b', 'rec': 'obj'}],
                     [{'key': '/w/a', 'rec': 'obj'}, {'key': '/w/a', 'rec': 'num'}],
                     [{'key': '/w', 'rec': 'obj'}, {'key': '/n', 'rec': 'obj'}], [{'key': '/o', 'rec': 'bad'}],
                     [{'key': 'w/a', 'rec': 'bad'}], [{'key': '', 'rec': 'bad'}]):
            if tb != 1 and len({x['key'] for x in rows}) != len(rows):
                continue
            cases.append({'k': 'R', 'from': '/w', 'to': '/n', 'table': tb, name: rows})
    for rule in (None, 0, 2):
        for app in (None, 'obj', 'arr', 'null', 'num', 'bad'):
            cs = {'k': 'G', 'from': '/w', 'to': '/n'}
            if rule is not None:
                cs['rule'] = rule
            if app is not None:
                cs['app'] = app
            cases.append(cs)
    fixed = fixed_cases()
    print(f'fixed cases: {len(fixed)}')
    return cases + fixed


# Inputs the random generator rarely makes (GAPS LMAPWXWY-T1): every control character and the other texts JSON or
# JavaScript treat specially in every text field, empty texts, empty lists, absent fields, every table / record state.
SPECIALS = [chr(i) for i in range(32)] + ['"', '\\', '\u2028', '\u2029', '\ufeff', '']


def one(path, modes=(0,)):
    return {'paths': [path] * len(modes), 'modes': list(modes), 'shapes': [0] * len(modes)}


def fixed_cases():
    out = []
    base = {'from': '/w', 'to': '/n'}

    def add(k, **kw):
        out.append({'k': k, **base, **kw})

    for s in SPECIALS:
        inside, before = '/w/a' + s, s + '/w/a'
        for value in (inside, before, s):
            add('T', value=value)
            add('K', key=value)
        out.append({'k': 'T', 'from': '/w' + s, 'to': '/n' + s, 'value': '/w' + s + '/a'})
        out.append({'k': 'K', 'from': '/w' + s, 'to': '/n' + s, 'key': '/w' + s + '/a'})
        for keep in (0, 1):
            add('I', keep=keep, paths=[inside, before, s, inside], modes=[0, 1, 0, 2], shapes=[0, 0, 0, 0])
        add('U', cp=True, key=inside, dir=before, att=one(inside), files=one(before), docs=one(s))
        add('U', cp=True, key=s, dir=inside, att=one(before), files=one(s), docs=one(inside))
        add('D', write=True, root=inside, dirs=one(before))
        add('D', write=True, root=s, dirs=one(inside))
        add('H', pp=inside, folder=True, root=before, path=s, pend=one(inside))
        add('H', pp=s, folder=True, root=inside, path=before, pend=one(s))
        out.append({'k': 'N', 'from': '/w' + s, 'to': '/n'})
        out.append({'k': 'N', 'from': s, 'to': '/n'})
        add('S', sources=[{'id': 's0', 'record': rec({'mode': 'reference', 'path': inside})},
                          {'id': 's1', 'record': rec({'mode': 'reference', 'path': s})},
                          {'id': 's2', 'record': rec({'mode': 'reference' + s, 'path': inside})}])
        add('P', pid='P1' + s, projectId='P1')
        add('P', pid=s + 'P1', projectId=s + 'P1')
        for tb, name in enumerate(['settings', 'checkpoints', 'gaps']):
            rows = [{'key': inside, 'rec': 'obj'}, {'key': before, 'rec': 'bad'}, {'key': '/w/' + s + 'b', 'rec': 'obj'}]
            if tb != 1:  # the key is the primary key of worktree_settings and checkpoint_gaps
                rows = list({row['key']: row for row in rows}.values())
            add('R', table=tb, **{name: rows})
    # empty lists and absent fields
    for keep in (0, 1):
        add('I', keep=keep, paths=[], modes=[], shapes=[])
    add('U', cp=False, key=None, dir=None)
    add('U', cp=True, key=None, dir=None, att=one('', ()), files=one('', ()), docs=one('', ()))
    for fld in ('att', 'files', 'docs'):
        add('U', cp=True, key=None, dir=None, **{fld: one('/w/a', (1,))})
        add('U', cp=True, key=None, dir=None, **{fld: one('/w/a', (2,))})
    add('D', write=False, root=None)
    add('D', write=True, root=None, dirs=one('', ()))
    add('H', pp='/w/a', folder=False, root='/w/r', path='/w/p')
    add('H', pp='/w/a', folder=True, root='/w/r', path=None, pend=one('', ()))
    add('S', sources=[])
    for tb, name in enumerate(['settings', 'checkpoints', 'gaps']):
        clear = [{'key': f'/w/{x}', 'rec': 'obj'} for x in 'abc']
        add('R', table=tb, **{name: []})
        add('R', table=tb, **{name: clear})
        add('R', table=tb, **{name: clear + [{'key': '/n/a', 'rec': 'obj'}]})
        add('R', table=tb, **{name: clear + [{'key': '/n/c', 'rec': 'obj'}]})
        add('R', table=tb, **{name: [clear[0], {'key': '/w/b', 'rec': 'arr'}, clear[2]]})
        add('R', table=tb, **{name: [clear[0], {'key': '/w/b', 'rec': 'bad'}, clear[2], {'key': '/n/c', 'rec': 'obj'}]})
    for app in ('obj', 'arr', 'bad'):
        for rule in (0, 1):
            add('G', app=app, rule=rule)
    return out


# ---------------------------------------------------------------- harness lines (README.md "Entries")
def hx(s):
    return 'x' + s.encode('utf-8').hex()


def lst(xs):
    return ','.join(xs) if xs else '_'


def b(x):
    return '1' if x else '0'


def il(it):
    """paths and mode codes of an item list (README.md: 0 other mode, 1 'copy', 2 not an object / no string path)."""
    if not it:
        return ['_', '_']
    return [lst([hx(p) for p in it['paths']]), lst([str(m) for m in it['modes']])]


def record_code(state):
    return {'obj': 0, 'bad': 2}.get(state, 1)


def harness_line(cs, aux):
    k, f, t = cs['k'], hx(cs['from']), hx(cs['to'])
    if k == 'T':
        toks = [f, t, hx(cs['value'])]
    elif k == 'I':
        toks = [b(cs['keep']), f, t] + il(cs)
    elif k == 'U':
        key = cs['key'] if cs['cp'] and cs['key'] is not None else None
        d = cs['dir'] if cs['cp'] and cs['dir'] is not None else None
        toks = [f, t, b(key is not None), hx(key or ''), b(d is not None), hx(d or '')] + \
            il(cs.get('att')) + il(cs.get('files')) + il(cs.get('docs'))
    elif k == 'D':
        root = cs['root'] if cs['write'] else None
        toks = [f, t, b(root is not None), hx(root or '')] + il(cs.get('dirs') if cs['write'] else None)
    elif k == 'H':
        toks = [f, t, hx(cs['pp']), b(cs['folder']), hx(cs['root']), b(cs['path'] is not None), hx(cs['path'] or '')] + \
            il(cs.get('pend'))
    elif k == 'N':
        nfc, nfd = aux.split('|')
        toks = [f, nfc, nfd]
    elif k == 'K':
        toks = [f, t, hx(cs['key'])]
    elif k == 'S':
        modes, strs, paths = [], [], []
        for s in cs['sources']:
            try:
                v = json.loads(s['record'])
            except ValueError:
                v = None
            obj = isinstance(v, dict)
            modes.append('0' if obj and v.get('mode') == 'reference' else '1' if obj and v.get('mode') == 'copy' else '2')
            p = v.get('path') if obj else None
            strs.append(b(isinstance(p, str)))
            paths.append(hx(p if isinstance(p, str) else ''))
        toks = [f, t, lst(modes), lst(strs), lst(paths)]
    elif k == 'P':
        toks = [hx(cs['projectId']), hx(cs['pid'])]
    elif k == 'R':
        rows = cs[['settings', 'checkpoints', 'gaps'][cs['table']]]
        keys = list(dict.fromkeys(x['key'] for x in rows))
        bad = [b(cs['table'] != 2 and any(x['key'] == key and x['rec'] != 'obj' for x in rows)) for key in keys]
        asks = aux.split('|')[0]
        toks = [str(cs['table']), f, t, lst([hx(x) for x in keys]), lst(bad), asks]
    elif k == 'G':
        toks = [b('rule' in cs), b('app' in cs), str(record_code(cs.get('app', 'obj'))), str(cs.get('rule', 0))]
    return ' '.join([k] + toks)


def manifest(root):
    root = Path(root)
    if root == ROOT:
        return MANIFEST
    m = root.parent / 'pruv.json'
    m.write_text(json.dumps({**json.loads(MANIFEST.read_text()), 'root': root.name}))
    return m


OUTIMPL = 'impl Out for sol::pruv_owned::PruvText { fn bytes(self) -> Vec<u8> { self.as_slice().to_vec() } fn size(&self) -> usize { self.as_slice().len() } }'


def build(backend, tag, root=None):
    root = root or ROOT
    out = WORK / tag
    out.mkdir(exist_ok=True)
    sol = g.compile_pruv('rs', str(root), str(out), backend, ['--manifest', str(manifest(root))])
    if sol['rc']:
        return None, sol['errors'] or sol['stderr']
    extra = []
    if sol['ll']:
        extra = llvm_lto.bench_link_args(g.CLANG, sol['ll'], REPO / 'pruvc/runtime.c', rustc=g.RUSTC)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs'])
                       .replace('@HAND@', str(HERE / 'hand/relocrows.rs'))
                       .replace('@OUTIMPL@', OUTIMPL if backend == 'llvm' else ''))
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-3000:])
    return exe, None


def judged_cases():
    cases = gen_cases()
    (WORK / 'cases.json').write_text(json.dumps(cases))
    lair = lair_copy()
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.json')], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    expect = p.stdout.split('\n')[:-1]
    assert len(expect) == len(cases), (len(expect), len(cases))
    unexplained = [(cs, e) for cs, e in zip(cases, expect) if e.split('\t')[2] == 'UNEXPLAINED']
    assert not unexplained, f'ts != spec outside KD-1: {unexplained[:3]}'
    (WORK / 'cases.txt').write_text('\n'.join(harness_line(cs, e.split('\t')[3]) for cs, e in zip(cases, expect)) + '\n')
    kinds = {}
    for cs in cases:
        kinds[cs['k']] = kinds.get(cs['k'], 0) + 1
    print(f'judged: {len(cases)} cases, kinds {dict(sorted(kinds.items()))}')
    return cases, expect


def compare(exe, cases, expect, lanes=('hand', 'pruv')):
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=600)
    if p.returncode:
        return None, p.stderr[-500:]
    got = p.stdout.split('\n')[:-1]
    assert len(got) == len(cases), (len(got), len(cases))
    diffs, kd = [], {}
    for cs, e, line in zip(cases, expect, got):
        h, s = line.split('\t')
        ts, want, row, _ = e.split('\t')
        if ts != want:
            kd[row] = kd.get(row, 0) + 1
        for lane, val in (('hand', h), ('pruv', s)):
            if lane in lanes and val != want:
                diffs.append((lane, want, val, cs))
    return (diffs, kd), None


def run_cases(cases, expect):
    failed = False
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        res, err = compare(exe, cases, expect)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        diffs, kd = res
        print(f'rs/{backend}: {len(cases)} cases, {len(diffs)} unexplained differences; judged by spec (ts != spec): {kd}')
        for d in diffs[:10]:
            print('  DIFF', str(d)[:700])
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (string edits of root.pruv)
MUTANTS = [
    ('copies_always_kept', '    ItemMode::Copy => {\n      return !keep_copies;', '    ItemMode::Copy => {\n      return false;'),
    ('copy_as_other_when_keep', '      return !keep_copies;', '      return true;'),
    ('turn_fields_swapped',
     '    result_files: items_changed(from, to, files, false),\n    documents: items_changed(from, to, docs, true),',
     '    result_files: items_changed(from, to, docs, true),\n    documents: items_changed(from, to, files, false),'),
    ('turn_files_keep', 'result_files: items_changed(from, to, files, false)',
     'result_files: items_changed(from, to, files, true)'),
    ('head_path_ignored', 'item_after(from, to, p, true));\n        }', 'item_after(from, to, r, true));\n        }'),
    ('needles_no_dedup', '  if !has_form(out, string_to_str(form)) {', '  if true {'),
    ('escape_no_b', '      } else if c == 8 {', '      } else if c == 7 {'),
    ('escape_upper_hex', '  return 87 + d;\n}', '  return 55 + d;\n}'),
    ('sep_no_back', '      return swap_sep(base, 47, 92);', '      return string_from(base);'),
    ('narrow_sep', '      out = string_push_str(move out, " OR ");', '      out = string_push_str(move out, " or ");'),
    ('within_not_same', '  if string_eq(r, p) {\n    return true;', '  if string_eq(r, p) {\n    return false;'),
    ('checkpoints_row_by_row', '      return archive_verdict(keys);', '      return settings_verdict(keys);'),
    ('checkpoints_record_first',
     'result == Some(TableStop::ArchiveConflict)\n{\n  let n: usize = len(keys);\n',
     'result == Some(TableStop::ArchiveConflict)\n{\n  let n: usize = len(keys);\n  if n > 0 && vec_get::<KeyFacts>(keys, 0).record_bad {\n    return Some(TableStop::Unreadable);\n  }\n'),
    ('settings_no_record', '    if f.record_bad {\n      return Some(TableStop::Unreadable);', '    if false {\n      return Some(TableStop::Unreadable);'),
    ('rule_keys_flipped', '  if n_keys > 0 {\n    return RuleTarget::Set;', '  if n_keys == 0 {\n    return RuleTarget::Set;'),
    ('rule_parse_unreadable', '    RecordState::ParseThrew => {\n      return RuleTarget::Rethrow;', '    RecordState::ParseThrew => {\n      return RuleTarget::Unreadable;'),
    ('source_any_mode', '  if mode != SourceMode::Reference {\n    return None;', '  if false {\n    return None;'),
    ('map_text_keeps_same', '  if string_eq(next, value) {\n    return None;', '  if false {\n    return None;'),
    ('project_inverted', '  return string_eq(project_id, input_project_id);', '  return !string_eq(project_id, input_project_id);'),
]


def run_mutants(cases, expect):
    mdir = WORK / 'mutants'
    mdir.mkdir(exist_ok=True)
    results = []
    src = ROOT.read_text()
    for name, old, new in MUTANTS:
        assert src.count(old) == 1, name
        d = mdir / name
        d.mkdir(exist_ok=True)
        (d / 'root.pruv').write_text(src.replace(old, new))
        exe, err = build('rust', f'mut_{name}', d / 'root.pruv')
        if err:
            code = err[0].get('code') if isinstance(err, list) and err and isinstance(err[0], dict) else str(err)[:60]
            status = f'rejected ({code})'
        else:
            res, rerr = compare(exe, cases, expect, lanes=('pruv',))
            status = 'detected (runner failed)' if rerr else f'detected ({len(res[0])} cases)' if res[0] else 'SURVIVED'
        results.append({'mutant': name, 'status': status})
        print(f'mutant {name}: {status}', flush=True)
    (WORK / 'mutants.json').write_text(json.dumps(results, indent=1))
    return any(r['status'] == 'SURVIVED' for r in results)


# ---------------------------------------------------------------- perf (smoke)
CELLS = [('items', 10000, 'L'), ('needles', 100000, 'L'), ('movekey', 100000, 'L'), ('narrow', 1000, 'M'),
         ('verdict', 100000, 'L')]


def max_rss_kib(exe, cell, n, lane):
    """Max RSS of a process that builds and runs one lane only (wait4; Darwin reports bytes, Linux KiB)."""
    p = subprocess.Popen([str(exe), 'perf', '3', cell, str(n), lane], stdout=subprocess.DEVNULL)
    _, status, usage = os.wait4(p.pid, 0)
    p.returncode = os.waitstatus_to_exitcode(status)
    assert p.returncode == 0, (cell, lane, p.returncode)
    return usage.ru_maxrss / (1024 if sys.platform == 'darwin' else 1)


def run_perf():
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); continue
        print(f'\nrs/{backend} perf, smoke, load {os.getloadavg()[0]:.2f} (median ns over {args.rounds} rounds; ratio = '
              'Pruv / hand; allocs per round, peak heap bytes, max RSS KiB as Pruv/hand)')
        for cell, n, size in CELLS:
            p = subprocess.run([str(exe), 'perf', str(args.rounds), cell, str(n)], capture_output=True, text=True,
                               timeout=1800)
            if p.returncode:
                print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); break
            rows = {json.loads(x)['lane']: json.loads(x) for x in p.stdout.splitlines()}
            h, s = rows[f'{cell}_hand'], rows[f'{cell}_pruv']
            hr, sr = max_rss_kib(exe, cell, n, 'hand'), max_rss_kib(exe, cell, n, 'pruv')
            print(f"  {cell:<8} {size} n={n:<7} pruv {s['median_ns']:>12} hand {h['median_ns']:>12} "
                  f"ratio {s['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {s['allocs_per_round']}/{h['allocs_per_round']} "
                  f"peak {s['peak_bytes']}/{h['peak_bytes']} rss {sr:.0f}/{hr:.0f} ({sr / hr:.3f})"
                  f"{'' if s['check'] == h['check'] else '  CHECK MISMATCH'}", flush=True)


failed = False
if args.only in (None, 'cases', 'mutants'):
    cases, expect = judged_cases()
    if args.only in (None, 'cases'):
        failed |= run_cases(cases, expect)
    if args.only in (None, 'mutants'):
        failed |= run_mutants(cases, expect)
if args.only in (None, 'perf'):
    run_perf()
sys.exit(1 if failed else 0)
