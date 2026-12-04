"""LMAP-CJ runner: generated cases (boundaries + random) judged by Node on the Lair source at cabeafa5
(src/remote/diagnosis.ts lines 6-43), hand Rust and Pruv compared on rs/rust and rs/llvm; mutants of root.pruv; a
structure check; perf cells against hand (fill_diagnosis_pick M = 100 known lists, L = 100,000 known lists). Every entry
takes i64 / `[i64]` and returns i64 / `Vec<i64>` / `String`, so every case runs on both back ends.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--cells M,L] [--lair-copy DIR]
          [--no-verify] [--mutants a:b]"""
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, json, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path('/Users/spica4345/Projects/lair')
LAIR_COMMIT = 'cabeafa5'
SOURCE = 'src/remote/diagnosis.ts'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=3000)
ap.add_argument('--rounds', type=int, default=11)
ap.add_argument('--cells', default='M,L', help='perf cells')
ap.add_argument('--lair-copy', help=f'a folder holding {SOURCE} at LAIR_COMMIT (lanes without the Lair repo)')
ap.add_argument('--mutants', help='a slice a:b of MUTANTS')
ap.add_argument('--no-verify', action='store_true', help='pass --no-verify to pruvc')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/diagfill.rs'

# The judged lines at LAIR_COMMIT: (first line, last line, sha256 prefix of the lines joined by '\n' plus a final '\n',
# the first line's text). Each range is asserted by number, text and hash, so a different file cannot pass.
SOURCE_LINES = 44
RANGES = [
    (6, 43, '77a3dcc1af9d2f00', "export const DIAGNOSIS_STAGES = ['address', 'tls', 'gate', 'register', 'contract', 'runner', 'engines'] as const;"),
]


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
    lines = source_text(SOURCE).split('\n')
    assert len(lines) == SOURCE_LINES, len(lines)
    parts, count = [], 0
    for a, b, h, first in RANGES:
        w = '\n'.join(lines[a - 1:b])
        assert lines[a - 1] == first, (a, lines[a - 1][:60])
        assert hashlib.sha256((w + '\n').encode()).hexdigest()[:16] == h, (a, b)
        parts.append(w)
        count += b - a + 1
    print(f'source: {count} lines in {len(RANGES)} ranges of {SOURCE} match {LAIR_COMMIT} (number, first line, hash)')
    (dst / 'lair.ts').write_text(parts[0] + '\n')
    return dst


# ---------------------------------------------------------------- cases
def hx(s):
    return s.encode('utf-8').hex() or '-'


STAGES = ['address', 'tls', 'gate', 'register', 'contract', 'runner', 'engines']
OTHER = ['', 'Address', 'TLS', 'tls ', ' gate', 'engine', 'skip', 'ok', '주소', '😀', 'registers', 'runne']
RESULTS = ['ok', 'fail', 'guarded', 'unknown', 'skip']
DETAILS = ['', 'ok', '주소 https://a.example:3000 에 닿음', 'line\nbreak', 'quote " back \\ slash', 'tab\there', '😀 emoji',
           'ctl \x01\x1f', '<b>&amp;</b>', 'x' * 40]
CODES = [-(1 << 63), -(1 << 40), -100, -8, -2, -1, 0, 1, 2, 3, 4, 5, 6, 7, 8, 100, 1 << 40, (1 << 63) - 1]


def step_json(r, stage):
    # a known step as the host holds it: stage, result, detail, sometimes detailI18n and at (key order kept)
    o = {'stage': stage, 'result': r.choice(RESULTS), 'detail': r.choice(DETAILS)}
    if r.random() < 0.3:
        o['detailI18n'] = {'key': 'remote.diag.' + r.choice(STAGES), 'args': {'n': r.randint(0, 9), 'host': r.choice(DETAILS)}}
    if r.random() < 0.3:
        o['at'] = '2026-12-04T21:40:00.000Z'
    if r.random() < 0.1:
        o = {'result': o['result'], 'stage': stage, 'detail': o['detail']}  # another key order
    return json.dumps(o, separators=(',', ':'), ensure_ascii=False)


def f_case(r, stages):
    if not stages:
        return 'F -'
    return 'F ' + ','.join(hx(st) + ':' + hx(step_json(r, st)) for st in stages)


def gen_cases():
    r = random.Random(args.seed)
    cases = ['C']
    for k in CODES:
        cases += [f'A {k}', f'L {k}', f'R {k}']
    # fill: empty, each stage alone, all seven in order and reversed, duplicates (first wins), unknown names only, mixed
    fixed = [[], STAGES, STAGES[::-1], OTHER, ['tls', 'tls'], ['engines', 'address', 'engines', 'address'],
             ['skip', 'Address', 'address'], STAGES + STAGES, ['', 'gate'], STAGES[:3] + OTHER[:3] + STAGES[3:]]
    fixed += [[s] for s in STAGES] + [[s] for s in OTHER]
    for st in fixed:
        cases.append(f_case(r, st))
    for _ in range(args.random):
        n = r.randint(0, 12)
        cases.append(f_case(r, [r.choice(STAGES) if r.random() < 0.8 else r.choice(OTHER) for _ in range(n)]))
    return cases


GLUE_LLVM = ('impl Bytes for sol::pruv_owned::PruvOwned<u8> { fn b(&self) -> Vec<u8> { self.as_slice().to_vec() } }\n'
             'impl Ints for sol::pruv_owned::PruvOwned<i64> { fn s(&self) -> &[i64] { self.as_slice() } }')
GLUE_RUST = ''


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
        extra, err = g.build_llvm_objects(sol['ll'], 'diagfill', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs']).replace('@HAND@', str(HAND))
                       .replace('@OUTIMPL@', GLUE_LLVM if sol['ll'] else GLUE_RUST))
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-3000:])
    return exe, None


def judged_cases():
    cases = gen_cases()
    (WORK / 'cases.json').write_text(json.dumps({'cases': cases}))
    lair = lair_copy()
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.json')], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    expect = p.stdout.split('\n')[:-1]
    assert len(expect) == len(cases), (len(expect), len(cases))
    (WORK / 'cases.txt').write_text('\n'.join(cases) + '\n')
    return cases, expect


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
                diffs.append((lane, cs[:200], want, res[lane]))
    return diffs, None


def run_cases(cases, expect):
    failed = False
    per, ones = {}, {}
    for cs, e in zip(cases, expect):
        per[cs[0]] = per.get(cs[0], 0) + 1
        ones[f'{cs[0]}={e[:24]}'] = ones.get(f'{cs[0]}={e[:24]}', 0) + 1
    print('judge results:', dict(sorted(ones.items(), key=lambda kv: -kv[1])[:12]))
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        diffs, err = compare(exe, cases, expect)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        by = {}
        for lane, cs, _, _ in diffs:
            by[f'{lane}:{cs[0]}'] = by.get(f'{lane}:{cs[0]}', 0) + 1
        print(f'rs/{backend}: {len(cases)} cases {per}, {len(diffs)} unexplained differences {by}')
        for d in diffs[:6]:
            print('  DIFF', d)
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits of root.pruv)
MUTANTS = [
    ('count_six', '  ensures result == 7\n{\n  return STAGE_COUNT;', '  ensures result == 7\n{\n  return 6;'),
    ('stage_swap', '    return string_from("register");\n  } else if i == 4 {\n    return string_from("contract");',
     '    return string_from("contract");\n  } else if i == 4 {\n    return string_from("register");'),
    ('stage_oob', '    return string_from("engines");\n  }\n  return string_new();', '    return string_from("engines");\n  }\n  return string_from("skip");'),
    ('label_typo', '"보안 연결(HTTPS)"', '"보안 연결(HTTP)"'),
    ('label_off', '  } else if stage == 6 {\n    return string_from("엔진 준비");', '  } else if stage == 7 {\n    return string_from("엔진 준비");'),
    ('result_swap', '    return string_from("됨");\n  } else if res == 1 {\n    return string_from("안 됨");',
     '    return string_from("안 됨");\n  } else if res == 1 {\n    return string_from("됨");'),
    ('result_skip', '"여기서는 확인 못 함"', '"확인 못 함"'),
    ('first_last', '    if stages[k] == s {\n      return k;\n    }\n    k = k + 1;',
     '    if stages[k] == s && (k + 1 == len(stages) || stages[k + 1] != s) {\n      return k;\n    }\n    k = k + 1;'),
    ('first_none', '  return -1;\n}', '  return 0;\n}'),
    ('pick_skip0', '  let mut s: i64 = 0;\n  while s < STAGE_COUNT', '  let mut s: i64 = 1;\n  while s < STAGE_COUNT'),
    ('pick_shift', '    out = vec_push::<i64>(move out, first_step(stages, s));', '    out = vec_push::<i64>(move out, first_step(stages, 6 - s));'),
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
def run_perf():
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); continue
        rows = {}
        for n in args.cells.split(','):
            p = subprocess.run([str(exe), 'perf', str(args.rounds), n], capture_output=True, text=True, timeout=1800)
            if p.returncode:
                print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); break
            for line in p.stdout.splitlines():
                j = json.loads(line)
                rows[(j['lane'], j['n'])] = j
        print(f'\nrs/{backend} perf (median ns over {args.rounds} rounds; ratio = Pruv / hand; allocs per round)')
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
    cases, expect = judged_cases()
    if args.only in (None, 'cases'):
        failed |= run_cases(cases, expect)
    if args.only in (None, 'mutants'):
        failed |= run_mutants(cases, expect)
if args.only in (None, 'perf'):
    run_perf()
sys.exit(1 if failed else 0)
