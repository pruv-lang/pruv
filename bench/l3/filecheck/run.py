"""LMAP-NV runner: generated cases (boundaries + random) judged by Node on src/backend/session-file-checks.ts at ec8f9b03,
hand Rust and Pruv compared on rs/rust and rs/llvm; mutants of root.pruv; a perf smoke (smoke, loaded) against hand.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import os
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, json, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = 'ec8f9b03'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=1500)
ap.add_argument('--rounds', type=int, default=5)
ap.add_argument('--lair-copy', help='a folder holding src/backend/session-file-checks.ts at LAIR_COMMIT')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand'

# The exact source line ranges judged (path, first, last, sha1 of the lines joined by \n, first 12 hex), each asserted
# against the file at LAIR_COMMIT: the concurrency const (14), checkSessionFileItems (16-65), placeFileItems with its
# doc comment skipped (71-90). Not loaded: the imports and doc comments.
PIECES = [
    ('src/backend/session-file-checks.ts', 14, 14, '485aec3d9f65'),
    ('src/backend/session-file-checks.ts', 16, 65, '857305a04911'),
    ('src/backend/session-file-checks.ts', 71, 90, '12645babd96c'),
]

PRELUDE = r'''import { posix, win32 } from 'node:path';
export const hooks: any = { sep: '/', inRoot: false, outsideProject: false, info: null, errno: undefined, readCode: undefined, sensitive: false, stateOk: true };
Object.defineProperty(globalThis, 'sep', { get: () => hooks.sep, configurable: true });
const flavor = () => hooks.sep === '/' ? posix : win32;
const dirname = (p: string) => flavor().dirname(p);
const relative = (a: string, b: string) => flavor().relative(a, b);
const tmpdir = () => '/private/tmp';
const fsConstants = { R_OK: 4 };
const wire = (key: string) => key;
const within = (_root: string, _path: string) => hooks.inRoot;
const sensitivePath = (_path: string, _opts: unknown) => hooks.sensitive;
const pathState = async (_path: string, _a: unknown, _b: unknown): Promise<string> => hooks.stateOk ? 'ok' : 'link';
const withinPath = (root: string, path: string) => path === root || path.startsWith(root.endsWith(hooks.sep) ? root : root + hooks.sep);
const mapLimit = async <T>(items: T[], _limit: number, fn: (item: T) => Promise<void>) => { for (const item of items) await fn(item); };
const realpath = async (path: string) => path;
const lstat = async (path: string): Promise<any> => {
  if (path === '/d') return {};
  if (!hooks.info) { const e: any = new Error('lstat'); e.code = hooks.errno; throw e; }
  return { isFile: () => hooks.info.file, isSymbolicLink: () => hooks.info.link, mtime: { toISOString: () => 't' }, size: 7 };
};
const access = async (_path: string, _mode: number) => { if (hooks.readCode) { const e: any = new Error('access'); e.code = hooks.readCode; throw e; } };'''


def source_text(path):
    if args.lair_copy:
        return (Path(args.lair_copy) / path).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{path}'], capture_output=True, text=True,
                          check=True).stdout


def lair_copy():
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    parts = []
    for path, first, last, h in PIECES:
        w = '\n'.join(source_text(path).split('\n')[first - 1:last])
        got = hashlib.sha1(w.encode()).hexdigest()[:12]
        assert got == h, (path, first, last, got)
        print(f'source: {path} {first}-{last} ({last - first + 1} lines) match {LAIR_COMMIT} (sha1 {h})')
        parts.append(w)
    s = PRELUDE + '\n\n' + '\n\n'.join(parts) + '\n'
    (dst / 'lair.ts').write_text(s)
    (dst / 'spec.ts').write_text(s)
    return dst


# ---------------------------------------------------------------- cases
def hx(s):
    return s.encode('utf-8').hex() or '-'


def vcase(flags, err, rerr):
    return dict(p='V', flags=flags, err=err, rerr=rerr)


def lcase(root, folder, sep):
    return dict(p='L', root=hx(root), folder=hx(folder), sep=sep)


def gen_cases():
    r = random.Random(args.seed)
    cases = []
    # V: every packed input. Bits 0-5, 12-15 are always free (kind_attachment and kind_result are exclusive); has_info
    # (bit 6) selects: no info -> every raw lstat error (is_file / is_link are meaningless), info -> every raw access error.
    for low in range(64):
        for high in range(16):
            kind_att, kind_res = low & 2, high & 8
            if kind_att and kind_res:
                continue
            base = low | (high << 12)
            for err in range(7):
                cases.append(vcase(base, err, 0))
            for fl in range(4):
                for rerr in range(4):
                    cases.append(vcase(base | 64 | (fl << 7), 0, rerr))
    # L: posix roots x folders, then windows separators
    roots = ['/r', '/', '/a b/é', '']
    folders = ['/r', '/r/x', '/r/x/y/z', '/other', '/private/tmp', '/private/tmp/q', '/tmp', '/tmp/a/b', '/rx', '/r/x😀/y',
               '/', '/a b/é', '/a b/é/s t/😀']
    for root in roots:
        for folder in folders:
            cases.append(lcase(root, folder, '1'))
    wroots = ['C:\\r', 'C:\\', 'C:\\a b\\é', '']
    wfolders = ['C:\\r', 'C:\\r\\a', 'C:\\r\\a\\b\\c', 'D:\\x', 'C:\\rx', 'C:\\', 'C:\\a b\\é\\😀\\z', '/private/tmp']
    for root in wroots:
        for folder in wfolders:
            cases.append(lcase(root, folder, '0'))
    pool = ['a', 'b c', 'é', '😀', 'x' * 30, 'tmp']
    for _ in range(args.random):
        sep = r.choice(['1', '1', '0'])
        s = '/' if sep == '1' else '\\'
        top = 'C:' if sep == '0' else ''
        def path():
            segs = [r.choice(pool) for _ in range(r.randint(0, 5))]
            return top + s + s.join(segs) if segs else (top + s if sep == '0' or r.random() < .5 else top + s + 'a')
        root = path() if r.random() < .8 else ''
        if root and root != top + s and r.random() < .0:
            root += s
        base = root if root.endswith(s) else root + s
        folder = (base + s.join(r.choice(pool) for _ in range(r.randint(0, 4)))) if root and r.random() < .6 else path()
        if folder.endswith(s) and folder != top + s:
            folder = folder.rstrip(s) or top + s
        cases.append(lcase(root, folder, sep))
    return cases


def harness_line(cs):
    if cs['p'] == 'V':
        return f"V {cs['flags']} {cs['err']} {cs['rerr']}"
    return f"L {cs['root']} {cs['folder']} {cs['sep']}"


OUTIMPL = 'impl Bytes for sol::pruv_owned::PruvText { fn bytes(&self) -> &[u8] { self.as_slice() } }'


def build(backend, tag, root=None):
    out = WORK / tag
    out.mkdir(exist_ok=True)
    root = root or ROOT
    man = MANIFEST
    if root != ROOT:
        man = Path(root).parent / 'pruv.json'
        man.write_text(json.dumps({**json.loads(MANIFEST.read_text()), 'root': Path(root).name}))
    sol = g.compile_pruv('rs', str(root), str(out), backend, ['--manifest', str(man)])
    if sol['rc']:
        return None, sol['errors'] or sol['stderr']
    extra = []
    if sol['ll']:
        extra, err = g.build_llvm_objects(sol['ll'], 'filecheck', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs']).replace('@HAND@', str(HAND)).replace('@OUTIMPL@', OUTIMPL if sol['ll'] else ''))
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
    (WORK / 'cases.txt').write_text('\n'.join(harness_line(cs) for cs in cases) + '\n')
    return cases, expect


def compare(exe, cases, expect, lanes=('hand', 'pruv')):
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=1800)
    if p.returncode:
        return None, p.stderr[-500:]
    got = p.stdout.split('\n')[:-1]
    assert len(got) == len(cases)
    diffs, kd = [], 0
    for cs, e, line in zip(cases, expect, got):
        h, s = line.split('\t')
        ts, want = e.split('\t')
        kd += ts != want
        res = {'hand': h, 'pruv': s}
        for lane in lanes:
            if res[lane] != want:
                diffs.append((lane, cs, want, res[lane]))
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
        by = {}
        for lane, cs, _, _ in diffs:
            by[lane] = by.get(lane, 0) + 1
        print(f'rs/{backend}: {len(cases)} cases, {len(diffs)} unexplained differences {by}; lair.ts != spec.ts on {kd} cases', flush=True)
        for lane, cs, want, got in diffs[:8]:
            print('  DIFF', lane, str(cs)[:300], '\n    want', want[:300], '\n    got ', got[:300])
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants
MUTANTS = [
    ('restart_ignored', 'let outside: bool = !for_restart && !(kind', 'let outside: bool = !(kind'),
    ('copy_not_exempt', '!(kind_attachment && mode_copy) && !(root_known', '!(root_known'),
    ('root_unknown_ignored', '!(root_known && (in_root || outside_project))', '!(in_root || outside_project)'),
    ('link_available', 'has_info && info_is_file && !info_is_link;', 'has_info && info_is_file;'),
    ('missing_is_denied', '} else if errno == 2 {\n      problem = 2;', '} else if errno == 2 {\n      problem = 1;'),
    ('read_denied_stays_available', 'available = false;\n    problem = 1;', 'problem = 1;'),
    ('generated_not_exempt', 'if !via_generated {', 'if true {'),
    ('copied_checked', 'if available && !copied {', 'if available {'),
    ('sensitive_stays_available', 'if sensitive {\n        available = false;\n        note = 1;', 'if sensitive {\n        note = 1;'),
    ('state_ignored', '} else if outside && !path_state_ok {', '} else if false {'),
    ('outside_note_dropped', '} else if outside {\n        note = 2;', '} else if false {\n        note = 2;'),
    ('copied_note_always', '} else if outside && available {', '} else if available {'),
    ('size_without_result', 'if available && kind_result {', 'if available {'),
    ('mtime_needs_available', 'if has_info {\n    code = code + 32;', 'if available {\n    code = code + 32;'),
    ('inside_ignores_within', '(bits & 1) != 0 && (bits & 2) != 0', '(bits & 1) != 0'),
    ('inside_also_temporary', 'if inside {\n    return 1;', 'if inside {\n    return 3;'),
    ('relative_keeps_slash', 'root[len(root) - 1] != sep {\n    start = start + 1;', 'root[len(root) - 1] != sep {\n    start = start + 0;'),
    ('backslash_kept', 'if folder[k] == 92 && sep_is_slash == 0 {', 'if folder[k] == 92 && false {'),
    ('sep_swapped', 'let mut sep: i64 = 92;', 'let mut sep: i64 = 47;'),
    ('outside_folder_dropped', 'if inside == 0 {\n    return string_from(folder);', 'if inside == 0 {\n    return string_new();'),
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
            code = err[0].get('code') if isinstance(err, list) and err else str(err)[:60]
            status = f'rejected ({code})'
        else:
            res, rerr = compare(exe, cases, expect, lanes=('pruv',))
            status = 'detected (runner failed)' if rerr else f'detected ({len(res[0])} cases)' if res[0] else 'SURVIVED'
        results.append({'mutant': name, 'status': status})
        print(f'mutant {name}: {status}', flush=True)
    (WORK / 'mutants.json').write_text(json.dumps(results, indent=1))
    return any(r['status'] == 'SURVIVED' for r in results)


# ---------------------------------------------------------------- perf
def run_perf():
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); continue
        rows = {}
        for cell in ['verdict_l', 'place_m', 'tiny']:
            p = subprocess.run([str(exe), 'perf', str(args.rounds), cell], capture_output=True, text=True, timeout=3600)
            if p.returncode:
                print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); break
            for line in p.stdout.splitlines():
                j = json.loads(line)
                rows[(j['lane'], j['n'])] = j
        print(f'\nrs/{backend} perf, smoke, loaded (median ns per round over {args.rounds} rounds; ratio = Pruv / hand; allocs per round)')
        for (lane, n), j in rows.items():
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                print(f"  {lane[:-5]:<22} {n:<12} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']}"
                      f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}", flush=True)


def check_structure():
    pat = re.compile(r'^(?:pub )?fn (\w+)', re.M)
    pv, hd = pat.findall(ROOT.read_text()), pat.findall((HAND / 'filecheck.rs').read_text())
    print(f'structure: {len(pv)} fns in root.pruv, {len(hd)} in hand, '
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
    run_perf()
sys.exit(1 if failed else 0)
