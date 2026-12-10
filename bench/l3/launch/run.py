"""LMAP-P runner: generated cases (boundaries + random) judged by Node on the Lair sources at 657ef63e, hand Rust and
Pruv compared on rs/rust; rs/llvm cells print `wait` after the exact `codegen/unsupported_type` error (every entry takes
a `Vec<String>`: L-LG11 / L-LG13); mutants of root.pruv; a small perf cell (M/L) against hand.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import os
import sys
sys.dont_write_bytecode = True
import argparse, importlib.util, json, random, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = '657ef63e'
DOOR, SINGLE = 'src/shared/cli-door.ts', 'src/desktop/single-instance.ts'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=3000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--sizes', default='10000,1000000', help='perf n (argv lists) for the M and L cells')
ap.add_argument('--lair-copy', help='a folder holding the two files at LAIR_COMMIT under src/ (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
SRC, MANIFEST = HERE / 'root.pruv', HERE / 'pruv.json'
# The exact rs/llvm refusal: an entry with `Vec<String>` params / `Option<String>` result has no C ABI (L-LG11 / L-LG13).
LLVM_WAIT = 'has owned collections in its signature, which have no C ABI'

# The exact source lines judged (asserted once each), in order.
DOOR_LINES = [
    "export const CLI_START_FLAG = '--lair-cli-start';",
    "export const CLI_DATA_DIR_FLAG = '--data-dir';",
    "export const CLI_LINK_FLAG = '--lair-link';",
]
SINGLE_LINES = [
    "export type LaunchPurpose = 'link' | 'cli-start' | 'quit' | 'backup' | 'normal';",
    'export function classifyLaunch(argv: string[]): Launch {\n'
    '  const marker = argv.indexOf(CLI_LINK_FLAG);\n'
    '  if (marker >= 0) {\n'
    "    const separator = argv.indexOf('--', marker + 1);\n"
    '    const link = separator >= 0 ? argv[separator + 1] : undefined;\n'
    "    const usable = typeof link === 'string' && link.trim() !== '' ? link : null;\n"
    "    return { purpose: usable === null ? 'normal' : 'link', link: usable, quit: false, backup: undefined, dataArgument: undefined, explicitRoot: undefined };\n"
    '  }\n'
    "  const quit = argv.includes('--lair-quit');\n"
    "  const backup = argv.find(value => value.startsWith('--backup-records-to='))?.slice('--backup-records-to='.length);\n"
    '  const dataArgument = dataDirArgument(argv);\n'
    "  const rootArgument = argv.find(value => value.startsWith('--work-root='));\n"
    "  const rootFlagIndex = argv.indexOf('--work-root');\n"
    "  const explicitRoot = rootArgument?.slice('--work-root='.length) ?? (rootFlagIndex >= 0 ? argv[rootFlagIndex + 1] : undefined);\n"
    "  const purpose: LaunchPurpose = quit ? 'quit' : backup !== undefined ? 'backup' : argv.includes(CLI_START_FLAG) ? 'cli-start' : 'normal';\n"
    '  return { purpose, link: null, quit, backup, dataArgument, explicitRoot };\n'
    '}',
    'function dataDirArgument(argv: string[]): string | undefined {\n'
    '  const joined = argv.find(value => value.startsWith(`${CLI_DATA_DIR_FLAG}=`));\n'
    '  if (joined !== undefined) return joined.slice(CLI_DATA_DIR_FLAG.length + 1);\n'
    '  const index = argv.indexOf(CLI_DATA_DIR_FLAG);\n'
    '  if (index < 0) return undefined;\n'
    '  const next = argv[index + 1];\n'
    "  return next !== undefined && !next.startsWith('--') ? next : '';\n"
    '}',
    "const VALUE_FLAGS: ReadonlySet<string> = new Set(['--work-root', CLI_DATA_DIR_FLAG]);",
    'export function withoutValueFlag(args: string[], flag: string): string[] {\n'
    '  const kept: string[] = [];\n'
    '  for (let index = 0; index < args.length; index += 1) {\n'
    '    const value = args[index]!;\n'
    '    if (value.startsWith(`${flag}=`)) continue;\n'
    "    if (value === flag) { if (args[index + 1] !== undefined && !args[index + 1]!.startsWith('--')) index += 1; continue; }\n"
    '    kept.push(value);\n'
    '  }\n'
    '  return kept;\n'
    '}',
    'export function withoutStandaloneFlag(args: string[], flag: string): string[] {\n'
    '  const kept: string[] = [];\n'
    '  for (let index = 0; index < args.length; index += 1) {\n'
    '    const value = args[index]!;\n'
    '    if (VALUE_FLAGS.has(value)) {\n'
    '      kept.push(value);\n'
    '      if (index + 1 < args.length) kept.push(args[index + 1]!);\n'
    '      index += 1;\n'
    '    } else if (value !== flag) kept.push(value);\n'
    '  }\n'
    '  return kept;\n'
    '}',
    'export function hasStandaloneFlag(args: string[], flag: string): boolean {\n'
    '  for (let index = 0; index < args.length; index += 1) {\n'
    '    const value = args[index]!;\n'
    '    if (VALUE_FLAGS.has(value)) index += 1;\n'
    '    else if (value === flag) return true;\n'
    '  }\n'
    '  return false;\n'
    '}',
]


# ---------------------------------------------------------------- cases
def lair_copy():
    """launch.ts: the judged lines of the two files as of LAIR_COMMIT (git show, or --lair-copy) and one export."""
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    out = []
    for f, wanted in ((DOOR, DOOR_LINES), (SINGLE, SINGLE_LINES)):
        if args.lair_copy:
            text = (Path(args.lair_copy) / f).read_text()
        else:
            text = subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{f}'], capture_output=True, text=True,
                                  check=True).stdout
        lines = text.split('\n')
        for w in wanted:
            n = w.count('\n') + 1
            hits = sum(1 for i in range(len(lines)) if '\n'.join(lines[i:i + n]) == w)
            assert hits == 1, (f, w[:50], hits)
            out.append(w)
    out.append('export { dataDirArgument };')
    (dst / 'launch.ts').write_text('\n'.join(out) + '\n')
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


def gen_cases():
    r = random.Random(args.seed)
    cases = []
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
    """Returns (exe, err, waits). On rs/llvm the exact refusal makes every cell `wait` (no runner is built)."""
    out = WORK / tag
    out.mkdir(exist_ok=True)
    r = compile_pkg(backend, out, src)
    if r['rc']:
        errs = r['errors']
        if (backend == 'llvm' and errs and errs[0].get('stage') == 'codegen' and errs[0].get('code') == 'unsupported_type'
                and LLVM_WAIT in errs[0].get('message', '')):
            return None, None, errs[0]['message']
        return None, errs or r['stderr'], None
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', r['rs']).replace('@HAND@', str(HERE / 'hand/launch.rs')))
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe)], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    return exe, None, None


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
        exe, err, wait = build(backend, f'rs_{backend}')
        if wait:
            print(f'rs/{backend}: {len(cases)} cases: wait (L-LG11 / L-LG13: codegen/unsupported_type "{wait}")')
            continue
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
        print(f'rs/{backend}: {len(cases)} cases {ops}, {len(diffs)} unexplained differences {by}; KD-1 judged by spec: '
              f'{len(kd)} {[ascii(k) for k in kd[:4]]}')
        for d in diffs[:10]:
            print('  DIFF', ascii(d))
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits of root.pruv)
MUTANTS = [
    ('data_spaced_wins', '  let joined: i64 = find_prefixed(argv, "--data-dir=");\n  if joined >= 0 {',
     '  let joined: i64 = find_prefixed(argv, "--data-dir=");\n  if joined >= 0 && index_of(argv, "--data-dir", 0) < 0 {'),
    ('data_last_none', '  return Some(string_new());\n}', '  return None;\n}'),
    ('data_dash_value', '  if starts_dashdash(next) {\n    return string_new();', '  if false {\n    return string_new();'),
    ('data_off_by_one', 'return Some(after(vec_get::<String>(argv, joined), 11));', 'return Some(after(vec_get::<String>(argv, joined), 10));'),
    ('value_keep_eq', '    if starts_with_eq(vec_get::<String>(args, index), flag) {\n    } else if',
     '    if false {\n    } else if'),
    ('value_eat_dash', '      if index + 1 < len(args) && !starts_dashdash(vec_get::<String>(args, index + 1)) {',
     '      if index + 1 < len(args) {'),
    ('standalone_no_skip', '      }\n      index = index + 1;\n    } else if !same(vec_get::<String>(args, index), flag) {',
     '      }\n    } else if !same(vec_get::<String>(args, index), flag) {'),
    ('has_no_skip', '    if is_value_flag(vec_get::<String>(args, index)) {\n      index = index + 1;\n    } else if same(',
     '    if false {\n      index = index + 1;\n    } else if same('),
    ('table_one_flag', 'let table: [str; 2] = ["--work-root", "--data-dir"];', 'let table: [str; 2] = ["--work-root", "--work-root"];'),
    ('link_blank_ok', ' && !is_blank(vec_get::<String>(argv, separator + 1)) {', ' {'),
    ('blank_no_tab', '    if c != 32 && !(c >= 9 && c <= 13) {', '    if c != 32 && !(c >= 10 && c <= 13) {'),
    ('purpose_cli_first', '  if quit {\n    purpose = Purpose::Quit;', '  if index_of(argv, "--lair-cli-start", 0) >= 0 {\n    purpose = Purpose::CliStart;\n  } else if quit {\n    purpose = Purpose::Quit;'),
    ('root_spaced_wins', '  if root_argument >= 0 {\n    explicit_root', '  if root_argument >= 0 && root_flag_index < 0 {\n    explicit_root'),
    ('link_from_marker', 'let separator: i64 = index_of(argv, "--", marker + 1);', 'let separator: i64 = index_of(argv, "--", 0);'),
]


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
        exe, err, _ = build('rust', f'mut_{name}', d / 'root.pruv')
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
        exe, err, wait = build(backend, f'rs_{backend}')
        if wait:
            print(f'\nrs/{backend} perf: wait (L-LG11 / L-LG13)'); continue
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
                print(f"  {lane[:-5]:<20} n={n:<8} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']}"
                      f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}")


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
