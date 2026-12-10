"""LMAP-NT / LMAP-AAQ runner: generated cases (fixed + boundaries + random) judged by Node on the Lair source at
LAIR_COMMIT, hand Rust and Pruv compared on rs/rust and rs/llvm; mutants of root.pruv; structure check; perf smoke
cells against hand with memory.
usage: run.py [--only cases|mutants|structure|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]
       run.py --hand-only   (dev: judge the hand alone, @SOL@ = hand)
The Lair repo is $LAIR_REPO (default ~/Projects/lair)."""
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, json, os, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path(os.environ.get('LAIR_REPO', Path.home() / 'Projects/lair'))
LAIR_COMMIT = 'dc75b4738'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'structure', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=3000)
ap.add_argument('--rounds', type=int, default=21)
ap.add_argument('--lair-copy', help='a folder holding src/backend/{participant-view,path-compare}.ts at LAIR_COMMIT')
ap.add_argument('--hand-only', action='store_true', help='dev: run the cases with the hand on both lanes')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand'

# The judged Lair lines, cut by number and checked by sha256 (of the lines joined by '\n', no final newline), so a
# different file cannot pass: src/backend/path-compare.ts 76-108 (comparableForm, insideKey, withinPath);
# src/backend/participant-view.ts 6-41 (participantRelative, participantTurn, participantState). Not loaded: imports and
# types, windowsForm / comparePaths.
RANGES = [
    ('src/backend/path-compare.ts', 76, 108, 'd0c0c2afc62f0b7f38fed5316f41bc4b45af6aed07689f2ae78247bc23237a19'),
    ('src/backend/participant-view.ts', 6, 41, '3af1b6f1c8b1f16c6fcb15773a4b5d7278f189d62c5cb9c0377279defed31a35'),
]

PRELUDE = r'''import { posix } from 'node:path';
let PLATFORM = 'darwin';
const process = { get platform() { return PLATFORM; } };
const isAbsolute = (p: string) => posix.isAbsolute(p);
const relative = (a: string, b: string) => posix.relative(a, b);
const sep = '/';
const windowsForm = (path: string): string | null => path;
const win32 = posix;'''

# spec.ts = lair.ts with the port's rules (README KD rows): KD-2 a relative root is outside (no cwd), a guard inserted
# before path-compare.ts line KD2_LINE; KD-3 no NFC (darwin -> linux compare, LG-19), an edit of the prelude.
KD2_LINE = 106
KD2_GUARD = "  if (!root.startsWith('/') || !path.startsWith('/')) return false;"
KD3 = ("let PLATFORM = 'darwin';", "let PLATFORM = 'linux';")


def source_text(path):
    if args.lair_copy:
        return (Path(args.lair_copy) / path).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{path}'], capture_output=True, text=True,
                          check=True).stdout


def lair_copy():
    """lair.ts (prelude + the judged lines as of LAIR_COMMIT), spec.ts (lair.ts + the KD edits)"""
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    parts, spec_parts = [], []
    for path, first, last, digest in RANGES:
        lines = source_text(path).split('\n')[first - 1:last]
        w = '\n'.join(lines)
        assert hashlib.sha256(w.encode()).hexdigest() == digest, (path, first, last)
        print(f'source: {path} {first}-{last} ({last - first + 1} lines) match {LAIR_COMMIT} (number, sha256)')
        parts.append(w)
        if path.endswith('path-compare.ts'):
            lines.insert(KD2_LINE - first, KD2_GUARD)
        spec_parts.append('\n'.join(lines))
    tail = '\nexport { participantRelative };\n'
    (dst / 'lair.ts').write_text(PRELUDE + '\n\n' + '\n\n'.join(parts) + tail)
    assert PRELUDE.count(KD3[0]) == 1
    (dst / 'spec.ts').write_text(PRELUDE.replace(*KD3) + '\n\n' + '\n\n'.join(spec_parts) + tail)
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


def fixed_cases():
    """inputs the random generators rarely or never make (LMAPWXWY-T1)"""
    R = lambda roots, path: dict(p='R', roots=hex_list(roots), path=hx(path))
    K = lambda roots, paths: dict(p='K', roots=hex_list(roots), paths=hex_list(paths))
    out = []
    for code in range(32):
        ch = chr(code)
        root = '/w' + ch + 'r'
        out.append(R(['/w'], '/w/a' + ch + 'b/c'))
        out.append(R([root], root + '/f' + ch))
        out.append(K([root, '/w'], [root + '/f', '/w/' + ch, '/w' + ch + '/f', ch, '/' + ch]))
    some = ['/w', '/w/', '/w/a', '/', '/..', '/w/..', '/w/../..', '/w/../../w/a', '/../w/a', 'w/a', 'a', '', './w/a']
    for roots in [[], ['/w'], ['/'], ['/..'], ['/w/../..'], ['w'], ['./w'], [''], ['w', '/w']]:
        out += [R(roots, p) for p in some]
        out += [K(roots, some), K(roots, []), K(roots, ['/w/a'])]
    # KD-3: the same name composed and decomposed (written as escapes: the NFD constant above holds the composed bytes)
    nfc, nfd = '\u00e9', 'e\u0301'
    for root_name, path_name in [(nfc, nfd), (nfd, nfc), (nfd, nfd), (nfc, nfc)]:
        out.append(R(['/' + root_name], '/' + path_name + '/f'))
    for n in [0, 1, 7]:
        for limit in sorted({0, -1, -1000000000, n - 1, n, n + 1, 1000000000}):
            out.append(dict(p='C', n=n, limit=limit))
    return out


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
    fixed = fixed_cases()
    print(f'cases: {len(cases)} from the LMAP-NT generators (none dropped), {len(fixed)} fixed cases added')
    return cases + fixed


ORDER = {'R': 'roots path', 'K': 'roots paths', 'C': 'n limit', 'E': 'chosen project'}


def harness_line(cs):
    return ' '.join([cs['p']] + [str(cs[k]) for k in ORDER[cs['p']].split()])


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
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs']).replace('@HAND@', str(HAND)))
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
    ('root_must_be_absolute', 'if len(root) > 0 && root[0] == 47 && len(root) <= MAX_KEY {', 'if len(root) > 0 && len(root) <= MAX_KEY {'),
    ('allow_same', 'within_key(key, path_key, false,\x00          if n < len(path_key) {', 'within_key(key, path_key, true,\x00          if n <= len(path_key) {'),
    ('slash_offset', 'return Some(n + 1);', 'return Some(n);'),
    ('first_root_only', 'while k < len(roots)\n', 'while k < len(roots) && k < 1\n'),
    ('cut_off_by_one', '  if cut > 0 {', '  if cut > 1 {'),
    ('keep_dropped', 'Some(at) => { keep = true; }', 'Some(at) => { keep = false; }'),
    ('has_view_or', '  return has_chosen && has_project;', '  return has_chosen || has_project;'),
    ('path_not_absolute', 'if len(p) > 0 && p[0] == 47 && len(p) <= MAX_KEY {', 'if len(p) > 0 && len(p) <= MAX_KEY {'),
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


# ---------------------------------------------------------------- perf (smoke)
def memory(exe, cell, lane):
    """allocations and peak heap of one run of a lane, and the max RSS (KB) of that process"""
    p = subprocess.Popen([str(exe), 'mem', cell, lane], stdout=subprocess.PIPE, text=True)
    out = p.stdout.read()
    _, status, usage = os.wait4(p.pid, 0)
    p.returncode = os.waitstatus_to_exitcode(status)
    assert p.returncode == 0, (cell, lane, p.returncode)
    rss = usage.ru_maxrss // 1024 if sys.platform == 'darwin' else usage.ru_maxrss
    return {**json.loads(out), 'rss_kb': rss}


def run_perf():
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); continue
        print(f'\nrs/{backend} perf (smoke; hand and Pruv alternating, median ns per round over {args.rounds} rounds; '
              f'ratio = Pruv / hand; Pruv/hand allocs, peak heap bytes, max RSS KB)')
        for cell in ['keep_l', 'keep_m', 'rel_m', 'cut']:
            p = subprocess.run([str(exe), 'perf', str(args.rounds), cell], capture_output=True, text=True, timeout=3600)
            if p.returncode:
                print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); break
            rows = {j['lane']: j for j in map(json.loads, p.stdout.splitlines())}
            j, h = rows['pruv'], rows['hand']
            mp, mh = memory(exe, cell, 'pruv'), memory(exe, cell, 'hand')
            print(f"  {j['cell']:<14} n={j['n']:<8} pruv {j['median_ns']:>10} hand {h['median_ns']:>10} "
                  f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {mp['allocs']}/{mh['allocs']} "
                  f"heap {mp['peak_heap']}/{mh['peak_heap']} rss {mp['rss_kb']}/{mh['rss_kb']}"
                  f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}", flush=True)


# ---------------------------------------------------------------- structure
# form.pruv fns that stand for a std call in the hand (str::eq_ignore_ascii_case).
STD_EQUIV = ('fold_eq', 'eq_ignore_ascii_case')


def check_structure():
    """root.pruv + form.pruv against hand/partview.rs + hand/form.rs: the same fns and the same types (structs / enums
    with their member names) in file order, and per fn the same count of loops, vector reservations and pushes."""
    hand = ''.join(re.sub(r'//[^\n]*', '', (HAND / f).read_text()) for f in ('partview.rs', 'form.rs'))
    root = ''.join(re.sub(r'(?m)^\s*//[^\n]*', '', (HERE / f).read_text()) for f in ('root.pruv', 'form.pruv'))

    def fns(src):
        return re.findall(r'^(?:pub )?fn (\w+)', src, re.M)

    def types(src):
        out = []
        for kind, name, body_ in re.findall(r'^(?:pub )?(struct|enum) (\w+) \{(.*?)\}', src, re.M | re.S):
            out.append((kind, name, tuple(re.sub(r'^pub ', '', m.strip()).split(':')[0] for m in body_.split(',') if m.strip())))
        return out

    def bodies(src):
        return [(m.group(1), src[m.start():src.index('\n}\n', m.start())]) for m in re.finditer(r'^(?:pub )?fn (\w+)', src, re.M)]

    diffs = 0
    hf, rf = fns(hand), [f for f in fns(root) if f not in STD_EQUIV]
    if hf != rf:
        diffs += 1
        print(f'fns differ: hand {hf}\n  root {rf}')
    ht, rt = types(hand), types(root)
    if ht != rt:
        diffs += 1
        print(f'types differ: hand {ht}\n  root {rt}')
    rb = [b for b in bodies(root) if b[0] not in STD_EQUIV]
    for (name, hb), (_, pb) in zip(bodies(hand), rb):
        h = tuple(len(re.findall(p, hb)) for p in (r'\bwhile ', r'Vec::with_capacity\(', r'(?:spans|out)\.push\(S|\bout\.push\(keep'))
        r = tuple(len(re.findall(p, pb)) for p in (r'\bwhile ', r'vec_reserve::', r'vec_push::'))
        if h != r:
            diffs += 1
            print(f'  {name}: hand loops/reservations/pushes {h}, root {r}')
    print(f'structure diff vs hand: {diffs} ({len(hf)} fns, {len(ht)} types; std equivalents in form.pruv only: {", ".join(STD_EQUIV)})')
    return bool(diffs)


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
