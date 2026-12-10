"""LMAP-A / LMAP-AAC runner: generated cases (boundaries + random + fixed) judged by Node on the Lair sources at
dc75b4738, hand Rust and Pruv compared on rs/rust and rs/llvm; mutants of root.pruv; a structure check against the
hand; a small perf cell (M/L) against hand. The Lair repo is $LAIR_REPO (default ~/Projects/lair), or --lair-copy DIR.
usage: run.py [--only cases|mutants|perf|structure] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, json, math, os, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
REPO = HERE.parents[2]
LAIR = Path(os.environ.get('LAIR_REPO', Path.home() / 'Projects/lair'))
LAIR_COMMIT = 'dc75b4738'
sys.path.insert(0, str(REPO / 'tests'))
import llvm_lto  # noqa: E402

# The Lair lines judged, asserted by number and sha256 (of the lines joined by '\n') at LAIR_COMMIT. The first two are
# whole files that Node imports; the rest go to ranges.json and run inside judge.mjs.
GUEST = 'src/host/guest-page-number.ts'
KINDS = 'src/documents/kinds.ts'
SPEECH = 'src/speech/index.ts'
BOX = 'src/dialog/message-box.ts'
RANGES = [
    ('guest', GUEST, 1, 9, '1b0be0f67d99b675482fb88d98be57ae72e48244269e0a382515b0442df0289a'),
    ('kinds', KINDS, 1, 27, 'e45184c62c8b24aee551badf29558c2ef33cae588426da6595608a74b1b263a4'),
    ('speech:32-33', SPEECH, 32, 33, '6088ac905713847076d37f5f53fd41d4bd9d700273668f3dca98b60b4c620223'),
    ('speech:94', SPEECH, 94, 94, '60f77241bc32f0f663c68fadb4d9ab74e7c73c62a298cefec8d78f4f36ba3e9f'),
    ('box:37-41', BOX, 37, 41, '58c0a13b4cffd7706e054abcf1cdb9ad394141b493f65fdb6502ddc2a48c21d9'),
    ('box:73', BOX, 73, 73, '50ae70565fba08d6558192080d628b88a69440e88a3ed7a0cac6aec5cc9635a3'),
    ('box:79-94', BOX, 79, 94, 'b8d8477be29919d198431058a521c64a14b102bdea2b6538f67b544667b18910'),
    ('box:105-106', BOX, 105, 106, '088cafc0f2648f48c1a2aea5048539fb6f8c5c695546769c6be8e70b15920a05'),
]
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf', 'structure'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=3000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--sizes', default='10000,1000000', help='perf n for the M and L cells')
ap.add_argument('--lair-copy', help='a folder holding the four Lair files at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
FLAGS = ['--manifest', str(HERE / 'pruv.json')]
ROOT, HAND = HERE / 'root.pruv', HERE / 'hand/guards.rs'
I64 = 2 ** 63

# Known differences (README.md): the case is judged by the spec judge instead of the TS output.
KNOWN = {'kelvin': 'TS toLowerCase maps U+212A KELVIN SIGN to k; the port compares ASCII case-insensitively (KD-1)'}


# ---------------------------------------------------------------- cases
def source_text(path):
    if args.lair_copy:
        return (Path(args.lair_copy) / path).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{path}'], capture_output=True, text=True,
                          check=True).stdout


def lair_copy():
    """The judged lines as of LAIR_COMMIT: the two imported files at their paths, the other ranges in ranges.json."""
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    parts = {}
    for key, path, first, last, digest in RANGES:
        w = '\n'.join(source_text(path).split('\n')[first - 1:last])
        assert hashlib.sha256(w.encode()).hexdigest() == digest, (path, first, last)
        if path in (GUEST, KINDS):
            (dst / path).parent.mkdir(parents=True, exist_ok=True)
            (dst / path).write_text(w + '\n')
        else:
            parts[key] = w
    (dst / 'ranges.json').write_text(json.dumps(parts))
    print(f'source: {sum(b - a + 1 for _, _, a, b, _ in RANGES)} lines in {len(RANGES)} ranges match {LAIR_COMMIT}')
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
    for b in [0, 1, 2, 447998, 447999, 448000, 448001, 448002, 448003, 896000, 447997, 448004, 2 ** 40]:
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


def fixed_cases():
    """Inputs the random families rarely or never make (GAPS LMAPWXWY-T1)."""
    cases = []
    for b in map(chr, range(32)):
        for name in [f'a{b}.pdf', f'a.p{b}df', f'a.pdf{b}', f'dir/{b}.txt', f'a.md/{b}']:
            cases.append({'p': 'K', 'name': name})
    for name in ['', '...', '////', '\\\\\\', './.', '../..', '/.pdf', './..pdf']:
        cases.append({'p': 'K', 'name': name})
    for x in [0, 1, 2147483647, 2147483648, -1]:
        cases.append({'p': 'G', 'v': {'t': 'num', 'v': x}})
    for v in [{'t': 'neg0'}, {'t': 'nan'}, {'t': 'num', 'v': 1.5}, {'t': 'big', 'v': str(2 ** 53 + 1)}]:
        cases.append({'p': 'G', 'v': v})

    def ev(code, at, shift=False, comp=False):
        e = {'code': code, 'shift': shift, 'comp': comp, 'at': at,
             'key': ['Escape', 'Tab', 'Enter', ' ', 'a', ''][code]}
        if code == 5:
            e['click'] = True
        return e

    def box(count, default_id, cancel_id, events):
        cases.append({'p': 'D', 'count': count, 'def': default_id, 'cancel': cancel_id, 'events': events})

    # ids negative, equal, out of range; no events; no buttons
    for count in (0, 1, 3):
        for d, k in [(-1, -1), (0, 0), (count - 1, 0), (count, count), (-7, 99), (99, -7), (2 ** 52, -2 ** 52)]:
            box(count, d, k, [])
            box(count, d, k, [ev(2, -1), ev(0, -1)])
            box(count, d, k, [ev(0, -1), ev(3, -1)])
    # every event with focus outside and on the last button, with each flag pair
    for count in (1, 3):
        for code in range(6):
            for at in (-1, count - 1):
                for shift in (False, True):
                    for comp in (False, True):
                        box(count, 0, count - 1, [ev(code, at, shift, comp), ev(0, at, shift, comp)])
    # Tab and Shift-Tab at both ends; clicks after an answer; positions past the buttons
    for count in (1, 2, 5):
        box(count, 0, 1, [ev(1, 0), ev(1, 0, True), ev(1, count - 1), ev(1, count - 1, True)])
        box(count, 0, 1, [ev(5, 0), ev(5, count - 1), ev(0, -1), ev(2, -1)])
        box(count, 0, 1, [ev(0, -1), ev(5, 0)])
        box(count, 0, 1, [ev(1, count), ev(5, count), ev(5, -1), ev(0, count + 3), ev(0, -1)])
    box(0, 0, 0, [ev(0, -1), ev(1, -1), ev(2, -1), ev(5, 0)])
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
        clang = os.environ.get('PRUV_CLANG') or shutil.which('clang') or 'clang'
        extra, err = llvm_lto.host_objects(g.RUSTC, clang, built['ll'], REPO / 'pruvc/runtime.c', str(out), 'gen')
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', built['rs'])
                       .replace('@HAND@', str(HAND)))
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    return exe, None


def judged_cases():
    cases = gen_cases()
    fixed = fixed_cases()
    by = {p: sum(cs['p'] == p for cs in cases) for p in 'GAKD'}
    print(f'cases: {len(cases)} generated {by} + {len(fixed)} fixed')
    cases += fixed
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
TAB_SHIFT = 'if a == 0 { return KeyAction::Focus(last); }'
DEFAULT_KEY = 'Input::Enter | Input::Space if !composing && at == None'
MUTANTS = [
    ('guest_max_lt', 'Some(n) if n >= 1 && n <= GUEST_PAGE_NUMBER_MAX', 'Some(n) if n >= 1 && n < GUEST_PAGE_NUMBER_MAX'),
    ('guest_min_0', 'Some(n) if n >= 1 && n <= GUEST_PAGE_NUMBER_MAX', 'Some(n) if n >= 0 && n <= GUEST_PAGE_NUMBER_MAX'),
    ('audio_lt', 'pcm_bytes <= 2 * FAST_WINDOW_SAMPLES', 'pcm_bytes < 2 * FAST_WINDOW_SAMPLES'),
    ('audio_half', 'pcm_bytes <= 2 * FAST_WINDOW_SAMPLES', 'pcm_bytes / 2 <= FAST_WINDOW_SAMPLES'),
    ('tab_shift_lt', TAB_SHIFT, 'if a < 0 { return KeyAction::Focus(last); }'),
    ('answer_no_latch', '    self.answered = true;\n    return Some(index);', '    return Some(index);'),
    ('enter_ignores_comp', DEFAULT_KEY, 'Input::Enter | Input::Space if at == None'),
    ('focus_any_default', 'if self.default_id >= 0 && usize(self.default_id) < self.count {', 'if usize(self.default_id) < self.count {'),
    ('ext_dot_first', 'if dot > start + 1 {', 'if dot > start {'),
    ('ext_no_backslash', 'name[start - 1] != 92', 'name[start - 1] != 93'),
    ('ext_upper_z', 'if c >= 65 && c <= 90 { c = c + 32; }', 'if c >= 65 && c <= 89 { c = c + 32; }'),
    ('text_drop_svg', '"sql", "svg"', '"sql", "svgz"'),
    ('csv_drop_tsv', 'ext_is(ext, "csv") || ext_is(ext, "tsv")', 'ext_is(ext, "csv")'),
    ('at_none_as_0', '      _ => { act = d.key(e.input, e.shift, e.composing, e.at); }',
     '      None => { act = d.key(e.input, e.shift, e.composing, Some(0)); }\n      _ => { act = d.key(e.input, e.shift, e.composing, e.at); }'),
    ('tab_shift_wrap_at_1', TAB_SHIFT, 'if a <= 1 { return KeyAction::Focus(last); }'),
    ('space_ignores_comp', DEFAULT_KEY, 'Input::Enter | Input::Space if (!composing || input == Input::Space) && at == None'),
    ('guest_max_2p31', 'pub const GUEST_PAGE_NUMBER_MAX: i64 = 2147483647;', 'pub const GUEST_PAGE_NUMBER_MAX: i64 = 2147483648;'),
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
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']} "
                      f"peak {j['peak']}/{h['peak']} check {'ok' if j['check'] == h['check'] else 'DIFF'}")


# ---------------------------------------------------------------- structure
def check_structure():
    """root.pruv against the hand: the same fns (methods included) and the same types (structs / enums with their member
    names) in file order, and per fn the same count of loops, vector reservations and pushes."""
    hand = re.sub(r'//[^\n]*', '', HAND.read_text())
    root = re.sub(r'(?m)^\s*//[^\n]*', '', ROOT.read_text())

    def fns(src):
        return re.findall(r'^\s*(?:pub )?fn (\w+)', src, re.M)

    def types(src):
        out = []
        for kind, name, body in re.findall(r'^(?:pub )?(struct|enum) (\w+) \{(.*?)\}', src, re.M | re.S):
            body = re.sub(r'\([^)]*\)', '', body)
            out.append((kind, name, tuple(re.sub(r'^pub ', '', m.strip()).split(':')[0] for m in body.split(',') if m.strip())))
        return out

    def body(src, name):
        m = re.search(rf'^([ \t]*)(?:pub )?fn {name}\b', src, re.M)
        return src[m.start():src.index(f'\n{m.group(1)}}}\n', m.start())]

    diffs = 0
    hf, rf = fns(hand), fns(root)
    if hf != rf:
        diffs += 1
        print(f'fns differ: hand {hf}\n  root {rf}')
    ht, rt = types(hand), types(root)
    if ht != rt:
        diffs += 1
        print(f'types differ: hand {ht}\n  root {rt}')
    for name in hf:
        if name not in rf:
            continue
        h = tuple(len(re.findall(p, body(hand, name))) for p in (r'\bwhile ', r'Vec::with_capacity\(', r'\.push\('))
        r = tuple(len(re.findall(p, body(root, name))) for p in (r'\bwhile ', r'vec_reserve::', r'vec_push::'))
        if h != r:
            diffs += 1
            print(f'  {name}: hand loops/reservations/pushes {h}, root {r}')
    print(f'structure diff vs hand: {diffs} ({len(hf)} fns, {len(ht)} types)')
    return bool(diffs)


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
