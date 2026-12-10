"""LMAP-P runner (re-pinned by LMAP-ADB to Lair dc75b4738): fixed and generated cases judged by Node on the judged line
ranges of the pinned Lair sources, hand Rust and Pruv compared on rs/rust and rs/llvm. Structure check (fns and types),
mutants of root.pruv on both back ends, a small perf cell (M/L, time and memory) against hand.
usage: run.py [--only cases|structure|mutants|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import os
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, json, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = 'dc75b4738'
DOOR, SINGLE = 'src/shared/cli-door.ts', 'src/desktop/single-instance.ts'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'structure', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=3000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--sizes', default='10000,1000000', help='perf n (argv lists) for the M and L cells')
ap.add_argument('--lair-copy', help='a folder holding the two files at LAIR_COMMIT under src/ (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
SRC, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/launch.rs'
# The judged lines at LAIR_COMMIT: (file, first line, last line, sha256 of the lines joined by '\n'). Each range is
# asserted by number and hash, so a different file cannot pass. In order: the three flag constants, `LaunchPurpose`,
# `classifyLaunch`, `dataDirArgument`, `VALUE_FLAGS`, `withoutValueFlag`, `withoutStandaloneFlag`, `hasStandaloneFlag`.
RANGES = [
    (DOOR, 20, 20, '6179c46a266789b43a4bc3b0190882d66a651ab69c722d9c811973ff9bae82e6'),
    (DOOR, 21, 21, 'fe86532da0febc6ff1988cbfb7959392e3a82ebb352c9158a722759c32218936'),
    (DOOR, 31, 31, '26cb144a5111b2dd85954180e00f0787026ea3a36ff74adb7147edcd2d0b6c1b'),
    (SINGLE, 19, 19, '9bbff7d917593c531c09aa1d0e25f7c1b9bd6adb2b51f0c99632a2c87706dbb2'),
    (SINGLE, 35, 51, 'e1209b40bbc34f34ab44e02cd2f23f82c63e902d457bf119e1bd88fa8c4228fb'),
    (SINGLE, 58, 65, 'c741b91504a4c936fe1276f8e34115d6feba7fb197b19578437d465b96cf8bcf'),
    (SINGLE, 68, 68, 'e2f3927f6c4b7109eefe8bdd677409a3f8105084149743193bdfa05c021c0281'),
    (SINGLE, 71, 80, '137470b3bc070c9ecea2c8a7c888c0b85aa04a30818061d8e983a15b7e26df22'),
    (SINGLE, 151, 162, '515dd218d1979d585d69e391e34e6983ebdc737c4b587b3d5713f7bc4d677258'),
    (SINGLE, 165, 172, '6d332a254ab0b88647c718027c822e41331422477692f116a739ae97b72516f0'),
]
EXPORT = 'export { dataDirArgument };'
# spec.ts: the judged text with `.trim()` replaced by a strip of ASCII 9..13 and 32 (README KD-1).
TRIM_CALL, TRIM_HITS = r'\.trim\(\)', 1
ASCII_TRIM = ".replace(/^[\\t\\n\\v\\f\\r ]+|[\\t\\n\\v\\f\\r ]+$/g, '')"


# ---------------------------------------------------------------- cases
def source_text(path):
    if args.lair_copy:
        return (Path(args.lair_copy) / path).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{path}'], capture_output=True, text=True,
                          check=True).stdout


def lair_copy():
    """launch.ts (the judged ranges and one export) and spec.ts (launch.ts with the KD-1 edit)."""
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    cuts = []
    for path, a, b, h in RANGES:
        w = '\n'.join(source_text(path).split('\n')[a - 1:b])
        assert hashlib.sha256(w.encode()).hexdigest() == h, (path, a, b)
        cuts.append(w)
    print(f'source: {sum(b - a + 1 for _, a, b, _ in RANGES)} lines in {len(RANGES)} ranges match {LAIR_COMMIT} (number, sha256)')
    text = '\n'.join(cuts + [EXPORT]) + '\n'
    (dst / 'launch.ts').write_text(text)
    spec_text, hits = re.subn(TRIM_CALL, lambda _: ASCII_TRIM, text)
    assert hits == TRIM_HITS, hits
    (dst / 'spec.ts').write_text(spec_text)
    return dst


FLAGS = ['--lair-link', '--lair-cli-start', '--data-dir', '--work-root', '--lair-quit', '--backup-records-to', '--']
# Words near every boundary: flags, their `=` forms (empty and not), `--` words, blanks (ASCII and the KD-1 Unicode
# spaces), near-miss prefixes, multibyte text.
WORDS = (FLAGS + [f + '=' for f in FLAGS] + [f + '=v' for f in FLAGS] + [f + '=--x' for f in FLAGS]
         + ['', ' ', '\t', '\n\r', '\x0b\x0c', ' \t ', '\u00a0', '\u3000', '\ufeff', '\u2028', ' \u00a0 ', '\u0085', '\u200b',
            '--x', '-', '-x', '---', '--data', '--data-dirx', '--data-dir =v', '--work-rootx', '--work-root==v',
            '--lair-quitx', '--backup-records-t', '--backup-records-to', 'x', 'C:\\Lair Data', '/Users/a/b c',
            'lair://open/abc', ' lair://x', 'é', '한글', '--data-dir=한글', '--work-root=é', '--backup-records-to=🦀', '🦀'])
FLAG_ARGS = ['--lair-cli-start', '--lair-quit', '--data-dir', '--work-root', '--x', '--', '', 'x', '--lair-cli-start=1', '한']


def rand_word(r):
    k = r.random()
    if k < 0.7:
        return r.choice(WORDS)
    if k < 0.85:
        return r.choice(FLAGS) + r.choice(['', '=', '=' + r.choice(WORDS)])
    return ''.join(r.choice('-= ab\t\u00a0é한🦀') for _ in range(r.randint(0, 6)))


def fixed_cases():
    """Inputs the generators rarely make exactly."""
    f = '--lair-cli-start'
    out = [('D', None, []), ('L', None, []), ('H', f, []), ('V', f, []), ('S', f, [])]
    out += [(op, f if op in 'HVS' else None, ['x']) for op in 'DLHVS']
    out += [('L', None, ['--lair-link']), ('L', None, ['--lair-link', '--']), ('L', None, ['--lair-link', '--', ' \t ']),
            ('L', None, ['--lair-link', '--', '\u00a0']), ('D', None, ['--data-dir']), ('L', None, ['--data-dir']),
            ('D', None, ['--data-dir=']), ('L', None, ['--data-dir=']), ('L', None, ['--work-root']),
            ('L', None, ['--lair-quit', '--backup-records-to=']), ('S', f, ['x', '--work-root']),
            ('S', f, ['x', '--data-dir'])]
    return out


def gen_cases():
    r = random.Random(args.seed)
    cases = fixed_cases()
    one = lambda op, argv, flag=None: cases.append((op, flag, argv))
    # every op on: empty argv, each word alone, each flag followed by each word, a flag last
    for op in 'DL':
        one(op, [])
        for w in WORDS:
            one(op, [w])
            for f in FLAGS:
                one(op, [f, w])
                one(op, [w, f])
    for flag in FLAG_ARGS:
        for op in 'HVS':
            one(op, [], flag)
            for w in WORDS:
                one(op, [w], flag)
                one(op, [flag, w], flag)
                one(op, [w, flag], flag)
                for v in ('--data-dir', '--work-root'):
                    one(op, [v, flag, w], flag)
                    one(op, [v, w, flag], flag)
    # pinned shapes: `=` form wins over the spaced form; link branch blanks; values that look like flags
    one('D', ['--data-dir', 'a', '--data-dir=b'])
    one('D', ['--data-dir=', '--data-dir', 'a'])
    one('D', ['--data-dir', '--data-dir=b'])
    one('D', ['--data-dir', '--x'])
    one('D', ['--data-dir', '-x'])
    for link in ['', ' ', '\t\n', '\u00a0', '\u3000 ', '\ufeff', 'x', ' x ', '--x', '--']:
        one('L', ['--lair-link', '--', link])
        one('L', ['--lair-link', '--', link, 'lair://b'])
        one('L', ['--', link, '--lair-link'])
        one('L', ['--lair-quit', '--lair-link', '--data-dir=a', '--', link])
    one('L', ['--lair-link'])
    one('L', ['--lair-link', '--'])
    one('L', ['--lair-link', 'lair://a'])
    one('L', ['--work-root', '--data-dir', 'a'])
    one('L', ['--work-root=', '--work-root', 'b'])
    one('L', ['--lair-cli-start', '--backup-records-to=', '--lair-quit'])
    for _ in range(args.random):
        argv = [rand_word(r) for _ in range(r.randint(0, 7))]
        op = r.choice('DHVSL')
        flag = r.choice(FLAG_ARGS) if op in 'HVS' else None
        if flag is not None and r.random() < 0.5 and argv:
            argv[r.randrange(len(argv))] = flag
        one(op, argv, flag)
    return cases


def hexw(s):
    return 'x' + s.encode('utf-8').hex()


def harness_line(cs):
    op, flag, argv = cs
    return ' '.join([op] + ([hexw(flag)] if flag is not None else []) + [hexw(w) for w in argv])


def compile_pkg(backend, out, src=SRC):
    return g.compile_pruv('rs', str(src), str(out), backend, ['--manifest', str(Path(src).parent / 'pruv.json')])


def build(backend, tag, src=SRC):
    """Returns (exe, err)."""
    out = WORK / tag
    out.mkdir(exist_ok=True)
    r = compile_pkg(backend, out, src)
    if r['rc']:
        return None, r['errors'] or r['stderr']
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', r['rs']).replace('@HAND@', str(HAND)))
    extra = []
    if r.get('ll'):
        extra, error = g.build_llvm_objects(r['ll'], tag, str(out))
        if error:
            raise RuntimeError(error)
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe)] + [str(x) for x in extra],
                       capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-3000:])
    return exe, None


def judged_cases():
    cases = gen_cases()
    (WORK / 'cases.txt').write_text('\n'.join(harness_line(cs) for cs in cases) + '\n')
    lair = lair_copy()
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.txt')], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    expect = p.stdout.splitlines()
    assert len(expect) == len(cases)
    return cases, expect


def compare(exe, cases, expect, lanes=('hand', 'pruv')):
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=600)
    if p.returncode:
        return None, p.stderr[-500:]
    got = p.stdout.splitlines()
    assert len(got) == len(cases), (len(got), len(cases))
    diffs, kd = [], []
    for cs, e, line in zip(cases, expect, got):
        h, s = line.split('|')
        ts, want = e.split('|')
        if ts != want:                    # only KD-1 makes the spec column differ (judge.mjs)
            kd.append(cs[2])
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
        for _, cs, _, _ in diffs:
            by[cs[0]] = by.get(cs[0], 0) + 1
        ops = {}
        for cs in cases:
            ops[cs[0]] = ops.get(cs[0], 0) + 1
        print(f'rs/{backend}: {len(cases)} cases {ops} (fixed {len(fixed_cases())}), {len(diffs)} unexplained differences {by}; KD-1 judged by spec: '
              f'{len(kd)} {[ascii(k) for k in kd[:4]]}')
        for d in diffs[:10]:
            print('  DIFF', ascii(d))
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits of root.pruv)
MUTANTS = [
    ('data_spaced_wins', '    Some(joined) => { return Some(after(vec_get::<String>(argv, joined), 11)); }\n',
     '    Some(joined) => {\n      match index_of(argv, "--data-dir", 0) {\n        Some(_) => {}\n        None => { return Some(after(vec_get::<String>(argv, joined), 11)); }\n      }\n    }\n'),
    ('data_last_none', '      return Some(string_new());\n    }\n    None => { return None; }', '      return None;\n    }\n    None => { return None; }'),
    ('data_dash_value', '  if starts_dashdash(next) {\n    return string_new();', '  if false {\n    return string_new();'),
    ('data_off_by_one', 'return Some(after(vec_get::<String>(argv, joined), 11));', 'return Some(after(vec_get::<String>(argv, joined), 10));'),
    ('value_keep_eq', '    if starts_with_eq(vec_get::<String>(args, index), flag) {\n    } else if',
     '    if false {\n    } else if'),
    ('value_eat_dash', '      if index + 1 < n && !starts_dashdash(vec_get::<String>(args, index + 1)) {',
     '      if index + 1 < n {'),
    ('standalone_no_skip', '      }\n      index = index + 1;\n    } else if !same(vec_get::<String>(args, index), flag) {',
     '      }\n    } else if !same(vec_get::<String>(args, index), flag) {'),
    ('has_no_skip', '    if is_value_flag(vec_get::<String>(args, index)) {\n      index = index + 1;\n    } else if same(',
     '    if false {\n      index = index + 1;\n    } else if same('),
    ('table_one_flag', 'let table: [str; 2] = ["--work-root", "--data-dir"];', 'let table: [str; 2] = ["--work-root", "--work-root"];'),
    ('link_blank_ok', ' && !is_blank(vec_get::<String>(argv, separator + 1)) {', ' {'),
    ('blank_no_tab', '    if c != 32 && !(c >= 9 && c <= 13) {', '    if c != 32 && !(c >= 10 && c <= 13) {'),
    ('purpose_cli_first', '    purpose = Purpose::Backup;\n  } else {\n    match index_of(argv, "--lair-cli-start", 0) {\n      Some(_) => { purpose = Purpose::CliStart; }\n      None => {}\n    }\n  }\n',
     '    purpose = Purpose::Backup;\n  }\n  match index_of(argv, "--lair-cli-start", 0) {\n    Some(_) => { purpose = Purpose::CliStart; }\n    None => {}\n  }\n'),
    ('root_spaced_wins', '      explicit_root = Some(after(vec_get::<String>(argv, joined), 12));\n',
     '      explicit_root = Some(after(vec_get::<String>(argv, joined), 12));\n      match index_of(argv, "--work-root", 0) {\n        Some(index) => {\n          let m: usize = len(argv);\n          if index + 1 < m {\n            explicit_root = Some(copy_of(vec_get::<String>(argv, index + 1)));\n          }\n        }\n        None => {}\n      }\n'),
    ('link_from_marker', 'match index_of(argv, "--", marker + 1) {', 'match index_of(argv, "--", 0) {'),
    # equivalent by construction: the word at `marker` is the link flag itself, never `--`.
    ('link_sep_from', 'match index_of(argv, "--", marker + 1) {', 'match index_of(argv, "--", marker) {'),
    ('root_flag_last', '          if index + 1 < m {\n            explicit_root = Some(copy_of(vec_get::<String>(argv, index + 1)));\n          }\n',
     '          if index + 1 < m {\n            explicit_root = Some(copy_of(vec_get::<String>(argv, index + 1)));\n          } else {\n            explicit_root = Some(string_new());\n          }\n'),
]


# No input can tell these from the original; they must survive.
EQUIVALENT = {'link_sep_from'}


def run_mutants(cases, expect):
    mdir = WORK / 'mutants'
    mdir.mkdir(exist_ok=True)
    src = SRC.read_text()
    results = []
    for name, old, new in MUTANTS:
        assert src.count(old) == 1, name
        d = mdir / name
        d.mkdir(exist_ok=True)
        (d / 'pruv.json').write_text(MANIFEST.read_text())
        (d / 'root.pruv').write_text(src.replace(old, new))
        for _, backend in c.PAIRS:
            exe, err = build(backend, f'mut_{name}_{backend}', d / 'root.pruv')
            if err:
                code = err[0].get('code') if isinstance(err, list) and err and isinstance(err[0], dict) else None
                status = f'rejected ({code})' if code else f'BROKEN ({str(err)[:80]})'
            else:
                res, rerr = compare(exe, cases, expect, lanes=('pruv',))
                status = 'detected (runner failed)' if rerr else f'detected ({len(res[0])} cases)' if res[0] else 'SURVIVED'
            if name in EQUIVALENT and status == 'SURVIVED':
                status = 'equivalent'
            results.append({'mutant': name, 'backend': backend, 'status': status})
            print(f'mutant {name} rs/{backend}: {status}', flush=True)
    (WORK / 'mutants.json').write_text(json.dumps(results, indent=1))
    return any(r['status'] == 'SURVIVED' or r['status'].startswith('BROKEN') for r in results)


# ---------------------------------------------------------------- structure
def check_structure():
    """root.pruv against the hand: the same fns and the same types (structs / enums with their member names) in file
    order, and per fn the same count of loops and pushes."""
    hand = re.sub(r'//[^\n]*', '', HAND.read_text())
    root = re.sub(r'(?m)^\s*//[^\n]*', '', SRC.read_text())

    def fns(src):
        return re.findall(r'^(?:pub )?fn (\w+)', src, re.M)

    def types(src):
        out = []
        for kind, name, body in re.findall(r'^(?:pub )?(struct|enum) (\w+) \{(.*?)\}', src, re.M | re.S):
            body = re.sub(r'\([^)]*\)', '', body)
            out.append((kind, name, tuple(re.sub(r'^pub ', '', m.strip()).split(':')[0] for m in body.split(',') if m.strip())))
        return out

    def body(src, name):
        m = re.search(rf'^(?:pub )?fn {name}\b', src, re.M)
        return src[m.start():src.index('\n}\n', m.start())]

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
        h = tuple(len(re.findall(p, body(hand, name))) for p in (r'\bwhile ', r'\.push\(', r'\.push_str\('))
        r = tuple(len(re.findall(p, body(root, name))) for p in (r'\bwhile ', r'vec_push::', r'string_push_str\('))
        if h != r:
            diffs += 1
            print(f'  {name}: hand loops/pushes/text pushes {h}, root {r}')
    print(f'structure diff vs hand: {diffs} ({len(hf)} fns, {len(ht)} types)')
    return bool(diffs)


# ---------------------------------------------------------------- perf (smoke)
def memory(exe, n, lane):
    """allocations and peak heap of one lane run, and the max RSS (KB) of that process"""
    p = subprocess.Popen([str(exe), 'mem', str(n), lane], stdout=subprocess.PIPE, text=True)
    out = p.stdout.read()
    _, status, usage = os.wait4(p.pid, 0)
    p.returncode = os.waitstatus_to_exitcode(status)
    assert p.returncode == 0, (n, lane, p.returncode)
    rss = usage.ru_maxrss // 1024 if sys.platform == 'darwin' else usage.ru_maxrss
    return {**json.loads(out), 'rss_kb': rss}


def run_perf():
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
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
        print(f'\nrs/{backend} perf, smoke (median ns over {args.rounds} alternating rounds; ratio = Pruv / hand; '
              f'Pruv/hand allocs, peak heap bytes, max RSS KB)')
        for (lane, n), j in sorted(rows.items(), key=lambda kv: (kv[0][1], kv[0][0])):
            if lane.endswith('_pruv'):
                name = lane[:-5]
                h = rows[(name + '_hand', n)]
                mp, mh = memory(exe, n, lane), memory(exe, n, name + '_hand')
                print(f"  {name:<18} n={n:<8} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {mp['allocs']}/{mh['allocs']} "
                      f"heap {mp['peak_heap']}/{mh['peak_heap']} rss {mp['rss_kb']}/{mh['rss_kb']}"
                      f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}")


failed = False
if args.only in (None, 'structure'):
    failed |= check_structure()
if args.only in (None, 'cases', 'mutants'):
    cases, expect = judged_cases()
    if args.only in (None, 'cases'):
        failed |= run_cases(cases, expect)
    if args.only in (None, 'mutants'):
        failed |= run_mutants(cases, expect)
if args.only in (None, 'perf'):
    run_perf()
sys.exit(1 if failed else 0)
