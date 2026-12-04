"""LMAP-DG runner: generated cases (the count, the group order, every table row, both run lists, both menu modes, every
id and unknown ids for the lookup) judged by Node on the Lair source at 125f84be (src/shared/commands.ts, line 5 stubbed),
hand Rust and Pruv compared on rs/rust and rs/llvm; mutants of root.pruv; a structure check; perf cells M / L against
hand (command_index 10,000 / 1,000,000 calls, menu_command_ids 10,000 / 1,000,000 calls over both modes).
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--cells M,L] [--lair-copy DIR]
          [--no-verify] [--mutants a:b]"""
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, json, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path('/Users/spica4345/Projects/lair')
LAIR_COMMIT = '125f84be'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=4000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--cells', default='M,L', help='perf cells: M (10,000 calls) and L (1,000,000 calls)')
ap.add_argument('--lair-copy', help='a folder holding src/shared/commands.ts at LAIR_COMMIT, same relative path '
                '(lanes without the Lair repo)')
ap.add_argument('--mutants', help='a slice a:b of MUTANTS')
ap.add_argument('--no-verify', action='store_true', help='pass --no-verify to pruvc')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/cmdtable.rs'

# ---------------------------------------------------------------- the lair copy
CMD = 'src/shared/commands.ts'
WHOLE = (CMD, 348, '763f0459a4685221')            # line count and sha256 prefix of the text
STUB_LINE = (5, "import { CAPTURE_DEFAULT_KEYS } from './keybindings';",
             "const CAPTURE_DEFAULT_KEYS = { capture: 'capture-key', record: 'record-key' };")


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
    path, n, sha = WHOLE
    s = source_text(path)
    assert s.count('\n') == n and s.endswith('\n'), (path, s.count('\n'))
    assert hashlib.sha256(s.encode()).hexdigest()[:16] == sha, (path, hashlib.sha256(s.encode()).hexdigest()[:16])
    lines = s.split('\n')
    ln, old, new = STUB_LINE
    assert lines[ln - 1] == old, (path, ln, lines[ln - 1])
    lines[ln - 1] = new
    (dst / 'commands.ts').write_text('\n'.join(lines))
    print(f'source: {LAIR_COMMIT} {path} {n} lines (sha256 {sha}), line {ln} stubbed')
    return dst


# ---------------------------------------------------------------- cases
def hx(s):
    return s.encode('utf-8').hex() or '-'


def table_ids():
    """the id table read back from the hand (the judge checks every row against Lair through the T cases)"""
    block = re.search(r'let ids: \[&str; \d+\] = \[(.*?)\];', HAND.read_text(), re.S).group(1)
    return re.findall(r'"([^"]*)"', block)


def near(s, r):
    """one byte off: each position changed, dropped; one added at each end and inside; case flips; spacing"""
    out = []
    for i in range(len(s)):
        out.append(s[:i] + chr(ord(s[i]) ^ 1) + s[i + 1:])
        out.append(s[:i] + s[i + 1:])
    out += [s + 'x', 'x' + s, s + ' ', ' ' + s, s + '\0', s.upper(), s[:1].upper() + s[1:], s + 'é', s[:-1] + 'é']
    out += [s[:k] for k in range(1, len(s))]                  # prefix-only
    i = r.randrange(len(s) + 1)
    out.append(s[:i] + r.choice('-.az19') + s[i:])
    return out


INHERITED = ['toString', '__proto__', 'constructor', 'hasOwnProperty', 'valueOf', 'isPrototypeOf',
             'propertyIsEnumerable', 'toLocaleString', '__defineGetter__', '__lookupGetter__', '__defineSetter__',
             '__lookupSetter__', 'length', 'prototype', 'name']
ODD = ['', ' ', '-', 'role:undo', 'role:minimize', 'desktop.menu.workspaces', 'go', 'view', 'screen', 'main', 'window',
       'data', 'closed', 'workspace-', 'workspace-0', 'workspace-10', 'settings\n', '😀', 'é', '한글', 'quit\0']


def gen_cases():
    r = random.Random(args.seed)
    ids = table_ids()
    names = ids + INHERITED + ODD
    for s in ids:
        names += near(s, r)
    cases = [{'p': 'N'}, {'p': 'G'}, {'p': 'A', 'runs': 0}, {'p': 'A', 'runs': 1}, {'p': 'M', 'mode': 0},
             {'p': 'M', 'mode': 1}]
    cases += [{'p': 'T', 'i': i} for i in range(len(ids))]
    cases += [{'p': 'I', 'name': hx(n)} for n in names]
    alpha = 'abcdefghijklmnopqrstuvwxyz-._ ' + 'AZ09é😀'
    pool = ids + INHERITED
    for _ in range(args.random):
        k = r.random()
        if k < 0.4:
            n = r.choice(pool)
            if r.random() < 0.7:
                n = r.choice(near(n, r))
        elif k < 0.7:
            n = r.choice(pool) + r.choice(pool) if r.random() < 0.5 else r.choice(pool)[:r.randint(0, 6)]
        else:
            n = ''.join(r.choice(alpha) for _ in range(r.randint(0, 30)))
        cases.append({'p': 'I', 'name': hx(n)})
    return cases


def harness_line(cs):
    p = cs['p']
    return {'N': 'N', 'G': 'G'}.get(p) or f"{p} {cs.get('i', cs.get('name', cs.get('runs', cs.get('mode'))))}"


def manifest(root):
    root = Path(root)
    if root == ROOT:
        return MANIFEST
    m = root.parent / 'pruv.json'
    m.write_text(json.dumps({**json.loads(MANIFEST.read_text()), 'root': root.name}))
    return m


OUTIMPL = ('impl Text for sol::pruv_owned::PruvOwned<u8> { fn text(&self) -> &[u8] { self.as_slice() } }\n'
           'impl Codes for sol::pruv_owned::PruvOwned<i64> { fn codes(&self) -> &[i64] { self.as_slice() } }')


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
        extra, err = g.build_llvm_objects(sol['ll'], 'cmdtable', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs']).replace('@HAND@', str(HAND))
                       .replace('@OUTIMPL@', OUTIMPL if extra else ''))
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
    rows = p.stdout.split('\n')[:-1]
    assert len(rows) == len(cases), (len(rows), len(cases))
    (WORK / 'cases.txt').write_text('\n'.join(harness_line(cs) for cs in cases) + '\n')
    by_p = {}
    found = 0
    for cs, row in zip(cases, rows):
        by_p[cs['p']] = by_p.get(cs['p'], 0) + 1
        found += cs['p'] == 'I' and row != '-1'
    print(f'judge: {len(cases)} cases {by_p}; lookups found {found}, unknown {by_p["I"] - found}; {p.stderr.strip()}')
    return cases, rows


def compare(exe, cases, rows, lanes=('hand', 'pruv')):
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=1200)
    if p.returncode:
        return None, p.stderr[-800:]
    got = p.stdout.split('\n')[:-1]
    assert len(got) == len(cases)
    diffs = []
    for cs, row, line in zip(cases, rows, got):
        h, s = line.split('\t')
        res = {'hand': h, 'pruv': s}
        for lane in lanes:
            if res[lane] != row:
                diffs.append((lane, cs, row, res[lane]))
    return diffs, None


def run_cases(cases, rows):
    failed = False
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        diffs, err = compare(exe, cases, rows)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        by = {}
        for lane, _, _, _ in diffs:
            by[lane] = by.get(lane, 0) + 1
        print(f'rs/{backend}: {len(cases)} cases, {len(diffs)} unexplained differences {by}')
        for lane, cs, row, got in diffs[:10]:
            print('  DIFF', lane, harness_line(cs)[:60], 'want', row[:120], 'got', got[:120])
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits of root.pruv)
# (name, old, new): old must occur exactly once in root.pruv
MUTANTS = [
    ('count_181', 'ensures result == 182\n{\n  return 182;', 'ensures result == 181\n{\n  return 181;'),
    ('group_name', '"project", "settings", "help"];', '"project", "setting", "help"];'),
    ('id_entry', '];\n  return string_from(ids[i]);', '];\n  return string_from(ids[181 - i]);'),
    ('index_skip_last', '  while i < len(ids)\n', '  while i < len(ids) - 1\n'),
    ('index_next', '    if string_eq(id, ids[i]) {\n      return i;', '    if string_eq(id, ids[i]) {\n      return i / 2;'),
    ('group_first', 'let group: [i64; 182] = [\n    0,', 'let group: [i64; 182] = [\n    1,'),
    ('runs_29', 'ensures i < 27 ==> result == 0\n{\n  let runs: [i64; 182] = [\n    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 0,'
     '', 'ensures i < 27 ==> result == 0\n{\n  let runs: [i64; 182] = [\n    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1,'),
    ('web_first', 'let web: [bool; 182] = [\n    true,', 'let web: [bool; 182] = [\n    false,'),
    ('ai_first', 'let ai: [i64; 182] = [\n    4,', 'let ai: [i64; 182] = [\n    0,'),
    ('hidden_first', 'let hidden: [bool; 182] = [\n    false,', 'let hidden: [bool; 182] = [\n    true,'),
    ('run_by_none', '  while i < len(runs)\n', '  while i < 0\n'),
    ('dedup_off', '    if vec_get::<i64>(found, q) == c {', '    if vec_get::<i64>(found, q) == c + 1000 {'),
    ('walk_skip_low', '    if c >= 0 {', '    if c >= 5 {'),
    ('menu_mode', '  if mode == 0 {', '  if mode == 1 {'),
    ('menu_order', '  found = walk(file, move found);\n  found = walk(edit, move found);',
     '  found = walk(edit, move found);\n  found = walk(file, move found);'),
]


def run_mutants(cases, rows):
    mdir = WORK / 'mutants'
    mdir.mkdir(exist_ok=True)
    results = []
    src = ROOT.read_text()
    sel = MUTANTS
    if args.mutants:
        a, b = args.mutants.split(':')
        sel = MUTANTS[int(a or 0):int(b) if b else None]
    for name, old, new in sel:
        assert src.count(old) == 1, (name, src.count(old))
        d = mdir / name
        d.mkdir(exist_ok=True)
        (d / 'root.pruv').write_text(src.replace(old, new))
        exe, err = build('rust', f'mut_{name}', d / 'root.pruv')
        if err:
            code = err[0].get('code') if isinstance(err, list) and err and isinstance(err[0], dict) else str(err)[:60]
            status = f'rejected ({code})'
        else:
            res, rerr = compare(exe, cases, rows, lanes=('pruv',))
            status = 'detected (runner failed)' if rerr else f'detected ({len(res)} cases)' if res else 'SURVIVED'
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
        for cell in args.cells.split(','):
            p = subprocess.run([str(exe), 'perf', str(args.rounds), cell], capture_output=True, text=True, timeout=3600)
            if p.returncode:
                print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); break
            for line in p.stdout.splitlines():
                j = json.loads(line)
                rows[(j['lane'], j['n'])] = j
        print(f'\nrs/{backend} perf (smoke, loaded; median ns per round over {args.rounds} rounds; ratio = Pruv / hand; '
              f'allocs per round)')
        for (lane, n), j in rows.items():
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                print(f"  {lane[:-5]:<6} {n:<2} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']}"
                      f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}")


def check_structure():
    """the fn names of root.pruv and the hand, in file order (same pieces, same order)"""
    pat = re.compile(r'^(?:pub )?fn (\w+)', re.M)
    pv, hd = pat.findall(ROOT.read_text()), pat.findall(HAND.read_text())
    print(f'structure: {len(pv)} fns in root.pruv, {len(hd)} in hand, '
          + ('same names in the same order' if pv == hd else f'DIFFER {[(a, b) for a, b in zip(pv, hd) if a != b][:5]}'))
    return pv != hd


failed = check_structure()
if args.only in (None, 'cases', 'mutants'):
    cases, rows = judged_cases()
    if args.only in (None, 'cases'):
        failed |= run_cases(cases, rows)
    if args.only in (None, 'mutants'):
        failed |= run_mutants(cases, rows)
if args.only in (None, 'perf'):
    run_perf()
sys.exit(1 if failed else 0)
