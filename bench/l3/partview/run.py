"""LMAP-NT runner: generated cases (boundaries + random) judged by Node on src/backend/participant-view.ts at ec8f9b03
(with the path-compare.ts lines it calls), hand Rust and Pruv compared on rs/rust and rs/llvm; mutants of root.pruv; a
perf smoke (smoke, loaded) against hand.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]
       run.py --hand-only   (dev: judge the hand alone, @SOL@ = hand)"""
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, json, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path('/Users/spica4345/Projects/lair')
LAIR_COMMIT = 'ec8f9b03'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=3000)
ap.add_argument('--rounds', type=int, default=5)
ap.add_argument('--lair-copy', help='a folder holding src/backend/{participant-view,path-compare}.ts at LAIR_COMMIT')
ap.add_argument('--hand-only', action='store_true', help='dev: run the cases with the hand on both lanes')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand'

# The exact source line ranges judged (path, first, last, sha1 of the lines joined by \n, first 12 hex), each asserted
# against the file at LAIR_COMMIT: path-compare.ts comparableForm .. withinPath (76-108); participant-view.ts
# participantRelative .. participantState (6-41). Not loaded: imports and types, windowsForm / comparePaths.
PIECES = [
    ('src/backend/path-compare.ts', 76, 108, '0d2ec2c0fd45'),
    ('src/backend/participant-view.ts', 6, 41, '285acca35f3b'),
]

PRELUDE = r'''import { posix } from 'node:path';
let PLATFORM = 'darwin';
const process = { get platform() { return PLATFORM; } };
const isAbsolute = (p: string) => posix.isAbsolute(p);
const relative = (a: string, b: string) => posix.relative(a, b);
const sep = '/';
const windowsForm = (path: string): string | null => path;
const win32 = posix;'''

# spec.ts = lair.ts with the port's rules (README KD rows): KD-2 a relative root is outside (no cwd); KD-3 no NFC
# (darwin -> linux compare, LG-19).
SPEC_EDITS = [
    ('KD-2', '  const a = insideKey(root, platform), b = insideKey(path, platform);',
     "  if (!root.startsWith('/') || !path.startsWith('/')) return false;\n  const a = insideKey(root, platform), b = insideKey(path, platform);"),
    ('KD-3', "let PLATFORM = 'darwin';", "let PLATFORM = 'linux';"),
]


def source_text(path):
    if args.lair_copy:
        return (Path(args.lair_copy) / path).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{path}'], capture_output=True, text=True,
                          check=True).stdout


def lair_copy():
    """lair.ts (prelude + the judged lines as of LAIR_COMMIT), spec.ts (lair.ts + SPEC_EDITS)"""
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
    s = PRELUDE + '\n\n' + '\n\n'.join(parts) + '\nexport { participantRelative };\n'
    (dst / 'lair.ts').write_text(s)
    for _, old, new in SPEC_EDITS:
        assert s.count(old) == 1, old
        s = s.replace(old, new)
    (dst / 'spec.ts').write_text(s)
    return dst


# ---------------------------------------------------------------- cases
def hx(s):
    return s.encode('utf-8').hex() or '-'


def hex_list(items):
    return ','.join('k' + s.encode('utf-8').hex() for s in items) if items else '-'


E = '😀'
NFD = 'é'
SEGS = ['w', 'proj', '..', '.', '', 'a', 'x y', NFD, 'é', E, 'W', 'real', 'src', 'b.txt', '가나']
ROOT_LISTS = [['/w'], ['/w', '/real/w'], ['/'], ['/w/', '/x'], ['rel', '/w'], [''], ['/w/../v', '/w/./a'], ['/é'], ['/' + NFD],
              ['/W'], ['//w'], [], ['/w', '/w/sub'], ['/w/sub', '/w'], ['/real/w', '/w'], ['/w/..'], ['/w/a/..'], ['w']]
PATHS = ['/w/a', '/w', '/w/', '/w//', '/w/a/', '/w/./a', '/w/../w/a', '/w/../x', '/x', '/', 'a/b', '', 'rel/x', '/real/w/z',
         '/w/sub/q', '/wx/y', '/w/é', '/w/' + NFD, '/é/f', '/' + NFD + '/f', '/W/a', '/w/a b', '/w/' + E, '/w/가나/다',
         '/x/../w/q', '/w/a/..', '/w/a/../..', '/v/z', '/w/..', '/./w/a', '/w/sub', '/w/sub/', '//w/a', '/w/b.txt']


def r_path(r):
    p = r.choice(['/w', '/w/', '/real/w', '/', '/x', '//w/', '/w/sub', ''])
    p += '/'.join(r.choice(SEGS) for _ in range(r.randint(0, 4)))
    if r.random() < 0.15:
        p += '/'
    return p


def gen_cases():
    r = random.Random(args.seed)
    cases = []
    for roots in ROOT_LISTS:
        for path in PATHS:
            cases.append(dict(p='R', roots=hex_list(roots), path=hx(path)))
        cases.append(dict(p='K', roots=hex_list(roots), paths=hex_list(PATHS)))
        cases.append(dict(p='K', roots=hex_list(roots), paths=hex_list(PATHS[::-1])))
        cases.append(dict(p='K', roots=hex_list(roots), paths='-'))
    for _ in range(args.random):
        roots = r.choice(ROOT_LISTS) if r.random() < .5 else [r_path(r) for _ in range(r.randint(0, 3))]
        cases.append(dict(p='R', roots=hex_list(roots), path=hx(r_path(r))))
    for _ in range(args.random // 10):
        roots = r.choice(ROOT_LISTS) if r.random() < .5 else [r_path(r) for _ in range(r.randint(0, 3))]
        cases.append(dict(p='K', roots=hex_list(roots), paths=hex_list([r_path(r) for _ in range(r.randint(0, 12))])))
    # a long path, a long root list
    cases.append(dict(p='R', roots=hex_list(['/w']), path=hx('/w/' + 'ab/' * 3000 + 'z')))
    cases.append(dict(p='R', roots=hex_list(['/w/' + 'ab/' * 3000]), path=hx('/w/' + 'ab/' * 3000 + 'z')))
    # participantState cut: every count x limit around the boundary, plus negatives and huge limits
    for n in [0, 1, 2, 3, 5, 10]:
        for limit in [-3, -1, 0, 1, 2, 3, 4, 5, 6, 9, 10, 11, 100]:
            cases.append(dict(p='C', n=n, limit=limit))
    for chosen in (0, 1):
        for project in (0, 1):
            cases.append(dict(p='E', chosen=chosen, project=project))
    return cases


ORDER = {'R': 'roots path', 'K': 'roots paths', 'C': 'n limit', 'E': 'chosen project'}


def harness_line(cs):
    return ' '.join([cs['p']] + [str(cs[k]) for k in ORDER[cs['p']].split()])


OUTIMPL = 'impl Bytes for sol::pruv_owned::PruvOwned<u8> { fn bytes(&self) -> &[u8] { self.as_slice() } }'


def manifest(root):
    root = Path(root)
    if root == ROOT:
        return MANIFEST
    m = root.parent / 'pruv.json'
    m.write_text(json.dumps({**json.loads(MANIFEST.read_text()), 'root': root.name}))
    return m


def build(backend, tag, root=None):
    """root: optional mutant root.pruv (its folder gets form.pruv). Returns (exe, err)."""
    out = WORK / tag
    out.mkdir(exist_ok=True)
    if args.hand_only:
        sol = {'rs': str(out / 'hand_sol.rs'), 'll': None}
        Path(sol['rs']).write_text(f'#[path = "{HAND}/form.rs"] mod form;\n' + (HAND / 'partview.rs').read_text()
                                   .replace('use super::form;', ''))
    else:
        root = root or ROOT
        if root != ROOT:
            shutil.copy(HERE / 'form.pruv', Path(root).parent / 'form.pruv')
        sol = g.compile_pruv('rs', str(root), str(out), backend, ['--manifest', str(manifest(root))])
        if sol['rc']:
            return None, sol['errors'] or sol['stderr']
    extra = []
    if sol['ll']:
        extra, err = g.build_llvm_objects(sol['ll'], 'partview', str(out))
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
    diffs, kd = [], {}
    for cs, e, line in zip(cases, expect, got):
        h, s = line.split('\t')
        ts, want = e.split('\t')
        if ts != want:
            kd[cs['p']] = kd.get(cs['p'], 0) + 1
        res = {'hand': h, 'pruv': s}
        for lane in lanes:
            if res[lane] != want:
                diffs.append((lane, cs, want, res[lane]))
    return (diffs, kd), None


def unhex(h):
    return '' if h == '-' else bytes.fromhex(h).decode('utf-8')


def show(cs):
    out = {}
    for k, v in cs.items():
        if isinstance(v, str) and k != 'p':
            v = [unhex(x[1:] or '-') for x in v.split(',')] if v.startswith('k') else unhex(v)
        out[k] = v
    return out


def run_cases(cases, expect):
    failed = False
    per = {}
    for cs in cases:
        per[cs['p']] = per.get(cs['p'], 0) + 1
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
            by[f"{lane}:{cs['p']}"] = by.get(f"{lane}:{cs['p']}", 0) + 1
        print(f'rs/{backend}: {len(cases)} cases {per}, {len(diffs)} unexplained differences {by}; '
              f'lair.ts != spec.ts (KD) on {sum(kd.values())} cases {kd}', flush=True)
        for lane, cs, want, got in diffs[:12]:
            print('  DIFF', lane, str(show(cs))[:400], '\n    want', want[:200], '\n    got ', got[:200])
        failed |= bool(diffs)
        if args.hand_only:
            break
    return failed


# ---------------------------------------------------------------- mutants
# (name, old, new): each old text is in root.pruv once.
MUTANTS = [
    ('root_must_be_absolute', 'if e > start && roots[start] == 47 && e - start <= MAX_KEY {', 'if e > start && e - start <= MAX_KEY {'),
    ('allow_same', 'within_key(key, path_key, false,\x00            if len(key) < len(path_key) {', 'within_key(key, path_key, true,\x00            if len(key) <= len(path_key) {'),
    ('slash_offset', '            return len(key) + 1;', '            return len(key);'),
    ('second_root_start', '      start = e;\n    }\n    k = k + 1;', '    }\n    k = k + 1;'),
    ('cut_off_by_one', '  if turn_count - limit > 0 {\n    return turn_count - limit;', '  if turn_count - limit > 1 {\n    return turn_count - limit;'),
    ('keep_dropped', '          keep = 1;', '          keep = 0;'),
    ('has_view_or', '  return has_chosen && has_project;', '  return has_chosen || has_project;'),
    ('path_not_absolute', '      if e > start && paths[start] == 47 && e - start <= MAX_KEY {', '      if e > start && e - start <= MAX_KEY {'),
]


def run_mutants(cases, expect):
    mdir = WORK / 'mutants'
    mdir.mkdir(exist_ok=True)
    results = []
    src = ROOT.read_text()
    for name, old, new in MUTANTS:
        text = src
        for o, n in zip(old.split('\x00'), new.split('\x00')):
            assert text.count(o) == 1, name
            text = text.replace(o, n)
        d = mdir / name
        d.mkdir(exist_ok=True)
        (d / 'root.pruv').write_text(text)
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
        for cell in ['keep_l', 'keep_m', 'rel_m', 'cut']:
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
    """the fn names of root.pruv and the hand, in file order (same pieces, same order)"""
    pat = re.compile(r'^(?:pub )?fn (\w+)', re.M)
    pv, hd = pat.findall(ROOT.read_text()), pat.findall((HAND / 'partview.rs').read_text())
    print(f'structure: {len(pv)} fns in root.pruv, {len(hd)} in hand, '
          + ('same names in the same order' if pv == hd else f'DIFFER {pv} != {hd}'))
    return pv != hd


failed = False if args.hand_only else check_structure()
if args.only in (None, 'cases', 'mutants'):
    cases, expect = judged_cases()
    if args.only in (None, 'cases'):
        failed |= run_cases(cases, expect)
    if args.only in (None, 'mutants') and not args.hand_only:
        failed |= run_mutants(cases, expect)
if args.only in (None, 'perf'):
    run_perf()
sys.exit(1 if failed else 0)
