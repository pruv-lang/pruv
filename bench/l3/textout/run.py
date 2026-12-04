"""LMAP-E runner: generated cases (boundaries + random) judged by Node on the Lair sources at 657ef63e, hand Rust and
Pruv compared on rs/rust and rs/llvm; mutants of unit.pruv and cli.pruv; a small perf cell (M/L) against hand.
A piece whose back end cannot build it (gap rows in README.md) prints `wait` for its cells and is not a failure.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import sys
sys.dont_write_bytecode = True
import argparse, importlib.util, json, random, re, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path('/Users/spica4345/Projects/lair')
LAIR_COMMIT = '657ef63e'
LAIR_FILES = ['src/server/service-unit.ts', 'src/cli/lair.ts', 'src/shared/cli-door.ts']
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=3000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--sizes', default='10000,1000000', help='perf n for the M and L cells')
ap.add_argument('--lair-copy', help='a folder already holding LAIR_FILES at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
PIECES = {'unit': 'U', 'cli': 'C'}

# Known differences (README.md). None is reachable by the generated cases: KD-1 (TooLong past 536870888 bytes, where
# V8 throws RangeError near 2^29 UTF-16 units) needs a half-gigabyte ExecStart. NotForCommand is not a difference:
# the port keeps it as its own variant and the canonical line maps it to the TS unknownOption message.
KNOWN = {}


# ---------------------------------------------------------------- cases
def lair_copy():
    if args.lair_copy:
        return Path(args.lair_copy).resolve()
    dst = WORK / 'lair'
    for f in LAIR_FILES:
        p = subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{f}'], capture_output=True, text=True)
        if p.returncode:
            raise RuntimeError(f'git show {f}: {p.stderr}')
        (dst / f).parent.mkdir(parents=True, exist_ok=True)
        (dst / f).write_text(p.stdout)
    return dst


SPECIAL = ['\\', '"', '%', '$', '%%', '$$', '\\"', '"\\', '${X}', '%h', '\\\\']
CONTROL = ['\0', '\t', '\n', '\r', '\x1b', '\x1f', '\x7f']
NEAR_CONTROL = [' ', '~', '\x80', '\x9f', ' ', ' ', '한', '😀', "'", '=', ';']
OPTS = ['--data-dir', '--engine', '--model', '--folder', '--limit', '--json', '--no-wait', '--help', '--version']
NEAR_OPTS = ['--', '-', '---', '--x', '-j', '-json', '--jso', '--jsonx', '--JSON', '--data-di', '--data-dirx', '--=',
             '--=x', '--help=', '--json=1', '--no-wait=', '--version=x', '--engine=', '--engine==', '--limit=--x',
             '--data-dir=', '--folder=a=b', '--model=한', '--x=1', '-=', '--=--']
CMDS = ['open', 'new', 'send', 'status', 'list']
NEAR_CMDS = ['', 'Open', 'opens', 'sen', 'lis', 'statu', 'news', ' ', '한글', 'help', 'version', 'x']
VALUES = ['', 'x', '-', '-x', '--', '--x', '/tmp/d', 'a b', '0', '20', '=', 'codex', '한글', '"q"']


def unit_word(r):
    parts = []
    for _ in range(r.randint(0, 5)):
        k = r.random()
        if k < 0.35:
            parts.append(r.choice(SPECIAL))
        elif k < 0.45:
            parts.append(r.choice(CONTROL))
        elif k < 0.6:
            parts.append(r.choice(NEAR_CONTROL))
        else:
            parts.append(''.join(r.choice('abcxyz/-_.=09') for _ in range(r.randint(1, 6))))
    return ''.join(parts)


def arg_token(r):
    k = r.random()
    if k < 0.35:
        o = r.choice(OPTS)
        return o + '=' + r.choice(VALUES) if r.random() < 0.25 else o
    if k < 0.5:
        return r.choice(NEAR_OPTS)
    if k < 0.75:
        return r.choice(CMDS)
    if k < 0.85:
        return r.choice(NEAR_CMDS)
    return r.choice(VALUES)


def gen_cases():
    r = random.Random(args.seed)
    cases = []
    # exec start: empty list, empty words, every special and control alone and in words, near-controls kept
    for words in [[], [''], ['', ''], ['a'], ['a', 'b c'], ['/usr/bin/lair', 'serve', '--data-dir', '/home/me/Lair Data']]:
        cases.append({'p': 'U', 'words': words})
    for s in SPECIAL + CONTROL + NEAR_CONTROL:
        for words in [[s], ['a' + s + 'b'], ['x', s], [s, s + s, 'y']]:
            cases.append({'p': 'U', 'words': words})
    for _ in range(args.random):
        cases.append({'p': 'U', 'words': [unit_word(r) for _ in range(r.randint(0, 5))]})
    # args: every command alone and with each option (separate, inline, missing value), near misses, '--' literal
    cases.append({'p': 'P', 'argv': []})
    for cmd in CMDS + NEAR_CMDS:
        cases.append({'p': 'P', 'argv': [cmd]})
        for o in OPTS + NEAR_OPTS:
            cases.append({'p': 'P', 'argv': [cmd, o]})
            cases.append({'p': 'P', 'argv': [o, cmd]})
            for v in VALUES:
                cases.append({'p': 'P', 'argv': [cmd, o, v]})
                cases.append({'p': 'P', 'argv': [cmd, o + '=' + v]})
            cases.append({'p': 'P', 'argv': [cmd, o, o]})
            cases.append({'p': 'P', 'argv': [cmd, 'a', 'b', o]})
        for pos in ([], ['a'], ['a', 'b'], ['a', 'b', 'c'], ['--', '-x'], ['-', '--', '--json'], ['--', 'a', '--'], ['a', '--']):
            cases.append({'p': 'P', 'argv': [cmd] + pos})
            cases.append({'p': 'P', 'argv': ['--json'] + pos + [cmd]})
    for _ in range(args.random * 3):
        cases.append({'p': 'P', 'argv': [arg_token(r) for _ in range(r.randint(0, 7))]})
    return cases


def harness_line(cs):
    words = cs['words'] if cs['p'] == 'U' else cs['argv']
    return ' '.join([cs['p'] if cs['p'] == 'U' else 'P', str(len(words))] + [w.encode().hex() or '~' for w in words])


def known(cs):
    return None


def build(backend, piece_flags=None, tag=None, srcs=None):
    """Compile unit.pruv and cli.pruv for one back end and link one runner. A piece that the back end rejects is
    left out (its cells wait); the reason is returned in `waits`."""
    out = WORK / (tag or f'rs_{backend}')
    out.mkdir(exist_ok=True)
    srcs = srcs or {p: HERE / f'{p}.pruv' for p in PIECES}
    sols, extra, waits = {}, [], {}
    for piece, src in srcs.items():
        pdir = out / piece
        pdir.mkdir(exist_ok=True)
        built = g.compile_pruv('rs', str(src), str(pdir), backend, ['--manifest', str(Path(src).with_suffix('.json'))])
        if built['rc']:
            waits[piece] = built['errors'] or built['stderr']
            continue
        if built['ll']:
            objs, err = g.build_llvm_objects(built['ll'], f'textout_{piece}', str(pdir))
            if err:
                waits[piece] = err
                continue
            # LGLLVM2-C1: both LLVM modules carry the same runtime.c object and the same #[no_mangle] Rust host
            # allocator helpers; the runner links one runtime object and keeps the helpers of the first module only
            if any(a.endswith('_rt.o') for a in extra):
                gen = Path(built['rs'])
                gen.write_text(re.sub(r'#\[no_mangle\]\npub (?:unsafe )?extern "C" fn pruv_host_\w+\(.*?\n\}\n', '',
                                      gen.read_text(), flags=re.S))
            have = set(zip(extra[::2], extra[1::2]))
            for pr in zip(objs[::2], objs[1::2]):
                if pr not in have and not (have and pr[1].endswith('_rt.o')):
                    extra += list(pr)
        sols[piece] = built['rs']
    stub = out / 'stub.rs'
    stub.write_text('pub fn exec_start_test(_: &str, _: &[i64]) -> String { unreachable!() }\n'
                    'pub fn parse_args_test(_: &str, _: &[i64], _: &mut [i64]) -> i64 { unreachable!() }\n')
    src = (HERE / 'harness.rs').read_text()
    for key, piece in (('U', 'unit'), ('C', 'cli')):
        src = src.replace(f'@SOL{key}@', sols.get(piece, str(stub))).replace(f'@HAVE_{key}@', 'true' if piece in sols else 'false')
    # rs/llvm returns the unit String as PruvOwned<u8> (valid UTF-8, the body built it from str bytes)
    owned = 'unit' in sols and 'PruvOwned<u8>' in Path(sols['unit']).read_text()
    src = src.replace('@UNITTEXT@', 'impl UnitText for solu::pruv_owned::PruvOwned<u8> { fn text(&self) -> &str { '
                      'std::str::from_utf8(self.as_slice()).unwrap() } }' if owned else '')
    src = src.replace('@HANDU@', str(HERE / 'hand/unit.rs')).replace('@HANDC@', str(HERE / 'hand/cli.rs'))
    harness = out / 'main.rs'
    harness.write_text(src)
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-3000:])
    return exe, waits


def short(err):
    if isinstance(err, list) and err:
        e = err[0]
        return f"{e.get('code')}: {str(e.get('message', ''))[:160]}"
    return str(err)[-300:]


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
    diffs, kd, waits = [], {}, 0
    for cs, e, line in zip(cases, expect, got):
        h, s = line.split('|')
        if s == 'wait':
            waits += 1
            continue
        want = e
        res = {'hand': h, 'pruv': s}
        for lane in lanes:
            if res[lane] != want:
                diffs.append((lane, cs, want, res[lane]))
    return (diffs, kd, waits), None


def run_cases(cases, expect):
    failed = False
    for _, backend in c.PAIRS:
        exe, waits = build(backend)
        for piece, err in waits.items():
            print(f'rs/{backend}: {piece}.pruv waits (gap): {short(err)}')
        res, err = compare(exe, cases, expect)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        diffs, kd, nwait = res
        by = {}
        for _, cs, _, _ in diffs:
            by[cs['p']] = by.get(cs['p'], 0) + 1
        print(f'rs/{backend}: {len(cases)} cases ({nwait} waiting), {len(diffs)} unexplained differences {by}; '
              f'known differences judged by spec: {kd}')
        for d in diffs[:10]:
            print('  DIFF', d)
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits)
MUTANTS = [
    ('unit', 'control_lt_31', 'return b < 32 || b == 127;', 'return b < 31 || b == 127;'),
    ('unit', 'control_no_del', 'return b < 32 || b == 127;', 'return b < 32;'),
    ('unit', 'no_dollar', 'return b == 92 || b == 34 || b == 37 || b == 36;', 'return b == 92 || b == 34 || b == 37;'),
    ('unit', 'no_space_join', "if k > 0 {\n      out = string_push_char(move out, ' ');", "if k > 1 {\n      out = string_push_char(move out, ' ');"),
    # the same rule changed in the contract and the body, so the prover accepts it and the cases must catch it
    ('unit', 'control_lt_31_spec', '(b < 32 || b == 127)\n{\n  return b < 32 || b == 127;', '(b < 31 || b == 127)\n{\n  return b < 31 || b == 127;'),
    ('unit', 'no_dollar_spec', '|| b == 36)\n{\n  return b == 92 || b == 34 || b == 37 || b == 36;', ')\n{\n  return b == 92 || b == 34 || b == 37;'),
    ('cli', 'dash_is_option', 'n == 1', 'n == 0'),
    ('cli', 'literal_off', 'literal = true;', 'literal = false;'),
    ('cli', 'value_dashdash_ok', 'if starts_dashdash', 'if false && starts_dashdash'),
    ('cli', 'send_no_engine', 'Command::Send => { return o == Opt::NoWait; }', 'Command::Send => { return o == Opt::NoWait || o == Opt::Engine; }'),
    ('cli', 'open_allows_two', '    allowed = 1;', '    allowed = 2;'),
]


def run_mutants(cases, expect):
    mdir = WORK / 'mutants'
    mdir.mkdir(exist_ok=True)
    results = []
    for piece, name, old, new in MUTANTS:
        src = (HERE / f'{piece}.pruv').read_text()
        assert src.count(old) == 1, (name, src.count(old))
        (mdir / f'{piece}.pruv').write_text(src.replace(old, new))
        (mdir / f'{piece}.json').write_text((HERE / f'{piece}.json').read_text())
        srcs = {p: HERE / f'{p}.pruv' for p in PIECES}
        srcs[piece] = mdir / f'{piece}.pruv'
        exe, waits = build('rust', tag=f'mut_{name}', srcs=srcs)
        if piece in waits:
            status = f'rejected ({short(waits[piece])[:60]})'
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
        exe, waits = build(backend)
        for piece in waits:
            print(f'rs/{backend}: {piece} perf waits (gap)')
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
