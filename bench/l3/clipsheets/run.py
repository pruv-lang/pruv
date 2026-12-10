"""LMAP-NU runner: generated cases (boundaries + random) judged by Node on src/backend/clip-sheets.ts at ec8f9b03,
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
ap.add_argument('--random', type=int, default=3000)
ap.add_argument('--rounds', type=int, default=5)
ap.add_argument('--lair-copy', help='a folder holding src/backend/clip-sheets.ts at LAIR_COMMIT')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand'

# The exact source line ranges judged (path, first, last, sha1 of the lines joined by \n, first 12 hex), each asserted
# against the file at LAIR_COMMIT: clip-sheets.ts exists (86-88), sheetsOf with its doc line (90-132), sheetAttachments
# (139-167). Not loaded: imports, the worker (24-85), stamp (clip-notice), the doc comment of sheetAttachments.
PIECES = [
    ('src/backend/clip-sheets.ts', 86, 88, 'f83474ea2dce'),
    ('src/backend/clip-sheets.ts', 90, 132, '456ca1a2cf40'),
    ('src/backend/clip-sheets.ts', 139, 167, '32ee44be6bf3'),
]

PRELUDE = r'''import { posix } from 'node:path';
import { createHash } from 'node:crypto';
const { dirname, join } = posix;
const CELLS_PER_SHEET = 4;
const SHEET_FOLDER = '.clip-sheets';
export const hooks = { fail: (_path: string) => false };
const stat = async (_path: string): Promise<{ isFile(): boolean; size: number }> => { throw new Error('missing'); };
const mkdir = async (..._args: unknown[]) => undefined;
const writeFile = async (..._args: unknown[]) => undefined;
const rename = async (..._args: unknown[]) => undefined;
const rm = async (..._args: unknown[]) => undefined;
const randomUUID = () => 'u';
const stamp = (ms: number) => `t${ms}`;
const armIdle = () => undefined;
console.warn = () => undefined;
const renderInWorker = async (cells: { path: string; number: number; label: string }[]): Promise<Uint8Array> => {
  if (hooks.fail(cells[0]!.path)) throw new Error('render failed');
  return new Uint8Array(3);
};'''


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


POOL = ['v1', 'v2', '', 'é', '😀', 'a b', 'clip-3', 'x' * 70]
FAILS = [[], ['v1'], ['v2', ''], ['é'], POOL]


def item(clip, ms, card=0, ai=0):
    return f's{hx(clip)}.{ms}.{card}.{ai}'


def case(items, fails=()):
    return dict(p='P', items=','.join(items) or '-', fails=','.join(hx(f) for f in fails) or '-')


def gen_cases():
    r = random.Random(args.seed)
    cases = [case([])]
    cases.append(case(['p']))
    cases.append(case(['p', 'p', 'p']))
    # one clip: every frame count around the 4-cell boundary, in order / reversed / with ties
    for n in list(range(1, 14)) + [16, 17, 20, 21]:
        cases.append(case([item('v1', i) for i in range(n)]))
        cases.append(case([item('v1', n - i) for i in range(n)]))
        cases.append(case([item('v1', i // 2) for i in range(n)]))
        cases.append(case([item('v1', 0) for i in range(n)]))
    # card id / ai flags: first card, no card, ai only in the last part
    for n in (1, 4, 5, 8, 9):
        for cardpos in [None, 0, n - 1, n // 2]:
            cases.append(case([item('v1', i, int(i == cardpos)) for i in range(n)]))
        for aipos in [None, 0, 3, 4, n - 1]:
            cases.append(case([item('v1', i, 0, int(i == aipos)) for i in range(n)]))
        cases.append(case([item('v1', n - i, int(i % 3 == 1), int(i % 5 == 4)) for i in range(n)]))
    # groups interleaved with plain files, repeated first appearance, failing clips
    mix = [item('v1', 5), 'p', item('v2', 3), item('v1', 1), 'p', item('v2', 3), item('', 9), item('v1', 3), item('', 2)]
    for fails in FAILS:
        cases.append(case(mix, fails))
        cases.append(case(mix[::-1], fails))
    # negative and large ms
    cases.append(case([item('v1', -5), item('v1', 2 ** 53 - 1), item('v1', -2 ** 53 + 1), item('v1', 0)]))
    for _ in range(args.random):
        n = r.randint(0, 14) if r.random() < .85 else r.randint(15, 60)
        pool = r.sample(POOL, r.randint(1, 4))
        items = []
        for _ in range(n):
            if r.random() < .2:
                items.append('p')
            else:
                items.append(item(r.choice(pool), r.randint(-3, 12), int(r.random() < .25), int(r.random() < .25)))
        cases.append(case(items, r.choice(FAILS) if r.random() < .3 else []))
    return cases


def harness_line(cs):
    return f"{cs['p']} {cs['items']} {cs['fails']}"


OUTIMPL = ''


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
        extra, err = g.build_llvm_objects(sol['ll'], 'clipsheets', str(out))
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
    ('unstable_sort', 'ms[order[p - 1]] > ms[i]', 'ms[order[p - 1]] >= ms[i]'),
    ('no_sort', 'while p > base && 0 <= order[p - 1]', 'while false && p > base && 0 <= order[p - 1]'),
    ('never_head', 'placed[gi] == 0 && 0 <= base', 'placed[gi] == 5 && 0 <= base'),
    ('plain_kind', '{\n      out = vec_push::<i64>(move out, 0);', '{\n      out = vec_push::<i64>(move out, 2);'),
    ('later_kind', '        out = vec_push::<i64>(move out, 2);\n        out = vec_push::<i64>(move out, i);\n      }\n    }\n    i = i + 1;',
     '        out = vec_push::<i64>(move out, 1);\n        out = vec_push::<i64>(move out, i);\n      }\n    }\n    i = i + 1;'),
    ('group_order', '            gid[i] = groups;\n            cnt[groups] = 1;', '            gid[i] = 0;\n            cnt[groups] = 1;'),
    ('count_round_up', 'return (n_frames + 3) / 4;', 'return (n_frames + 4) / 4;'),
    ('to_big', 'let to: i64 = (n - 1) * 4 + 4;', 'let to: i64 = (n - 1) * 4 + 5;'),
    ('cell_zero_based', 'return from + index + 1;', 'return from + index;'),
    ('card_inverted', 'if 0 <= f && f < len(has_card) && has_card[f] != 0 {', 'if 0 <= f && f < len(has_card) && has_card[f] == 0 {'),
    ('ai_skips_first', 'let mut k: i64 = from;\n  while k < to', 'let mut k: i64 = from + 1;\n  while k < to'),
    ('ai_flag_ignored', 'if 0 <= f && f < len(is_ai) && is_ai[f] != 0 {', 'if 0 <= f && f < len(is_ai) {'),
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
        for cell in ['plan_l', 'plan_m', 'range']:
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
    pv, hd = pat.findall(ROOT.read_text()), pat.findall((HAND / 'clipsheets.rs').read_text())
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
