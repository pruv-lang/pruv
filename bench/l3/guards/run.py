"""LMAP-A runner: generated cases (boundaries + random) judged by Node on the Lair sources at 657ef63e, hand Rust and
Pruv compared on rs/rust and rs/llvm; mutants of root.pruv; a small perf cell (M/L) against hand.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N]"""
import sys
sys.dont_write_bytecode = True
import argparse, importlib.util, json, math, random, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path('/Users/spica4345/Projects/lair')
LAIR_COMMIT = '657ef63e'
LAIR_FILES = ['src/host/guest-page-number.ts', 'src/documents/kinds.ts']
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=3000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--sizes', default='10000,1000000', help='perf n for the M and L cells')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
FLAGS = ['--manifest', str(HERE / 'pruv.json')]
I64 = 2 ** 63

# Known differences (README.md): the case is judged by the spec judge instead of the TS output.
KNOWN = {'kelvin': 'TS toLowerCase maps U+212A KELVIN SIGN to k; the port compares ASCII case-insensitively (KD-1)'}


# ---------------------------------------------------------------- cases
def lair_copy():
    """kinds.ts and guest-page-number.ts as of LAIR_COMMIT (and what they import), read with git show."""
    dst = WORK / 'lair'
    for f in LAIR_FILES:
        p = subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{f}'], capture_output=True, text=True)
        if p.returncode == 0:
            (dst / f).parent.mkdir(parents=True, exist_ok=True)
            (dst / f).write_text(p.stdout)
    return dst


def guest_option(v):
    """The JSON layer: Some(n) for a number that is an exact integer in i64 range, None otherwise."""
    if v['t'] == 'num':
        x = v['v']
    elif v['t'] == 'big':
        x = float(int(v['v']))
    elif v['t'] == 'neg0':
        x = -0.0
    else:
        return None
    if isinstance(x, bool) or not math.isfinite(x) or x != int(x) or not (-I64 <= int(x) < I64):
        return None
    return int(x)


EXTS = ['pdf', 'docx', 'xlsx', 'csv', 'tsv', 'png', 'jpg', 'jpeg', 'webp', 'gif', 'bmp', 'tif', 'tiff', 'txt', 'md',
        'markdown', 'log', 'json', 'jsonl', 'yaml', 'yml', 'xml', 'html', 'htm', 'css', 'ini', 'toml', 'cfg', 'conf', 'env',
        'rst', 'tex', 'srt', 'vtt', 'js', 'mjs', 'cjs', 'ts', 'tsx', 'jsx', 'py', 'rb', 'go', 'rs', 'java', 'kt', 'swift',
        'c', 'h', 'cc', 'cpp', 'hpp', 'cs', 'php', 'sh', 'bat', 'ps1', 'sql', 'svg', 'pptx', 'ppt', 'hwp', 'hwpx', 'doc',
        'xls', 'odt', 'ods', 'odp', 'rtf', 'pages', 'numbers', 'key', 'zip', 'epub']
NEAR = ['', 'pd', 'pdff', 'docx ', 'xlsxx', 'cs v', 'tar', 'gz', 'exe', 'jsonc', 'mdx', 'ke', 'k', 'pages1', 'z', 'é',
        'pdf\u0130', 'zİp', 'ﬀ', 'ß', 'Ÿ', '한글']
OTHER_KEYS = ['a', 'Esc', 'escape', 'enter', 'Space', 'Spacebar', 'ArrowDown', 'Shift', 'Escape ', 'Tab\t', '', 'Unidentified']


def rand_case(r, ext):
    up = ''.join(ch.upper() if r.random() < 0.5 else ch for ch in ext)
    stem = r.choice(['', 'a', 'file', '.', '..', '.hidden', 'x.y', 'my file', '사진', 'a\\b', 'C:'])
    dirpart = r.choice(['', '/', 'dir/', 'C:\\Users\\me\\', 'a/b\\c/', './', '..\\', 'dir.x/', 'dir/.git/'])
    dot = r.choice(['.', '.', '.', '..', ''])
    tail = r.choice(['', '', '', '/', '\\', '.'])
    return dirpart + stem + dot + up + tail


def gen_cases():
    r = random.Random(args.seed)
    cases = []
    # guest page: integer boundaries and every non-integer kind
    for x in [0, 1, 2, -1, 2147483646, 2147483647, 2147483648, -2147483648, 4294967296, 9007199254740991,
              9007199254740992, -9007199254740991, 1.0, 1.5, 0.5, 2147483647.5, 2147483646.9999999, 1e-300, 3e9]:
        cases.append({'p': 'G', 'v': {'t': 'num', 'v': x}})
    for v in [{'t': 'nan'}, {'t': 'inf', 'neg': False}, {'t': 'inf', 'neg': True}, {'t': 'neg0'},
              {'t': 'big', 'v': str(2 ** 63)}, {'t': 'big', 'v': str(2 ** 63 - 1)}, {'t': 'big', 'v': str(-2 ** 63)},
              {'t': 'big', 'v': str(10 ** 30)}, {'t': 'str', 'v': '5'}, {'t': 'str', 'v': ''}, {'t': 'null'},
              {'t': 'undef'}, {'t': 'bool', 'v': True}]:
        cases.append({'p': 'G', 'v': v})
    for _ in range(args.random // 4):
        k = r.random()
        x = r.randint(-5, 5) if k < 0.3 else r.randint(2147483640, 2147483655) if k < 0.6 else \
            r.randint(-2 ** 62, 2 ** 62) if k < 0.8 else r.uniform(-1e10, 1e10)
        cases.append({'p': 'G', 'v': {'t': 'num', 'v': x}})
    # speech window: both sides of 448000 (odd byte lengths included), both flags
    for b in [0, 1, 2, 447998, 447999, 448000, 448001, 448002, 448003, 896000, -1, -2, 2 ** 40]:
        for fw in (False, True):
            cases.append({'p': 'A', 'fw': fw, 'bytes': b})
    for _ in range(args.random // 4):
        cases.append({'p': 'A', 'fw': r.random() < 0.7, 'bytes': r.choice([r.randint(447000, 449000), r.randint(0, 10 ** 7)])})
    # kinds: every table entry in mixed case, near misses, path shapes
    for e in EXTS + NEAR:
        for name in [f'a.{e}', f'A.{e.upper()}', f'.{e}', f'dir/x.{e}', f'C:\\x\\y.{e}', f'x.{e}/', f'x.{e}\\z', e]:
            cases.append({'p': 'K', 'name': name})
    for name in ['', '.', '..', 'a.', 'a..', '/.', '\\.x', 'a/.x', 'a\\b.c/d', 'a.b/c', '/', '\\', 'a.\u212Aey', 'a.\u212At']:
        cases.append({'p': 'K', 'name': name})
    for _ in range(args.random):
        cases.append({'p': 'K', 'name': rand_case(r, r.choice(EXTS + NEAR))})
    # dialog: counts 0..5, ids around the range, random event runs
    for _ in range(args.random // 2):
        count = r.choice([0, 1, 1, 2, 3, 5])
        d = {'p': 'D', 'count': count, 'def': r.randint(-2, count + 1), 'cancel': r.randint(-2, count + 1), 'events': []}
        for _ in range(r.randint(0, 6) if count else 1):
            at = r.randint(-1, max(count - 1, -1)) if count else -1
            code = r.choice([0, 1, 1, 2, 2, 3, 4, 5])
            ev = {'code': code, 'shift': r.random() < 0.4, 'comp': r.random() < 0.3, 'at': at}
            if code == 5:
                if at < 0:
                    ev['at'] = at = 0
                ev['click'] = True
            ev['key'] = ['Escape', 'Tab', 'Enter', ' ', r.choice(OTHER_KEYS), ''][code]
            d['events'].append(ev)
        cases.append(d)
    return cases


def harness_line(cs):
    if cs['p'] == 'G':
        o = guest_option(cs['v'])
        return 'G 0' if o is None else f'G 1 {o}'
    if cs['p'] == 'A':
        return f"A {int(cs['fw'])} {cs['bytes']}"
    if cs['p'] == 'K':
        return 'K ' + cs['name'].encode().hex()
    ev = cs['events']
    nums = [cs['count'], cs['def'], cs['cancel'], len(ev)] + [e['code'] for e in ev] + [int(e['shift']) for e in ev] \
        + [int(e['comp']) for e in ev] + [e['at'] for e in ev]
    return 'D ' + ' '.join(map(str, nums))


def known(cs):
    if cs['p'] == 'K' and '\u212A' in cs['name']:
        return 'kelvin'
    return None


def spec_judge(cs, why):
    """The spec answer for a known difference: ASCII case-insensitive extension (KD-1), so U+212A matches nothing."""
    assert why == 'kelvin'
    return 'unknown'


def build(backend, src, tag):
    out = WORK / tag
    out.mkdir(exist_ok=True)
    built = g.compile_pruv('rs', str(src), str(out), backend, FLAGS)
    if built['rc']:
        return None, built['errors'] or built['stderr']
    extra = []
    if built['ll']:
        extra, err = g.build_llvm_objects(built['ll'], 'guards', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', built['rs'])
                       .replace('@HAND@', str(HERE / 'hand' / 'guards.rs')))
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    return exe, None


def judged_cases():
    cases = gen_cases()
    (WORK / 'cases.json').write_text(json.dumps(cases))
    lair = lair_copy()
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.json')], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    expect = p.stdout.splitlines()
    assert len(expect) == len(cases)
    (WORK / 'cases.txt').write_text('\n'.join(harness_line(cs) for cs in cases) + '\n')
    return cases, expect


def compare(exe, cases, expect, lanes=('hand', 'pruv')):
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=600)
    if p.returncode:
        return None, p.stderr[-500:]
    got = p.stdout.splitlines()
    diffs, kd = [], {}
    for cs, e, line in zip(cases, expect, got):
        h, s = line.split('|')
        why = known(cs)
        want = e
        if why:
            want = spec_judge(cs, why)
            if e != want:
                kd[why] = kd.get(why, 0) + 1
        res = {'hand': h, 'pruv': s}
        for lane in lanes:
            if res[lane] != want:
                diffs.append((lane, cs, want, res[lane]))
    return (diffs, kd), None


def run_cases(cases, expect):
    failed = False
    for _, backend in c.PAIRS:
        exe, err = build(backend, HERE / 'root.pruv', f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        res, err = compare(exe, cases, expect)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        diffs, kd = res
        by = {}
        for _, cs, _, _ in diffs:
            by[cs['p']] = by.get(cs['p'], 0) + 1
        print(f'rs/{backend}: {len(cases)} cases, {len(diffs)} unexplained differences {by}; known differences judged by '
              f'spec: {kd}')
        for d in diffs[:10]:
            print('  DIFF', d)
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits of root.pruv)
MUTANTS = [
    ('guest_max_lt', 'Some(n) if n >= 1 && n <= GUEST_PAGE_NUMBER_MAX', 'Some(n) if n >= 1 && n < GUEST_PAGE_NUMBER_MAX'),
    ('guest_min_0', 'Some(n) if n >= 1 && n <= GUEST_PAGE_NUMBER_MAX', 'Some(n) if n >= 0 && n <= GUEST_PAGE_NUMBER_MAX'),
    ('audio_lt', 'pcm_bytes <= 2 * FAST_WINDOW_SAMPLES', 'pcm_bytes < 2 * FAST_WINDOW_SAMPLES'),
    ('audio_half', 'pcm_bytes <= 2 * FAST_WINDOW_SAMPLES', 'pcm_bytes / 2 <= FAST_WINDOW_SAMPLES'),
    ('tab_shift_lt', 'if at <= 0 { return KeyAction::Focus(last); }', 'if at < 0 { return KeyAction::Focus(last); }'),
    ('answer_no_latch', '    self.answered = true;\n    return Some(index);', '    return Some(index);'),
    ('enter_ignores_comp', 'Key::Enter | Key::Space if !composing && at < 0', 'Key::Enter | Key::Space if at < 0'),
    ('focus_any_default', 'if self.default_id >= 0 && self.default_id < self.count {', 'if self.default_id < self.count {'),
    ('ext_dot_first', 'if dot > start + 1 {', 'if dot > start {'),
    ('ext_no_backslash', 'name[start - 1] != 92', 'name[start - 1] != 93'),
    ('ext_upper_z', 'if c >= 65 && c <= 90 { c = c + 32; }', 'if c >= 65 && c <= 89 { c = c + 32; }'),
    ('text_drop_svg', '"sql", "svg"', '"sql", "svgz"'),
    ('csv_drop_tsv', 'ext_is(ext, "csv") || ext_is(ext, "tsv")', 'ext_is(ext, "csv")'),
]


def run_mutants(cases, expect):
    src = (HERE / 'root.pruv').read_text()
    mdir = WORK / 'mutants'
    mdir.mkdir(exist_ok=True)
    (mdir / 'pruv.json').write_text((HERE / 'pruv.json').read_text())
    results = []
    for name, old, new in MUTANTS:
        assert src.count(old) == 1, name
        (mdir / 'root.pruv').write_text(src.replace(old, new))
        global FLAGS
        saved, FLAGS = FLAGS, ['--manifest', str(mdir / 'pruv.json')]
        try:
            exe, err = build('rust', mdir / 'root.pruv', f'mut_{name}')
        finally:
            FLAGS = saved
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
        exe, err = build(backend, HERE / 'root.pruv', f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); continue
        rows = {}
        for n in args.sizes.split(','):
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
                print(f"  {lane[:-5]:<12} n={n:<8} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']}")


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
