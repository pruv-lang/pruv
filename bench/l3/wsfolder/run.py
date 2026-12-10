"""LMAP-EP runner: generated cases (boundaries + random) judged by Node on the Lair source lines at 5ee126a9, hand Rust and
Pruv compared on rs/rust and rs/llvm; mutants of root.pruv; smoke perf cells (real_folder_name L, folder_within_code L,
next_folder_name M) against hand.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import os
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, json, random, shutil, subprocess, unicodedata
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = '5ee126a9'
FILE = 'src/backend/workspace.ts'
PC_FILE = 'src/backend/path-compare.ts'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=4000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--lair-copy', help=f'a folder holding {FILE} and {PC_FILE} at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST = HERE / 'root.pruv', HERE / 'pruv.json'

# The judged source: lines 11-281 (within .. folderLock), exact text pinned by sha256; the import lines 1-9 are replaced
# by PREAMBLE. Line 29 (FolderProblem's constructor) uses parameter properties, which Node's strip-only TypeScript
# refuses; it is rewritten to the same fields assigned in the constructor (README.md "Judge").
SPAN = (11, 281)
SPAN_SHA = 'ae75835a24c0e0e2e427d1dfd90afc67cad11ab20506cbd0ab129a72ba9175a9'
LINE29 = ('  constructor(message: string, readonly problem: Problem, readonly session = false, readonly i18n?: WireText, '
          'readonly where?: Where) { super(message); }')
LINE29_NEW = ('  readonly problem: Problem; readonly session: boolean; readonly i18n?: WireText; readonly where?: Where;\n'
              '  constructor(message: string, problem: Problem, session = false, i18n?: WireText, where?: Where) {\n'
              '    super(message); this.problem = problem; this.session = session; this.i18n = i18n; this.where = where;\n'
              '  }')
PC_SHA = '787d093891684bea64f7589641d86920e3f384c9360df696af20e477176d3632'
PC_NFC = "    left = actual.normalize('NFC'); right = given.normalize('NFC');"
PC_LOWER = "  return left.toLowerCase() === right.toLowerCase() ? 'case' : 'different';"
PC_KD2 = [(PC_NFC, '    left = actual; right = given;')]
PC_SPEC = PC_KD2 + [(PC_LOWER, "  const ascii = (s: string) => s.replace(/[A-Z]/g, ch => ch.toLowerCase());\n"
                               "  return ascii(left) === ascii(right) ? 'case' : 'different';")]
PREAMBLE = '''import { posix, win32 } from 'node:path';
type WireText = any; type BroadCheckOptions = any;
const C = () => (globalThis as any).__case;
const P = () => (C().plat === 0 ? win32 : posix);
const CODES = ['', 'ENOENT', 'ENOTDIR', 'EACCES', 'EPERM', 'EIO', ''];
function fail(n: number, code?: string): never { const e: any = new Error('fs ' + n); const k = code ?? CODES[n]; if (k) e.code = k; throw e; }
const canonicalPath = (p: string): string => { const v = C().canon[p]; if (v === undefined) fail(1); if (typeof v === 'number') fail(v); return v; };
const statSync = (p: string) => { const k = C().kind[p] ?? 'dir'; if (typeof k === 'number') fail(k); return { isDirectory: () => k === 'dir' }; };
const hasLinkPieceSync = (p: string): boolean => { const v = C().link[p] ?? false; if (typeof v === 'number') fail(v); return v; };
const homedir = (): string => C().home;
const isAbsolute = (p: string) => P().isAbsolute(p);
const parse = (p: string) => P().parse(p);
const join = (...a: string[]) => P().join(...a);
const basename = (p: string) => P().basename(p);
const wire = (key: string, vars?: any) => ({ key, vars });
const wireLocal = (inner: any, _m?: string, _l?: string) => inner.key;
export class WireError extends Error {
  i18n: any; code?: string;
  constructor(text: any, sentence?: string, code?: string) { super(sentence ?? ''); this.i18n = text; this.code = code; }
}
const withinPath = (...a: any[]) => (globalThis as any).__realpc.withinPath(...a);
const comparePaths = (a: string, b: string) => (globalThis as any).__pc.comparePaths(a, b);
const samePath = (a: string, b: string) => (globalThis as any).__pc.samePath(a, b);
const CASE_MESSAGE = 'case';
const folded = (p: string) => (process.platform === 'darwin' || process.platform === 'win32' ? p.toLowerCase() : p);
const inside = (r: string, p: string) => withinPath(folded(r), folded(p));
const resolved = (p: string) => { try { return canonicalPath(p); } catch { return p; } };
const checkBroad = (_c: string, _o: any) => { if (!C().broad) throw new Error('broad'); };
const systemFolderOf = (p: string) => C().system[p] ?? null;
const sensitiveFolderCheck = () => (p: string) => C().sensitive.includes(p);
const message = (_e: unknown) => '';
const wireReason = (_e: unknown) => ({});
const mkdirSync = (_p: string) => { const f = C().flags[C().mk++] ?? 0; if (f === 1) fail(0, 'EEXIST'); if (f === 2) fail(3); };
const lstatSync = (_p: string) => ({ isDirectory: () => true });
const realpathSync = (p: string) => p;
'''


# ---------------------------------------------------------------- lair copy
def show(path):
    if args.lair_copy:
        return (Path(args.lair_copy) / path).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{path}'], capture_output=True, text=True,
                          check=True).stdout


def edited(text, edits):
    for old, new in edits:
        assert text.count(old) == 1, old
        text = text.replace(old, new)
    return text


def lair_copy():
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    lines = show(FILE).split('\n')
    block = '\n'.join(lines[SPAN[0] - 1:SPAN[1]]) + '\n'
    assert hashlib.sha256(block.encode()).hexdigest() == SPAN_SHA, 'judged lines changed'
    assert lines[28] == LINE29
    (dst / 'workspace.ts').write_text(PREAMBLE + edited(block, [(LINE29, LINE29_NEW)]))
    pc = show(PC_FILE)
    assert hashlib.sha256(pc.encode()).hexdigest() == PC_SHA, 'path-compare.ts changed'
    (dst / 'pc-ts.ts').write_text(pc)
    (dst / 'pc-kd2.ts').write_text(edited(pc, PC_KD2))
    (dst / 'pc-spec.ts').write_text(edited(pc, PC_SPEC))
    return dst


# ---------------------------------------------------------------- cases
POSIX = ['/', '/a', '/a/b', '/A/b', '/Users', '/Users/me', '/Users/me/w', '/Users/me/w/x', '/Users/Me/w', '/Volumes',
         '/Volumes/', '/Volumes/Disk', '/Volumes/Disk/', '/volumes/disk', '/Volumes/Disk/x', '/d', '/d/sub', '/café',
         '/cafe\u0301', '/CAFÉ', '/İ', '/i\u0307', '/한', '/w', '/w/', '/w/a', '/wa', 'rel', '', '/a/new',
         '/Users/me/w/new', '/d/new', '/w/new', '/Volumes/new']
WIN = ['C:\\', 'C:/', 'c:\\a', 'C:\\a', 'C:/a/b', 'C:\\A\\b', '\\\\?\\C:\\a', '\\\\?\\UNC\\srv\\share\\a',
       '\\\\server\\share', '\\\\server\\share\\a', 'C:a', '', '\\a', '/a', '\\\\.\\C:\\a', 'C:\\Users\\me',
       'C:\\Users\\me\\w', 'C:\\É', 'C:\\é', 'C:\\İ', 'D:\\d', 'rel', 'C:\\a\\new', 'C:\\Users\\me\\w\\new', 'D:\\d\\new']
HOMES = {0: ['C:\\Users\\me'], 1: ['/Users/me', '/Users/me/w'], 2: ['/Users/me', '/h']}
NAME_PARTS = ['a', 'B', 'z9', '.', ' ', '..', 'con', 'CON', 'lpt1', 'LPT9', 'com0', 'Com5', 'Aux', 'nul', 'prn', '.txt',
              '<', '>', ':', '"', '/', '\\', '|', '?', '*', '\x00', '\x1f', '\x7f', '\x9f', '\xa0', '\u2028', '\u2029',
              'é', 'e\u0301', '한', '\U0001F600', 'İ', 'ſ', '\u212a', '_', '-', '\t']
ERRS = [1, 2, 3, 4, 5, 6]


def maybe(r, p):
    return r.random() < p


def toggle_nf(p):
    n = unicodedata.normalize('NFC', p)
    return n if n != p else unicodedata.normalize('NFD', p)


def variant(r, p, pool):
    x = r.random()
    if x < 0.55:
        return p
    if x < 0.65:
        return p.swapcase()
    if x < 0.73:
        return toggle_nf(p)
    if x < 0.83:
        return r.choice(pool)
    if x < 0.92:
        return r.choice(ERRS[1:])
    return None


def base_case(r, kind, plat=None):
    plat = r.choice([0, 1, 1, 2]) if plat is None else plat
    pool = WIN if plat == 0 else POSIX
    canon = {}
    for p in pool:
        v = variant(r, p, pool)
        if v is not None:
            canon[p] = v
    kinds = {}
    for v in {x for x in canon.values() if isinstance(x, str)}:
        if maybe(r, 0.08):
            kinds[v] = 'file' if maybe(r, 0.6) else r.choice(ERRS)
    link = {}
    for p in pool:
        x = r.random()
        if x < 0.1:
            link[p] = True
        elif x < 0.15:
            link[p] = r.choice(ERRS)
    home = r.choice(HOMES[plat])
    canon[home] = home if maybe(r, 0.85) else r.choice([home.swapcase(), home + ('\\' if plat == 0 else '/') + 'x'])
    strs = [p for p in pool if p]
    return {'e': kind, 'plat': plat, 'home': home, 'canon': canon, 'kind': kinds, 'link': link,
            'system': {p: 'sys' for p in strs if maybe(r, 0.04)}, 'sensitive': [p for p in strs if maybe(r, 0.04)],
            'broad': maybe(r, 0.7), 'data': r.choice(strs + ['/nowhere'])}


def clean(cs, p):
    """p is a plain folder: its own canonical, a folder, no link piece."""
    cs['canon'][p] = p
    cs['kind'].pop(p, None)
    cs['link'].pop(p, None)


def child(cs, root):
    sep = '\\' if cs['plat'] == 0 else '/'
    return root + ('' if root.endswith(sep) else sep) + 'x'


def display(r):
    return ''.join(r.choice(NAME_PARTS) for _ in range(r.choice([0, 1, 1, 2, 3, 4, 6, 9])))


def flags(r):
    k = r.choice([0, 0, 1, 2, 3, 7, 998, 999, 1000])
    out = [1] * k
    if k < 1000 and maybe(r, 0.8):
        out.append(r.choice([0, 0, 2]))
    if maybe(r, 0.1):
        out = [r.choice([0, 1, 1, 2]) for _ in range(r.randint(0, 12))]
    return out


def gen_case(r):
    kind = r.choices('KVFSORNM', weights=[8, 12, 20, 20, 8, 20, 7, 5])[0]
    if kind == 'M':
        return m_case(display(r), flags(r))
    cs = base_case(r, kind)
    pool = WIN if cs['plat'] == 0 else POSIX
    if kind == 'K':
        cs['a'], cs['b'] = r.choice(pool), r.choice(pool)
    elif kind in 'VO':
        cs['path'] = r.choice(pool + HOMES[cs['plat']])
    elif kind == 'F':
        cs['root'], cs['mine'], cs['nows'] = r.choice(pool), maybe(r, 0.6), maybe(r, 0.1)
        cs['path'] = r.choice(pool)
        if maybe(r, 0.5):
            cs['path'] = child(cs, cs['root'])
            if maybe(r, 0.6):
                clean(cs, cs['path'])
            else:
                v = variant(r, cs['path'], pool)
                if v is not None:
                    cs['canon'][cs['path']] = v
    elif kind == 'S':
        cs['root'] = r.choice(pool)
        if maybe(r, 0.5):
            clean(cs, cs['root'])
        cs['path'] = r.choice(pool)
        if maybe(r, 0.5):
            cs['path'] = child(cs, cs['root'])
            if maybe(r, 0.6):
                clean(cs, cs['path'])
    elif kind == 'R':
        cs['path'] = r.choice(pool)
        if maybe(r, 0.4) and cs['path'] != cs['home']:
            cs['canon'].pop(cs['path'], None)
        if maybe(r, 0.4):
            clean(cs, cs['path'])
    elif kind == 'N':
        cs['display'] = display(r)
    return cs


def m_case(name, fl):
    return {'e': 'M', 'plat': 2, 'home': '/h', 'canon': {'/r': '/r', '/h': '/h', '/d': '/d'}, 'kind': {}, 'link': {},
            'system': {}, 'sensitive': [], 'broad': True, 'data': '/d', 'display': name, 'flags': fl, 'folderRoot': '/r'}


def gen_cases():
    r = random.Random(args.seed)
    cases = [gen_case(r) for _ in range(args.random)]
    b = random.Random(args.seed + 1)

    def at(entry, plat, **kw):
        cs = base_case(b, entry, plat)
        cs.update(canon={h: h for h in HOMES[plat]}, kind={}, link={}, system={}, sensitive=[], broad=True,
                  data='/nowhere', home=HOMES[plat][0])
        for k, v in kw.items():
            if k in ('canon', 'kind', 'link'):
                cs[k].update(v)
            else:
                cs[k] = v
        return cs
    out = []
    for plat in (0, 1, 2):
        pool = WIN if plat == 0 else POSIX
        sep = '\\' if plat == 0 else '/'
        root = 'C:\\w' if plat == 0 else '/w'
        sub = root + sep + 'a'
        ok = {root: root, sub: sub}
        for p in pool:
            out.append(at('K', plat, a=p, b=sub))
            out.append(at('K', plat, a=root, b=p))
            out.append(at('V', plat, path=p, canon={p: p}))
            out.append(at('O', plat, path=p, canon={p: p}, broad=False))
            out.append(at('R', plat, path=p, canon={p: p}))
            out.append(at('R', plat, path=p))   # ENOENT branch, parent per pool
        # V / O: each fs error, notDir, root and home
        for e in ERRS:
            out.append(at('V', plat, path=sub, canon={sub: e}))
            out.append(at('V', plat, path=sub, canon={sub: sub}, kind={sub: e}))
            out.append(at('O', plat, path=sub, canon={sub: e}))
        out += [at('V', plat, path=sub, canon={sub: sub}, kind={sub: 'file'}),
                at('V', plat, path=HOMES[plat][0]),
                at('O', plat, path=sub, canon={sub: sub}, kind={sub: 'file'}),
                at('O', plat, path=sub, canon={sub: sub}), at('O', plat, path=sub, canon={sub: sub}, broad=False)]
        # F / S: one switch per refusal step, mine / delegation / no workspace
        steps = [{}, {'canon': {sub: sub.upper()}}, {'canon': {sub: sub.swapcase()}}, {'canon': {sub: root}},
                 {'kind': {sub: 'file'}}, {'link': {sub: True}}, {'link': {sub: True}, 'canon': {sub: sub.upper()}}]
        steps += [{'canon': {sub: e}} for e in ERRS] + [{'link': {sub: e}} for e in ERRS]
        steps += [{'kind': {sub: e}} for e in ERRS]
        for st in steps:
            for mine in (True, False):
                out.append(at('F', plat, root=root, path=sub, mine=mine, nows=False, canon={**ok, **st.get('canon', {})},
                              kind=st.get('kind', {}), link=st.get('link', {})))
            out.append(at('S', plat, root=root, path=sub, canon={**ok, **st.get('canon', {})}, kind=st.get('kind', {}),
                          link=st.get('link', {})))
        other = 'D:\\o' if plat == 0 else '/o'
        out += [at('F', plat, root=other, path=sub, mine=True, nows=False, canon=ok),
                at('F', plat, root=other, path=sub, mine=False, nows=False, canon=ok),
                at('F', plat, root=root, path=sub, mine=True, nows=True, canon=ok),
                at('F', plat, root='', path=sub, mine=True, nows=False, canon=ok),
                at('F', plat, root=root, path='rel', mine=True, nows=False, canon=ok)]
        rsteps = [{'canon': {root: e}} for e in ERRS] + [{'link': {root: e}} for e in ERRS]
        rsteps += [{'kind': {root: 'file'}}, {'canon': {root: root.upper()}}, {'canon': {root: root + 'x'}},
                   {'link': {root: True}}, {'link': {root: True}, 'canon': {root: root.upper()}}]
        rsteps += [{'kind': {root: e}} for e in ERRS]
        for st in rsteps:
            out.append(at('S', plat, root=root, path=sub, canon={**ok, **st.get('canon', {})}, kind=st.get('kind', {}),
                          link=st.get('link', {})))
        top = 'C:\\' if plat == 0 else '/'
        out += [at('S', plat, root=top, path=sub, canon={**ok, top: top}), at('S', plat, root='rel', path=sub, canon=ok),
                at('S', plat, root=HOMES[plat][0], path=sub, canon=ok)]
        # R: the ENOENT branch and each later step
        new = sub + sep + 'new'
        out += [at('R', plat, path=new, canon=ok), at('R', plat, path=new, canon=ok, link={sub: True}),
                at('R', plat, path=new, canon={**ok, sub: sub.upper()}), at('R', plat, path=new, canon=ok, kind={sub: 'file'}),
                at('R', plat, path=new, canon=ok, kind={new: 1}), at('R', plat, path=new, canon={**ok, new: new}),
                at('R', plat, path=new, canon={**ok, new: new}, link={new: True}),
                at('R', plat, path=new, canon={**ok, new: new.upper()}),
                at('R', plat, path=new, canon=ok, system={new: 'sys'}), at('R', plat, path=new, canon=ok, sensitive=[new]),
                at('R', plat, path=new, canon=ok, data=sub), at('R', plat, path=new, canon=ok, data=new + sep + 'deep'),
                at('R', plat, path=top, canon={top: top}), at('R', plat, path=top)]
        out += [at('R', plat, path=new, canon=ok, link={sub: e}) for e in ERRS]
        out += [at('R', plat, path=new, canon={**ok, new: new}, link={new: e}) for e in ERRS]
        out += [at('R', plat, path=new, canon={**ok, new: e}) for e in ERRS]
        out += [at('R', plat, path=new, canon={**ok, new: new}, kind={new: e}) for e in ERRS]
    # darwin /Volumes shapes on darwin and linux (tooWide is darwin only)
    for plat in (1, 2):
        for p in ['/Volumes', '/Volumes/', '/Volumes/Disk', '/Volumes/Disk/', '/volumes/disk', '/VOLUMES/x/', '/Volumes/Disk/x',
                  '/Volumesx', '/Volumes//', '/Volumes/é', '/Volume']:
            out.append(at('R', plat, path=p, canon={p: p}))
    # N / M boundaries
    names = ['', '.', '...', ' . ', 'a. .', 'con', 'CON', 'con.', 'con ', 'con.txt', 'CON.tar.gz', 'conx', 'con_', 'lpt9',
             'lpt0', 'LPT1.', 'com1.x', 'com', 'auxiliary', 'nul..', 'prn. txt', '\u212aon', 'c<o>n', 'co:n.txt', '<>:"/\\|?*',
             '\x00\x1f\x7f\x80\x9f', '\xa0', '\u2028a\u2029', 'e\u0301', 'é', '한글 이름', '\U0001F600.', 'İ', ' a ', 'a/b',
             'x' * 300, 'con' + '.' * 5]
    out += [{**m_case(n, []), 'e': 'N'} for n in names]
    for fl in ([], [0], [2], [1], [1, 0], [1, 2], [1] * 999, [1] * 999 + [0], [1] * 999 + [2], [1] * 1000, [1, 1, 2, 0]):
        for n in ('con', 'a', '', 'é'):
            out.append(m_case(n, fl))
    return cases + out


def manifest(root):
    root = Path(root)
    if root == ROOT:
        return MANIFEST
    m = root.parent / 'pruv.json'
    m.write_text(json.dumps({**json.loads(MANIFEST.read_text()), 'root': root.name}))
    return m


def build(backend, tag, root=None):
    root = root or ROOT
    out = WORK / tag
    out.mkdir(exist_ok=True)
    sol = g.compile_pruv('rs', str(root), str(out), backend, ['--manifest', str(manifest(root))])
    if sol['rc']:
        return None, sol['errors'] or sol['stderr']
    extra = []
    if sol['ll']:
        extra, err = g.build_llvm_objects(sol['ll'], 'wsfolder', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    # rs/llvm returns owned texts as PruvText, rs/rust as String
    owned = ('impl Bytes for sol::pruv_owned::PruvText { fn bytes_of(&self) -> &[u8] { self.as_slice() } }'
             if 'pub mod pruv_owned' in Path(sol['rs']).read_text() else '')
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs']).replace('@HAND@', str(HERE / 'hand'))
                       .replace('@OWNED@', owned))
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-3000:])
    return exe, None


# the verdicts each entry must reach in the spec column (README.md "Verdicts")
COVER = {
    'V': {'0', '31', '11', '12', '13', '14', '32'},
    'O': {'0', '31', '11', '12', '13', '14', '33'},
    'R': {'0', '34', '11', '12', '13', '14', '35', '36', '37', '38', '39', '40'},
    'F': {'0', '31', '1', '2', '3', '4', '5', '6', '7'},
    'S': {'0', '31', '32', '1', '2', '3', '4', '5', '6', '7', '21', '22', '23', '24', '25', '26'},
    'L': {str(k) for k in range(9)},
    'M': {'made', 'failed', 'tooMany'},
}


def kd_row(ts, kd2, sp):
    return 'KD-2' if ts != kd2 else 'KD-1' if kd2 != sp else None


def judged_cases():
    cases = gen_cases()
    (WORK / 'cases.json').write_text(json.dumps(cases))
    lair = lair_copy()
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.json')], capture_output=True,
                       text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-3000:])
    rows = [x.split('\t') for x in p.stdout.split('\n')[:-1]]
    assert len(rows) == len(cases), (len(rows), len(cases))
    (WORK / 'cases.txt').write_text('\n'.join(r[0] for r in rows) + '\n')
    seen = {k: set() for k in COVER}
    for cs, (_, _, _, sp) in zip(cases, rows):
        k = cs['e']
        if k in 'FS':
            code, lock = sp.split('|')[:2]
            seen[k].add(code)
            seen['L'].add(lock)
        elif k == 'M':
            n, tail = sp.split('|')
            seen['M'].add('tooMany' if n == '0' else 'made' if cs['flags'][int(n) - 1:int(n)] in ([], [0]) else 'failed')
        elif k in seen:
            seen[k].add(sp)
    missing = {k: sorted(v - seen[k]) for k, v in COVER.items() if v - seen[k]}
    kinds = {}
    for cs in cases:
        kinds[cs['e']] = kinds.get(cs['e'], 0) + 1
    print(f'judged: {len(cases)} cases {dict(sorted(kinds.items()))}; spec verdicts {({k: len(v) for k, v in seen.items()})}')
    assert not missing, f'coverage missing {missing}'
    return cases, rows


def compare(exe, cases, rows, lanes=('hand', 'pruv')):
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=600)
    if p.returncode:
        return None, p.stderr[-500:]
    got = p.stdout.split('\n')[:-1]
    assert len(got) == len(cases), (len(got), len(cases))
    diffs, kd = [], {}
    for cs, (facts, ts, kd2, sp), line in zip(cases, rows, got):
        h, s = line.split('\t')
        row = kd_row(ts, kd2, sp)
        if row:
            kd[row] = kd.get(row, 0) + 1
        for lane, val in (('hand', h), ('pruv', s)):
            if lane in lanes and val != sp:
                diffs.append((lane, sp, val, facts, cs))
    return (diffs, kd), None


def run_cases(cases, rows):
    failed = False
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        res, err = compare(exe, cases, rows)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        diffs, kd = res
        print(f'rs/{backend}: {len(cases)} cases, {len(diffs)} unexplained differences; judged by spec (ts != spec): {kd}')
        for d in diffs[:10]:
            print('  DIFF', str(d)[:900])
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (string edits of root.pruv)
MUTANTS = [
    ('enotdir_other', '  if err == 1 || err == 2 {\n    return 1;', '  if err == 1 {\n    return 1;'),
    ('notdir_missing', '  if !is_dir {\n    return 12;', '  if !is_dir {\n    return 11;'),
    ('home_root_ignored', '  if is_root || within(canon_key, home_key, platform) {', '  if within(canon_key, home_key, platform) {'),
    ('case_when_linked', '    if !linked && (crate::form::compare_paths(canonical, path, p)',
     '    if (crate::form::compare_paths(canonical, path, p)'),
    ('outside_any', '  if !within(root_key, canon_key, platform) {\n    return 7;',
     '  if !within(root_key, canon_key, 1) {\n    return 7;'),
    ('root_case_when_linked', '  if !root_linked && (crate::form::compare_paths(root_canonical, root, p)',
     '  if (crate::form::compare_paths(root_canonical, root, p)'),
    ('root_link_ignored', '  if root_linked || !crate::form::same_path(root_canonical, root, p) {',
     '  if !crate::form::same_path(root_canonical, root, p) {'),
    ('root_fix_plain', '    return w + 10;', '    return w + 11;'),
    ('parent_link_ignored', '    if parent_linked || !crate::form::same_path(parent_canonical, parent, p) {',
     '    if !crate::form::same_path(parent_canonical, parent, p) {'),
    ('parent_not_ok', '|| !parent_ok {', '{'),
    ('path_link_ignored', '    if path_linked || !crate::form::same_path(canonical, path, p) {',
     '    if !crate::form::same_path(canonical, path, p) {'),
    ('volume_any_platform', '  let volume: bool = p == crate::form::PathPlatform::Darwin && volume_path(canonical);',
     '  let volume: bool = volume_path(canonical);'),
    ('volume_trailing', '  return j == n || (j + 1 == n && canonical[j] == 47);', '  return j == n;'),
    ('system_secret', '  if system {\n    return 38;', '  if system {\n    return 39;'),
    ('dropped_2028', 'v == 8232 || ', ''),
    ('dropped_c1', '(v >= 127 && v <= 159)', '(v >= 128 && v <= 159)'),
    ('trim_keeps_space', '    if v != 46 && v != 32 {', '    if v != 46 {'),
    ('reserved_digit0', 'string_byte(out, 3) >= 49', 'string_byte(out, 3) >= 48'),
    ('reserved_any_ext', '(n > p && string_byte(out, p) != 46)', '(n > p && string_byte(out, p) == 32)'),
    ('reserved_case', 'let a: i64 = lower(string_byte(out, 0));', 'let a: i64 = string_byte(out, 0);'),
    ('fallback_name', '"folder"', '"foldex"'),
    ('next_skip_failed', '    if flags[k] != 1 {', '    if flags[k] == 0 {'),
    ('lock_case_moved', '  if code == 6 {\n    return 2;', '  if code == 6 {\n    return 3;'),
    ('lock_delegation', '  if !mine || !session_problem(code) {', '  if !session_problem(code) {'),
    ('broad_ignored', '  if !broad_ok {', '  if false {'),
    ('data_ignored', '  if data_overlap {', '  if false {'),
    ('candidate_one', '  if number != 1 {', '  if number != 0 {'),
    ('next_limit', '  if n >= 1000 {', '  if n >= 999 {'),
]
# not a mutant: dropping `parent == path` from folder_root_code's ENOENT check is equivalent (a path equal to its parse
# dir is a root, whose own canonical / stat already decided it) (README.md "Mutants")


def run_mutants(cases, rows):
    mdir = WORK / 'mutants'
    mdir.mkdir(exist_ok=True)
    results = []
    src = ROOT.read_text()
    for name, old, new in MUTANTS:
        assert src.count(old) == 1, name
        d = mdir / name
        d.mkdir(exist_ok=True)
        (d / 'root.pruv').write_text(src.replace(old, new))
        shutil.copy(HERE / 'form.pruv', d / 'form.pruv')
        exe, err = build('rust', f'mut_{name}', d / 'root.pruv')
        if err:
            code = err[0].get('code') if isinstance(err, list) and err and isinstance(err[0], dict) else str(err)[:60]
            status = f'rejected ({code})'
        else:
            res, rerr = compare(exe, cases, rows, lanes=('pruv',))
            status = 'detected (runner failed)' if rerr else f'detected ({len(res[0])} cases)' if res[0] else 'SURVIVED'
        results.append({'mutant': name, 'status': status})
        print(f'mutant {name}: {status}', flush=True)
    (WORK / 'mutants.json').write_text(json.dumps(results, indent=1))
    return any(r['status'] == 'SURVIVED' for r in results)


# ---------------------------------------------------------------- perf (smoke, loaded)
CELLS = [('name', 100000, 'L'), ('within', 100000, 'L'), ('next', 1000, 'M')]


def run_perf():
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); continue
        print(f'\nrs/{backend} perf, smoke, loaded (median ns over {args.rounds} rounds; ratio = Pruv / hand; allocs per round)')
        for cell, n, size in CELLS:
            p = subprocess.run([str(exe), 'perf', str(args.rounds), cell, str(n)], capture_output=True, text=True,
                               timeout=1800)
            if p.returncode:
                print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); break
            rows = {json.loads(x)['lane']: json.loads(x) for x in p.stdout.splitlines()}
            h, s = rows[f'{cell}_hand'], rows[f'{cell}_pruv']
            print(f"  {cell:<6} {size} n={n:<7} pruv {s['median_ns']:>12} hand {h['median_ns']:>12} "
                  f"ratio {s['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {s['allocs_per_round']}/{h['allocs_per_round']}"
                  f"{'' if s['check'] == h['check'] else '  CHECK MISMATCH'}", flush=True)


failed = False
if args.only in (None, 'cases', 'mutants'):
    cases, rows = judged_cases()
    if args.only in (None, 'cases'):
        failed |= run_cases(cases, rows)
    if args.only in (None, 'mutants'):
        failed |= run_mutants(cases, rows)
if args.only in (None, 'perf'):
    run_perf()
sys.exit(1 if failed else 0)
