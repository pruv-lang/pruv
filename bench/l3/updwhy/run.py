"""LMAP-CU runner: generated `why` values (boundaries + random) judged by Node on the Lair source at 17101ad5
(src/logic/update-why.ts l3-37, src/shared/app-update.ts l6-60), hand Rust and Pruv compared on rs/rust and rs/llvm;
mutants of root.pruv; a structure check; perf smoke cells against hand (update_why_text over generated chains of all
codes, depth 1-4, 10% bad shapes; M = 10,000 calls with 16-byte args, L = 1,000,000 calls with 1,024-byte args).
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--cells M,L] [--lair-copy DIR]
          [--no-verify] [--mutants a:b]"""
import os
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, json, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = '17101ad5'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=4000)
ap.add_argument('--rounds', type=int, default=11)
ap.add_argument('--cells', default='M,L', help='perf cells')
ap.add_argument('--lair-copy', help='a folder holding the SOURCES files at LAIR_COMMIT (lanes without the Lair repo)')
ap.add_argument('--mutants', help='a slice a:b of MUTANTS')
ap.add_argument('--no-verify', action='store_true', help='pass --no-verify to pruvc')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/updwhy.rs'

# The judged lines at LAIR_COMMIT per file: (line count, [(first line, last line, sha256 prefix of the lines joined by
# '\n' plus a final '\n', the first line's start)]). Each range is asserted by number, text and hash.
SOURCES = {
    'src/shared/app-update.ts': (120, [(6, 60, '7352473449b66742', 'export const UPDATE_WHY_PARAMS = {')]),
    'src/logic/update-why.ts': (38, [(3, 37, 'c7139022003a6918', 'const MAX_DEPTH = 3;')]),
}


def source_text(f):
    if args.lair_copy:
        return (Path(args.lair_copy) / f).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{f}'], capture_output=True, text=True,
                          check=True).stdout


def lair_copy():
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    parts, count = [], 0
    for f, (n, ranges) in SOURCES.items():
        lines = source_text(f).split('\n')
        assert len(lines) == n, (f, len(lines))
        for a, b, h, first in ranges:
            w = '\n'.join(lines[a - 1:b])
            assert lines[a - 1].startswith(first), (f, a, lines[a - 1][:60])
            assert hashlib.sha256((w + '\n').encode()).hexdigest()[:16] == h, (f, a, b)
            parts.append(w)
            count += b - a + 1
    print(f'source: {count} lines in {sum(len(r) for _, r in SOURCES.values())} ranges of {len(SOURCES)} files match '
          f'{LAIR_COMMIT} (number, first line, hash)')
    # update-why.ts l1 (the import of UPDATE_WHY_PARAMS) is not copied: the table is in the same copy
    text = '\n\n'.join(parts) + '\n'
    (dst / 'lair.ts').write_text(text)
    return dst, text


# ---------------------------------------------------------------- cases (JSON texts of `why`)
TEXTS = ['', 'a', ' ', '|', '=', '|r=x', '😀', '표 60행', '\n', '"q"\\', '\x00', 'é', '__proto__', 'settingsPanels']
UNKNOWN = ['__proto__', 'toString', 'constructor', 'hasOwnProperty', 'valueOf', '', 'AppStillRunning',
           'appStillRunning ', 'failedkept', 'r', 'a']


def table(lair_text):
    """UPDATE_WHY_PARAMS from the copy: {code: [names]} in table order"""
    t = {}
    for code, names in re.findall(r"^  (\w+): \[([^\]]*)\],$", lair_text, re.M):
        t[code] = re.findall(r"'(\w)'", names)
    assert len(t) == 53, len(t)
    return t


class Gen:
    def __init__(self, t, r, arg_len=None):
        self.t, self.r, self.arg_len = t, r, arg_len
        self.inner_codes = [k for k, v in t.items() if 'r' in v]
        self.leaf_codes = [k for k, v in t.items() if 'r' not in v]

    def txt(self):
        if self.arg_len:
            return ''.join(self.r.choice('abcxyz0189|=-_ ') for _ in range(self.arg_len))
        return ''.join(self.r.choice(TEXTS) for _ in range(self.r.randint(0, 3)))

    def level(self, code):
        v = {'code': code}
        names = [n for n in self.t[code] if n != 'r']
        if names or self.r.random() < 0.3:
            v['args'] = {n: self.txt() for n in names}
        return v

    def chain(self, depth, leaf=None, outer=None):
        """a valid chain of `depth` levels (depth 4 is judged undefined)"""
        top = v = self.level(outer or self.r.choice(self.inner_codes)) if depth > 1 else None
        for _ in range(depth - 2):
            w = self.level(self.r.choice(self.inner_codes))
            v['inner'] = w
            v = w
        last = self.level(leaf or self.r.choice(self.leaf_codes))
        if top is None:
            return last
        v['inner'] = last
        return top

    def levels(self, why):
        out, v = [], why
        while isinstance(v, dict):
            out.append(v)
            v = v.get('inner')
        return out

    def spoil(self, why):
        """one bad shape at a random level"""
        r = self.r
        lv = self.levels(why)
        v = r.choice(lv)
        k = r.randrange(12)
        if k == 0:
            v['code'] = r.choice(UNKNOWN)
        elif k == 1:
            v['code'] = r.choice([None, 1, True, [], {}, ['appStillRunning']])
        elif k == 2:
            v.pop('code')
        elif k == 3:
            v['args'] = r.choice([None, [], 'a', 1, ['x', 'y', 'z']])
        elif k == 4 and v.get('args'):
            v['args'].pop(r.choice(list(v['args'])))
        elif k == 5 and v.get('args'):
            v['args'][r.choice(list(v['args']))] = r.choice([None, 1, True, [], {}])
        elif k == 6:
            v['inner'] = r.choice([None, 0, '', [], {}, 'x', self.chain(1)]) if 'inner' not in v else v['inner']
            if 'inner' in v and v is lv[-1] and r.random() < 0.5:
                v['inner'] = self.chain(1)
        elif k == 7 and 'inner' in v:
            v.pop('inner')
        elif k == 8 and 'inner' in v:
            v['inner'] = r.choice([None, 0, '', [], 'x', [self.chain(1)]])
        elif k == 9:
            v['args'] = dict(v.get('args') or {}, **{r.choice('abcrd'): self.txt()})   # an extra arg: still valid
        else:
            v['extra'] = self.txt()                                                     # an extra key: still valid
        return why


def gen_cases(t):
    r = random.Random(args.seed)
    gen = Gen(t, r)
    vals = []
    add = vals.append
    # not an object / no code
    for v in [None, 0, 1, '', 'appStillRunning', True, [], [{'code': 'appStillRunning'}], {}, {'args': {}},
              {'code': None}, {'code': 3}, {'code': ['appStillRunning']}]:
        add(v)
    for u in UNKNOWN:
        add({'code': u})
        add({'code': u, 'args': {'a': 'x', 'b': 'y', 'c': 'z'}})
        add({'code': 'failedKept', 'args': {'a': 'x'}, 'inner': {'code': u}})
    # every code: a minimal valid value, and its boundary shapes
    for code, names in t.items():
        plain = [n for n in names if n != 'r']
        args_ok = {n: 'v' + n for n in plain}
        if 'r' in names:
            for d in (2, 3, 4):
                add(gen.chain(d, outer=code))
            add({'code': code, 'args': args_ok})                                # inner missing
            add({'code': code, 'args': args_ok, 'inner': None})                 # inner null: present, not an object
            add({'code': code, 'args': args_ok, 'inner': {'code': code, 'args': args_ok}})   # inner wants an inner
        else:
            add({'code': code} if not plain else {'code': code, 'args': args_ok})
            add({'code': code, 'args': {}})
            add({'code': code, 'args': args_ok, 'inner': None})                 # inner not wanted
            add({'code': code, 'args': args_ok, 'inner': {'code': 'appStillRunning'}})
            add({'code': 'failedKept', 'args': {'a': ''}, 'inner': {'code': code, 'args': args_ok}})
            for d in (2, 3, 4):
                add(gen.chain(d, leaf=code))
        for n in plain:
            add({'code': code, 'args': {k: v for k, v in args_ok.items() if k != n}, **({'inner': gen.chain(1)} if 'r' in names else {})})
            add({'code': code, 'args': {**args_ok, n: 1}, **({'inner': gen.chain(1)} if 'r' in names else {})})
            add({'code': code, 'args': {**args_ok, n: ''}, **({'inner': gen.chain(1)} if 'r' in names else {})})
        for t2 in TEXTS:
            add({'code': code, 'args': {n: t2 for n in plain}, **({'inner': gen.chain(1)} if 'r' in names else {})})
    for _ in range(args.random):
        why = gen.chain(r.randint(1, 4))
        if r.random() < 0.4:
            why = gen.spoil(why)
        add(why)
    return [json.dumps(v, ensure_ascii=r.random() < 0.5) for v in vals]


def gen_pool(t, arg_len, n=1000):
    """perf chains: all codes in turn as the deepest or outer level, depth 1-4, 10% bad shapes"""
    r = random.Random(args.seed + arg_len)
    gen = Gen(t, r, arg_len)
    codes = list(t)
    out = []
    for i in range(n):
        code = codes[i % len(codes)]
        d = 1 + i % 4
        if 'r' in t[code]:
            why = gen.chain(max(d, 2), outer=code)
        else:
            why = gen.chain(d, leaf=code)
        if i % 10 == 9:
            why = gen.spoil(why)
        out.append(json.dumps(why))
    return out


OUT_LLVM = ''   # the rs/llvm binding returns std `Option<String>`
OUT_RUST = ''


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
    flags = ['--manifest', str(manifest(root))] + (['--no-verify'] if args.no_verify else [])
    sol = g.compile_pruv('rs', str(root), str(out), backend, flags)
    if sol['rc']:
        return None, sol['errors'] or sol['stderr']
    extra = []
    if sol['ll']:
        extra, err = g.build_llvm_objects(sol['ll'], 'updwhy', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs']).replace('@HAND@', str(HAND))
                       .replace('@OUTIMPL@', OUT_LLVM if sol['ll'] else OUT_RUST))
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-3000:])
    return exe, None


def judge(name, cases, lair):
    (WORK / f'{name}.json').write_text(json.dumps({'cases': cases}))
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), str(WORK / f'{name}.json')], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    rows = [line.split('\t') for line in p.stdout.split('\n')[:-1]]
    assert len(rows) == len(cases), (len(rows), len(cases))
    (WORK / f'{name}.txt').write_text('\n'.join(f for _, f in rows) + '\n')
    return [e for e, _ in rows], [f for _, f in rows]


def judged_cases():
    lair, text = lair_copy()
    t = table(text)
    cases = gen_cases(t)
    expect, flats = judge('cases', cases, lair)
    return t, lair, cases, expect, flats


def compare(exe, cases, expect, lanes=('hand', 'pruv')):
    try:
        p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=300)
    except subprocess.TimeoutExpired:
        return None, 'timeout 300 s'
    if p.returncode:
        return None, p.stderr[-500:]
    got = p.stdout.split('\n')[:-1]
    assert len(got) == len(cases)
    diffs = []
    for cs, want, line in zip(cases, expect, got):
        h, s = line.split('\t')
        res = {'hand': h, 'pruv': s}
        for lane in lanes:
            if res[lane] != want:
                diffs.append((lane, cs[:200], want[:120], res[lane][:120]))
    return diffs, None


def run_cases(cases, expect, flats):
    failed = False
    some = sum(e != 'N' for e in expect)
    depth = {}
    for e, f in zip(expect, flats):
        k = f"{'S' if e != 'N' else 'N'}{f.split(' ')[0]}"
        depth[k] = depth.get(k, 0) + 1
    print(f'judge results: {len(cases)} cases, {some} texts ({len(set(expect)) - 1} distinct), {len(cases) - some} '
          f'undefined; by result+levels {dict(sorted(depth.items()))}')
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        diffs, err = compare(exe, cases, expect)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        by = {}
        for lane, cs, _, _ in diffs:
            by[lane] = by.get(lane, 0) + 1
        print(f'rs/{backend}: {len(cases)} cases, {len(diffs)} unexplained differences {by}')
        for d in diffs[:6]:
            print('  DIFF', d)
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits of root.pruv)
MUTANTS = [
    ('depth_4', '  while d < max_depth()\n', '  while d < max_depth() + 1 && d < levels\n'),
    ('depth_2', '  while d < max_depth()\n', '  while d < max_depth() - 1\n'),
    ('prefix', '  return "settingsPanels.update.why.";', '  return "settingsPanels.update.why";'),
    ('set_failedKept', '0, 0, 0, 0, 4, 1\n', '0, 0, 0, 0, 2, 1\n'),
    ('set_emptyInstall', '2, 1, 1, 3, 1, 1, 1', '2, 1, 1, 1, 1, 1, 1'),
    ('unknown_zero', '  return -1;\n}', '  return 0;\n}'),
    ('inner_ignored', '  return wants_inner(set) == has_inner && ', '  return '),
    ('arg_a_ignored', ' && (!needs_a(set) || arg_ok[b])', ''),
    ('arg_c_ignored', '\n    && (!needs_c(set) || arg_ok[b + 2]);', ';'),
    ('obj_ignored', '    if !obj_ok[d] {\n      return None;\n    }\n', ''),
    ('r_sep', '      out = push_text(move out, "|r=");', '      out = push_text(move out, "|r:");'),
    ('args_top_down', '  let mut j: i64 = deep;\n  while j >= 0\n    invariant -1 <= j && j <= deep && len(out) >= 26\n    decreases j + 1\n  {\n    out = push_args(move out, sets[j], arg_vals, j);\n    j = j - 1;\n  }',
     '  let mut j: i64 = 0;\n  while j <= deep\n    invariant 0 <= j && j <= deep + 1 && len(out) >= 26\n    decreases deep + 1 - j\n  {\n    out = push_args(move out, sets[j], arg_vals, j);\n    j = j + 1;\n  }'),
    ('b_slot', '    o = push_text(move o, vec_get::<String>(arg_vals, b + 1));', '    o = push_text(move o, vec_get::<String>(arg_vals, b + 2));'),
    ('needs_b_wide', '  ensures result == (set == 3)\n{\n  return set == 3;\n}\n\n// \'c\'', '  ensures result == (set == 3 || set == 1)\n{\n  return set == 3 || set == 1;\n}\n\n// \'c\''),
]


def run_mutants(cases, expect):
    mdir = WORK / 'mutants'
    mdir.mkdir(exist_ok=True)
    results = []
    src = ROOT.read_text()
    a, b = (int(x) if x else None for x in (args.mutants or ':').split(':'))
    for name, old, new in MUTANTS[a:b]:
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
            status = 'detected (runner failed)' if rerr else f'detected ({len(res)} cases)' if res else 'SURVIVED'
        results.append({'mutant': name, 'status': status})
        print(f'mutant {name}: {status}', flush=True)
    (WORK / 'mutants.json').write_text(json.dumps(results, indent=1))
    return any(r['status'] == 'SURVIVED' for r in results)


# ---------------------------------------------------------------- perf
def run_perf(t, lair):
    files = {}
    for cell, alen in (('M', 16), ('L', 1024)):
        pool = gen_pool(t, alen)
        expect, _ = judge(f'pool_{cell}', pool, lair)
        files[cell] = WORK / f'pool_{cell}.txt'
        print(f'pool {cell}: {len(pool)} chains, args {alen} bytes, {sum(e == "N" for e in expect)} undefined')
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); continue
        rows = {}
        for n in args.cells.split(','):
            p = subprocess.run([str(exe), 'perf', str(args.rounds), n, str(files[n])], capture_output=True, text=True, timeout=1800)
            if p.returncode:
                print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); break
            for line in p.stdout.splitlines():
                j = json.loads(line)
                rows[(j['lane'], j['n'])] = j
        print(f'\nrs/{backend} perf, smoke, loaded (median ns over {args.rounds} rounds; ratio = Pruv / hand; allocs per round)')
        for (lane, n), j in sorted(rows.items(), key=lambda kv: (kv[0][1], kv[0][0])):
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                print(f"  {lane[:-5]:<9} cell={n:<2} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']}"
                      f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}")


def check_structure():
    pat = re.compile(r'^(?:pub )?fn (\w+)', re.M)
    pv, hd = pat.findall(ROOT.read_text()), pat.findall(HAND.read_text())
    print(f'structure: {len(pv)} fns in root.pruv, {len(hd)} in hand, '
          + ('same names in the same order' if pv == hd else f'DIFFER {pv} != {hd}'))
    return pv != hd


failed = check_structure()
if args.only in (None, 'cases', 'mutants'):
    t, lair, cases, expect, flats = judged_cases()
    if args.only in (None, 'cases'):
        failed |= run_cases(cases, expect, flats)
    if args.only in (None, 'mutants'):
        failed |= run_mutants(cases, expect)
if args.only in (None, 'perf'):
    lair, text = lair_copy()
    run_perf(table(text), lair)
sys.exit(1 if failed else 0)
