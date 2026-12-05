"""LMAP-FB runner: generated cases (boundaries + random) judged by Node on the exact lines of Lair
src/backend/browser-cowork.ts (with the tables of browser-origins.ts / schedule-lists.ts and the step limits of
browser-tools.ts:26-27) at 67a8cfa4, hand Rust and Pruv compared on rs/rust and rs/llvm; mutants of root.pruv on both back
ends; smoke perf cells against hand (step_push L over a 199-step record, clip_text L, fill_codes L).
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import sys
sys.dont_write_bytecode = True
import argparse, importlib.util, json, random, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path('/Users/spica4345/Projects/lair')
LAIR_COMMIT = '67a8cfa4'
LAIR_FILES = ['src/backend/browser-cowork.ts', 'src/shared/browser-origins.ts', 'src/shared/schedule-lists.ts',
              'src/backend/browser-tools.ts']
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=4000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--calls', default='100000', help='calls in the L perf cells')
ap.add_argument('--lair-copy', help='a dir that already holds LAIR_FILES at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)


# ---------------------------------------------------------------- cases
def lair_copy():
    if args.lair_copy:
        return Path(args.lair_copy).resolve()
    dst = WORK / 'lair'
    for f in LAIR_FILES:
        p = subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{f}'], capture_output=True, text=True)
        if p.returncode:
            raise RuntimeError(p.stderr)
        (dst / f).parent.mkdir(parents=True, exist_ok=True)
        (dst / f).write_text(p.stdout)
    return dst


def check_cuts(lair):
    """LMAP-O form: every piece the judge runs is a run of consecutive lines of one Lair file."""
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), '-', '--print-cuts'], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    files = [(lair / f).read_text().split('\n') for f in LAIR_FILES]
    cuts = json.loads(p.stdout)
    for piece in cuts:
        lines = piece.split('\n')
        hit = any(src[i:i + len(lines)] == lines for src in files for i in range(len(src)))
        assert hit, f'judge piece is not a run of Lair lines: {lines[0]}'
    return len(cuts), sum(len(x.split('\n')) for x in cuts)


# ---------------------------------------------------------------- case generator
# Kinds: S pushBrowserStep, A currentSiteRisks / actionScope, F cleanFill, G approveAction grant check + risk cleaning,
# Z size(), L handoffReasonLabel. "__undefined" / "__nan" / "__inf" / "__ninf" stand for those JS values.
RISKS = ['payment', 'delete', 'send', 'account', 'submit', 'unknown', 'credential', 'upload']
MODES = ['ask', 'site', 'allow']
OPS = ['click', 'press', 'type', 'dialog', 'fill-login', 'fill-code', 'fill-profile', 'upload']
KINDS = ['name', 'given-name', 'family-name', 'organization', 'email', 'tel', 'country', 'postal-code', 'address-level1',
         'address-level2', 'address-line1', 'address-line2']
SECTIONS = ['shipping', 'billing', 'named', 'none']
ODD = [None, '__undefined', 0, 1, True, False, [], {}, 1.5, '__nan', '__inf', '__ninf', '1', -0.0]
ALPHA = ['a', 'Z', ' ', '/', '\\', '1', '9', '\n', 'é', '가', '😀', '…', '𝔸', '•']
CAPS = [80, 200, 300, 500, 1000, 4096]


def edge_text(r, cap):
    """A string around a cap of UTF-16 units: ASCII, Hangul or emoji runs, a pair across the edge."""
    k = r.random()
    if k < 0.4:
        base = r.choice(['a', '가', '😀', 'é'])
        n = r.randint(cap - 3, cap + 2) // (2 if base == '😀' else 1)
        return r.choice(['', 'b']) + base * n + ''.join(r.choice(ALPHA) for _ in range(r.randint(0, 3)))
    if k < 0.7:
        return 'a' * r.randint(cap - 3, cap + 1) + '😀' * r.randint(0, 2)
    return ''.join(r.choice(ALPHA) for _ in range(r.randint(0, cap + 20)))


def text_or_odd(r, cap):
    return r.choice(ODD + [''] * 2) if r.random() < 0.15 else edge_text(r, cap) if r.random() < 0.5 \
        else ''.join(r.choice(ALPHA) for _ in range(r.randint(1, 30)))


def gen_modes(r):
    return [r.choice(MODES * 4 + ['bogus']) for _ in RISKS]


def gen_risks(r):
    return [r.choice(RISKS + ['odd', 'Payment', '']) if r.random() < 0.9 else r.choice(RISKS) for _ in range(r.randint(0, 5))]


def gen_number(r, lo, hi):
    k = r.random()
    if k < 0.15:
        return r.choice(ODD + [2 ** 53, -(2 ** 53), 1e300, -1e300, 2.0])
    if k < 0.3:
        return r.randint(lo, hi) + r.choice([0.5, -0.5, 0.25, 0.75, 0.4999])
    return r.randint(lo, hi)


def gen_fill(r):
    if r.random() < 0.1:
        return r.choice([None, '__undefined', 'login', 3, {}])
    f = {'part': r.choice(['login', 'code', 'profile'] * 3 + ['Login', '', None, 'other'])}
    if r.random() < 0.9:
        f['kinds'] = [r.choice(KINDS + ['Name', 'x', '', 3]) for _ in range(r.randint(0, 16))] if r.random() < 0.9 \
            else r.choice(['name', None, {}])
    if r.random() < 0.85:
        f['count'] = gen_number(r, -3, 34)
    if r.random() < 0.8:
        f['section'] = r.choice(SECTIONS + ['Shipping', '', None, '__undefined', 1])
    if r.random() < 0.8:
        f['index'] = gen_number(r, -2, 23)
    return f


def gen_files(r):
    if r.random() < 0.1:
        return r.choice([None, '__undefined', 'a.txt', {}, 3])
    out = []
    for _ in range(r.randint(0, 8)):
        if r.random() < 0.1:
            out.append(r.choice([None, 'a.txt', 3, {}]))
            continue
        k = r.random()
        name = r.choice(ODD) if k < 0.1 else r.choice(['/tmp/a.txt', 'C:\\Users\\a\\b.pdf', 'dir/', 'a\\', '', 'plain', '/',
                                                       'x/y\\z.png']) if k < 0.5 \
            else r.choice(['/home/u/', 'C:\\d\\', '']) + edge_text(r, 200)
        size = r.choice(ODD) if r.random() < 0.15 else r.randint(-5, 2 ** 40) + r.choice([0, 0, 0.5, 0.49, -0.5])
        out.append({'name': name, 'size': size})
    return out


def gen_rect(r):
    if r.random() < 0.15:
        return r.choice([None, '__undefined', True, {}])
    return {f: (r.random() if r.random() < 0.85 else r.choice(ODD)) for f in ['x', 'y', 'width', 'height']}


def gen_risk(r):
    token = r.choice(ODD + ['']) if r.random() < 0.1 else edge_text(r, 200) if r.random() < 0.4 else 'tok-' + str(r.randint(0, 99))
    risk = {'token': token, 'op': r.choice(OPS * 2 + ['navigate', None]), 'risks': gen_risks(r),
            'origin': text_or_odd(r, 300), 'destination': text_or_odd(r, 4096), 'text': text_or_odd(r, 500),
            'dialog': text_or_odd(r, 1000), 'url': 'https://u.example/'}
    if r.random() < 0.7:
        risk['target'] = r.choice([None, 'button', 1]) if r.random() < 0.1 else \
            {'role': text_or_odd(r, 200), 'name': text_or_odd(r, 500)}
    if r.random() < 0.5:
        risk['fill'] = gen_fill(r)
    if r.random() < 0.6:
        risk['rect'] = gen_rect(r)
    if r.random() < 0.6 or risk['op'] == 'upload':
        risk['files'] = gen_files(r)
    return risk


def gen_scope(r):
    return {'k': 'A', 'modesOk': r.random() < 0.9, 'risks': gen_risks(r), 'modes': gen_modes(r),
            'requested': r.choice(['project', 'project', 'once', '__undefined', 'Project']), 'action': r.random() < 0.9,
            'remember': r.choice([True, True, False, '__undefined', 1, 0]), 'cwd': r.choice(['/p', '/p', ''])}


def gen_label(r):
    k = r.random()
    if k < 0.3:
        return ''.join(r.choice(['1', '2', '9', '0']) * r.randint(1, 6) + r.choice(['', ' ', 'a', '\n', '가']) for _ in range(r.randint(1, 25)))
    if k < 0.6:
        return edge_text(r, 80) + r.choice(['', '\nsecond 12345', '\n'])
    return ''.join(r.choice(ALPHA) for _ in range(r.randint(0, 120)))


def gen_cases():
    r = random.Random(args.seed)
    cases = []
    # Fixed boundaries: step limits.
    for n in [0, 1, 59, 60, 61, 199, 200, 201]:
        for held in sorted({0, min(n, 59), min(n, 60), min(n, 61), n}):
            for has in (False, True):
                for dropped in ['__undefined', 0, 3]:
                    cases.append({'k': 'S', 'images': [True] * held + [False] * (n - held), 'image': has, 'dropped': dropped})
    # Clip caps through the approval card fields and file names.
    for cap, field in [(300, 'origin'), (4096, 'destination'), (500, 'text'), (1000, 'dialog')]:
        for s in ['', 'a' * cap, 'a' * (cap + 1), 'a' * (cap - 1) + '😀', 'a' * (cap - 2) + '😀', 'a' * (cap - 1), '가' * (cap + 1),
                  '😀' * (cap // 2), '😀' * (cap // 2 + 1)]:
            risk = {'token': 't', 'op': 'click', 'risks': ['send'], field: s}
            cases.append({'k': 'G', 'aop': 'click', 'risk': risk, 'modes': ['site'] * 8})
    for role, name in [('a' * 200, 'a' * 500), ('a' * 201, 'a' * 501), ('a' * 199 + '😀', 'a' * 499 + '😀'), ('', ''), (3, None)]:
        for op in ['click', 'fill-profile']:
            cases.append({'k': 'G', 'aop': 'click', 'risk': {'token': 't', 'op': op, 'risks': [], 'target': {'role': role, 'name': name}},
                          'modes': ['ask'] * 8})
    for tok in ['__undefined', '', 'a', 'a' * 200, 'a' * 201, 'a' * 199 + '😀', 'a' * 198 + '😀', '😀' * 100, '😀' * 101, 7]:
        for aop in ['click', 'upload', 'navigate']:
            cases.append({'k': 'G', 'aop': aop, 'risk': {'token': tok, 'op': aop, 'risks': ['payment']}, 'modes': ['allow'] * 8})
    names = ['/a/' + 'f' * 200, '/a/' + 'f' * 201, 'C:\\x\\' + 'f' * 199 + '😀', 'dir/', '', 'a', 'b', 'c', 'd', 'e', 'f']
    cases.append({'k': 'G', 'aop': 'upload', 'risk': {'token': 't', 'op': 'upload', 'risks': ['upload'],
                  'files': [{'name': x, 'size': i * 1000 - 3000} for i, x in enumerate(names)]}, 'modes': ['site'] * 8})
    # Fill boundaries.
    for count in [-1, 0, 30, 31, 2 ** 53, 1.5, '__nan', '3', -0.0]:
        for index in [0, 1, 20, 21, 2.0, 1.5, '__undefined', -0.0]:
            cases.append({'k': 'F', 'fill': {'part': 'profile', 'kinds': KINDS + KINDS[:3] + ['x'], 'count': count,
                                             'section': 'named', 'index': index}})
    for v in ['__undefined', None, '__nan', '__inf', -1, 0, 0.5, 1.5, 2.5, -0.5, 99999.5, 100000, 100001, 1e300, '7']:
        cases.append({'k': 'Z', 'v': v})
    for s in ['', '\n', '123', '1234', '12345678', 'a' * 79 + '😀', 'a' * 78 + '😀', 'a' * 80, 'a' * 81, '1' * 4 * 20 + 'x',
              'a' * 77 + '1234', 'a' * 79 + '123', 'x\n' + 'y' * 100, '١٢٣٤٥']:
        cases.append({'k': 'L', 's': s})
    # Site risks / scope with every mode table shape.
    for modes in [['site'] * 8, ['allow'] * 8, ['ask'] * 8, ['site', 'allow', 'ask', 'site', 'allow', 'site', 'ask', 'site']]:
        for risks in [[], ['payment'], ['payment', 'payment'], ['delete', 'send'], ['credential', 'odd'], ['upload', 'submit', 'send']]:
            cases.append({'k': 'A', 'modesOk': True, 'risks': risks, 'modes': modes, 'requested': 'project', 'action': True,
                          'remember': True, 'cwd': '/p'})
    # Random.
    for _ in range(args.random):
        k = r.random()
        if k < 0.12:
            n = r.choice([r.randint(0, 210), r.randint(55, 65), r.randint(195, 205)])
            cases.append({'k': 'S', 'images': [r.random() < r.random() for _ in range(n)], 'image': r.random() < 0.6,
                          'dropped': r.choice(['__undefined', 0, r.randint(0, 50)])})
        elif k < 0.3:
            cases.append(gen_scope(r))
        elif k < 0.45:
            cases.append({'k': 'F', 'fill': gen_fill(r)})
        elif k < 0.85:
            risk = gen_risk(r)
            cases.append({'k': 'G', 'aop': r.choice([risk['op']] * 3 + OPS + ['navigate']), 'risk': risk, 'modes': gen_modes(r)})
        elif k < 0.9:
            cases.append({'k': 'Z', 'v': gen_number(r, -10, 100010)})
        else:
            cases.append({'k': 'L', 's': gen_label(r)})
    return cases


OUT_LLVM = ('impl Codes for sol::pruv_owned::PruvOwned<i64> { fn codes(&self) -> &[i64] { self.as_slice() } }\n'
            'impl Text for sol::pruv_owned::PruvOwned<u8> { fn bytes(&self) -> &[u8] { self.as_slice() } }\n'
            'type SolInts = sol::pruv_owned::PruvOwned<i64>;\n'
            'fn sol_ints(v: &[i64]) -> SolInts { SolInts::from_slice(v) }\n'
            'type SolBools = sol::pruv_owned::PruvOwned<bool>;\n'
            'fn sol_bools(v: &[bool]) -> SolBools { SolBools::from_slice(v) }')
OUT_RUST = ('type SolInts = Vec<i64>;\nfn sol_ints(v: &[i64]) -> SolInts { v.to_vec() }\n'
            'type SolBools = Vec<bool>;\nfn sol_bools(v: &[bool]) -> SolBools { v.to_vec() }')


def build(backend, src, tag, manifest):
    out = WORK / tag
    out.mkdir(exist_ok=True)
    built = g.compile_pruv('rs', str(src), str(out), backend, ['--manifest', str(manifest)])
    if built['rc']:
        return None, built['errors'] or built['stderr']
    extra = []
    if built['ll']:
        extra, err = g.build_llvm_objects(built['ll'], 'browcowork', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', built['rs'])
                       .replace('@HAND@', str(HERE / 'hand' / 'browcowork.rs'))
                       .replace('@OUTIMPL@', OUT_LLVM if built['ll'] else OUT_RUST))
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    return exe, None


def build_backend(backend):
    return build(backend, HERE / 'root.pruv', f'rs_{backend}', HERE / 'pruv.json')


def compare(exe, expect, lanes=('hand', 'pruv')):
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=600)
    if p.returncode:
        return None, p.stderr[-500:]
    diffs = []
    for i, (e, line) in enumerate(zip(expect, p.stdout.splitlines())):
        h, s = line.split('|')
        for lane, got in (('hand', h), ('pruv', s)):
            if lane in lanes and got != e:
                diffs.append((lane, i, e, got))
    return diffs, None


def judged_cases():
    cases = gen_cases()
    (WORK / 'cases.json').write_text(json.dumps(cases))
    lair = lair_copy()
    pieces, lines = check_cuts(lair)
    print(f'judge: {pieces} pieces, {lines} lines, each a run of lines of the Lair copy at {LAIR_COMMIT}')
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.json')], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    rows = [x.split('\t') for x in p.stdout.splitlines()]
    assert len(rows) == len(cases), (len(rows), len(cases))
    (WORK / 'cases.txt').write_text('\n'.join(r[3] for r in rows) + '\n')
    expect = [r[0] for r in rows]
    kd = {}
    for row in rows:
        if row[2] != '-':
            kd[row[2]] = kd.get(row[2], 0) + 1
    kinds = {}
    for cs, e in zip(cases, expect):
        kinds.setdefault(cs['k'], [0, set()])
        kinds[cs['k']][0] += 1
        kinds[cs['k']][1].add(e)
    print('judge: ' + ', '.join(f'{k} {n} ({len(a)} distinct answers)' for k, (n, a) in kinds.items()))
    print(f'judge: known differences (spec != lair): {kd or "none"}')
    return cases, expect, kd


def show_err(err):
    for e in (err if isinstance(err, list) else [err]):
        print('  ', json.dumps(e)[:400] if not isinstance(e, dict) else
              f"{e.get('line')} {e.get('code')} {e.get('message', '')[:110]} {json.dumps(e.get('counterexample', {}))[:240]}")


def run_cases(cases, expect, kd):
    failed = False
    for _, backend in c.PAIRS:
        exe, err = build_backend(backend)
        if err:
            print(f'rs/{backend}: compile/verify failed:')
            failed = True; show_err(err)
            continue
        diffs, err = compare(exe, expect)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        by = {}
        for d in diffs:
            by[d[0]] = by.get(d[0], 0) + 1
        print(f'rs/{backend}: {len(cases)} cases, {len(diffs)} unexplained differences {by}; known differences vs lair: {kd or "none"}')
        for d in diffs[:12]:
            print('  DIFF', d, json.dumps(cases[d[1]], ensure_ascii=False)[:200])
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (code only; a verifier rejection counts as killed)
MUTANTS = [
    ('step-limit-gt', [('if count >= step_limit() {', 'if count > step_limit() {', 1)]),
    ('image-limit-gt', [('if held >= step_image_limit() {', 'if held > step_image_limit() {', 1)]),
    ('site-no-pass-check', [('if always_ask(r) || !passes(r, modes) {', 'if always_ask(r) {', 1)]),
    ('site-keeps-allow', [('vec_get::<i64>(modes, kind) == mode_site();', 'vec_get::<i64>(modes, kind) >= mode_site();', 1)]),
    ('scope-ignores-remember', [('if !project || !remember || !has_cwd {', 'if !project || !has_cwd {', 1)]),
    ('cut-keeps-pair-half', [('if units + size > max {', 'if units + 1 > max {', 1)]),
    ('cut-one-over', [('if units + size > max {', 'if units + size > max + 1 {', 1)]),
    ('name-clip-200', [('  } else if field == 2 {\n    return 500;', '  } else if field == 2 {\n    return 200;', 1)]),
    ('tail-only-slash', [('if c == 47 || c == 92 {', 'if c == 47 {', 1)]),
    ('files-six', [('if len(out) >= 5 {', 'if len(out) >= 6 {', 1)]),
    ('file-bytes-no-clamp', [('  if value < 0 {\n    return 0;\n  }\n  return value;', '  return value;', 1)]),
    ('image-no-cap', [('  } else if value > 100000 {\n    return 100000;\n  }', '  }', 1)]),
    ('fill-no-dedup', [('if k >= 0 && k < profile_kinds() && !seen[k] {', 'if k >= 0 && k < profile_kinds() {', 1)]),
    ('fill-count-29', [('      c = fill_fields();', '      c = fill_fields() - 1;', 1)]),
    ('fill-index-0', [('if index_kind == 1 && index >= 1 && index <= fill_profiles() {',
                       'if index_kind == 1 && index >= 0 && index <= fill_profiles() {', 1)]),
    ('grant-201', [('cut_end(token, 0, 200) == len(token)', 'cut_end(token, 0, 201) == len(token)', 1)]),
    ('risks-no-unknown', [('  if len(out) == 0 {\n    out = vec_push::<i64>(move out, unknown_risk());\n  }\n', '', 1)]),
    ('risks-no-dedup', [('if r >= 0 && r < risk_kinds() && !seen[r] {', 'if r >= 0 && r < risk_kinds() {', 1)]),
    ('target-ignores-op', [('return has_target && op != op_fill_profile();', 'return has_target;', 1)]),
    ('label-run-3', [('if e - k >= 4 {', 'if e - k >= 3 {', 1)]),
    ('label-81', [('if units + size > 80 {', 'if units + size > 81 {', 1)]),
]


def run_mutants(expect):
    src = (HERE / 'root.pruv').read_text()
    mdir = WORK / 'mutants'
    mdir.mkdir(exist_ok=True)
    (mdir / 'pruv.json').write_text((HERE / 'pruv.json').read_text())
    results = []
    for (_, backend), (name, edits) in [(b, m) for b in c.PAIRS for m in MUTANTS]:
        m = src
        for old, new, count in edits:
            assert m.count(old) == count, (name, old, m.count(old))
            m = m.replace(old, new)
        (mdir / 'root.pruv').write_text(m)
        exe, err = build(backend, mdir / 'root.pruv', f'mut_{backend}_{name}', mdir / 'pruv.json')
        if err:
            code = err[0].get('code') if isinstance(err, list) and err else str(err)[:60]
            status = f'rejected ({code})'
        else:
            res, rerr = compare(exe, expect, lanes=('pruv',))
            status = 'detected (runner failed)' if rerr else f'detected ({len(res)} cases)' if res else 'SURVIVED'
        results.append({'backend': backend, 'mutant': name, 'status': status})
        print(f'rs/{backend} mutant {name}: {status}', flush=True)
    (WORK / 'mutants.json').write_text(json.dumps(results, indent=1))
    return any(r['status'] == 'SURVIVED' for r in results)


# ---------------------------------------------------------------- perf (smoke only)
def run_perf():
    for _, backend in c.PAIRS:
        exe, err = build_backend(backend)
        if err:
            print(f'rs/{backend}: off ({json.dumps(err)[:160]})'); continue
        rows = {}
        for n in args.calls.split(','):
            p = subprocess.run([str(exe), 'perf', str(args.rounds), n], capture_output=True, text=True, timeout=1800)
            if p.returncode:
                print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); break
            for line in p.stdout.splitlines():
                j = json.loads(line)
                rows[(j['lane'], j['n'])] = j
        print(f'\nrs/{backend} perf, smoke, loaded (median ns over {args.rounds} rounds of n calls; ratio = Pruv / hand)')
        for (lane, n), j in sorted(rows.items(), key=lambda kv: (kv[0][1], kv[0][0])):
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                ok = 'same' if j['check'] == h['check'] else 'CHECK DIFFERS'
                print(f"  {lane[:-5]:<6} calls={n:<7} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']} {ok}")


failed = False
if args.only in (None, 'cases', 'mutants'):
    cases, expect, kd = judged_cases()
    if args.only in (None, 'cases'):
        failed |= run_cases(cases, expect, kd)
    if args.only in (None, 'mutants'):
        failed |= run_mutants(expect)
if args.only in (None, 'perf'):
    run_perf()
sys.exit(1 if failed else 0)
