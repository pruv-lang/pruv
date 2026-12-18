"""Compare LMAP-SL with the pinned Lair TypeScript and measure both Pruv backends."""
import argparse
import hashlib
import importlib.util
import itertools
import json
import os
from pathlib import Path
import random
import re
import shutil
import statistics
import subprocess
import sys
from tempfile import TemporaryDirectory

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
COMMIT = '6e0d8b40'
LAIR = Path(os.environ.get('LAIR_REPO', Path.home() / 'Projects/lair'))
AUTH = [None, 'signed-out', 'signing-in', 'signed-in', 'needs-login']
MISSING = 'LAIR_NOTE_MISSING:'
CONFLICT = 'LAIR_NOTE_CONFLICT:'
RANGES = {
    'mention.ts': [
        (109, 109, '    mcp:', 'login'),
        (114, 117, 'function mcpMentionText', None),
        (119, 119, 'const OPEN_AFTER', None),
        (125, 135, 'function contextAt', None),
        (137, 140, 'function mentionText', None),
    ],
    'notepad-panel.ts': [
        (25, 26, 'const CONFLICT_PREFIX', None),
        (29, 29, 'const TITLE_CHARS', None),
        (100, 112, 'function titleOf', None),
        (116, 129, 'function conflictOf', None),
        (154, 158, 'const dirty', None),
        (555, 560, 'export function noteTabRows', None),
        (574, 580, 'export async function closeNoteTabsByKeys', 'close'),
    ],
}
RANGE_HASHES = {
    # The digest of each complete range pins all lines, including comments.
    'mention.ts': [
        '796daa0e68cb084a7f16a646c9dbf85f73b542eba0535942f6391741f3823b6b',
        'bf2811c9fc5a3f181102a7c712d2f997677f8a969b1f4ff3bea2d0098d7bba0d',
        '314c9ea361bd32f2d3209c9004429e055b22c15b51c478650d05e36c5a3c7bd3',
        'd4fcea3ab2b23aa51590112af32921144b3a86167d10556cf54a8f72e6dd5ec5',
        '0bc674b5768c440690e7c3cc098f6e38367cb8a43f586ed6a7fc3613676c41a7',
    ],
    'notepad-panel.ts': [
        'b89e4d9dcd069d6b7a0714f7b4a6da1e83d23f9825bdb1e93ee43f13e9a10df2',
        '04d3919de54efc25d416c15a70277b26f5784404840651e59b58859582f264a5',
        '40abac50a504c96eba4d50041491b4cfcf67164c46017ca997bd21d10a0dc8c2',
        '2241170fad1a35eb8fb3b91fb56815eee497ca2d9bee08738405bb8ec0dfe5e7',
        'f66268ab306448f791e9970c7667a443eeea2db03ce62bae9b0e012b0c255484',
        '30cf66504ca6085d11687b7734fdaac410b84a31b8b1aa7968b2b66e2f93d1a5',
        '7ad666ba0fe797400c59da3cdbae55336b32fc504e567d09645d55d27a317106',
    ],
}
WS = r'\x09-\x0d\x20'
SPEC_EDITS = [
    (r'/\s*[\r\n]+\s*/g', rf'/[{WS}]*[\r\n]+[{WS}]*/g'),
    (r'/@[^\s@]*$/', rf'/@[^{WS}@]*$/'),
    (r'/[\s"]/', rf'/[{WS}"]/'),
    (r'/\S/', rf'/[^{WS}]/'),
    ('.trimEnd()', rf".replace(/[{WS}]+$/, '')"),
]

# The close wrapper stops at the first await-free loop. The JSON stub records
# the exact tail and returns a minimal valid note so conflictOf exercises its guard.
ORACLE_HOST = """
type Context = { at: number; filter: string; quoted: boolean };
type Doc = ReturnType<typeof docFrom>;
type Note = { id: string; body: string };
type NoteTabRow = { key: string; title: string; active: boolean; unsaved: boolean; saving: boolean };
const MCP_MENTION_SCHEME = 'mcp';
let docs = new Map();
let tabs: string[] = [];
let built = false;
let active = '';
let titles = new Map();
const titleFor = (key: string) => titles.get(key);
function docFrom([id, body, savedBody, running, conflict, missing, gone]) {
    return { id, body, savedBody, run: running ? {} : undefined,
             conflict: conflict ? {} : null, missing, gone };
}
let parsed;
const JSON = { parse(text: string) { parsed = text; return { id: '', body: '' }; } };
function marker(text, asError) {
    const reason = asError ? new Error(text) : text;
    parsed = undefined;
    if (missingOf(reason)) return { kind: 'missing' };
    const found = conflictOf(reason);
    if (!found.marked) return { kind: 'plain' };
    if (parsed === undefined || !found.note) throw new Error('conflict tail was not captured');
    return { kind: 'conflict', tail: parsed };
}
function rows(input, activeKey) {
    tabs = input.map(([key]) => key);
    titles = new Map(input.map(([key, title]) => [key, title]));
    docs = new Map(input.filter(([, , doc]) => doc !== null)
        .map(([key, , doc]) => [key, docFrom(doc)]));
    active = activeKey;
    return noteTabRows();
}
function pick(keys, open, ready) {
    tabs = open;
    docs = new Map(open.map(key => [key, { key }]));
    built = ready;
    return closeNoteTabsByKeys(keys);
}
export const judge = { contextAt, mentionText, mcpMentionText, login, titleOf, marker,
                dirty, unsaved, rows, pick, docFrom };
"""


def command(argv, **kwargs):
    result = subprocess.run([str(arg) for arg in argv], text=True, encoding='utf-8',
                            capture_output=True, timeout=180, **kwargs)
    if result.returncode:
        raise RuntimeError(f'{argv[0]} exit {result.returncode}\n{result.stdout}{result.stderr}')
    return result


def source(copy, name):
    path = f'src/renderer/{name}'
    if copy:
        return (copy / path).read_text(encoding='utf-8')
    if not LAIR.is_dir():
        raise RuntimeError(f'Lair checkout missing at {LAIR}. Pass --lair-copy DIR with {path} from {COMMIT}.')
    return command(['git', '-C', LAIR, 'show', f'{COMMIT}:{path}']).stdout


def oracle(work, copy):
    blocks = []
    for file, ranges in RANGES.items():
        lines = source(copy, file).split('\n')
        if len(ranges) != len(RANGE_HASHES[file]):
            raise RuntimeError(f'{file}: incomplete source pin')
        for (first, last, head, wrapper), digest in zip(ranges, RANGE_HASHES[file]):
            block = '\n'.join(lines[first - 1:last])
            if not block.startswith(head) or hashlib.sha256(block.encode()).hexdigest() != digest:
                raise RuntimeError(f'{file}:{first}-{last} differs from Lair {COMMIT}')
            if wrapper == 'login':
                # Evaluate the exact property initializer as an object literal.
                block = 'function login(server) { return ({\n' + block + '\n}).mcp.login; }'
            elif wrapper == 'close':
                block += '\n  return { picked, gone };\n}'
            blocks.append(block)
    original = '\n\n'.join(blocks) + '\n' + ORACLE_HOST
    adapted = original
    for old, new in SPEC_EDITS:
        if adapted.count(old) != 1:
            raise RuntimeError(f'expected exactly one spec edit target {old!r}')
        adapted = adapted.replace(old, new)
    (work / 'lair.ts').write_text(original, encoding='utf-8')
    (work / 'spec.ts').write_text(adapted, encoding='utf-8')


def generate(seed, count):
    cases = []

    def add(op, *args, kd=False):
        cases.append({'input': [op, *args], 'kd': kd})

    def context(text, caret=None, **flags):
        add('C', text, len(text[:caret].encode()), **flags)

    for prefix in ['', *' \n\t([{"\'', 'x', '7', 'é', '😀', '\r', '\v', '\u00a0']:
        context(prefix + '@word')
        context(prefix + '@"two words')
    for text in ('', '@', '@a@b', '@a @b', '@word ', '@"a\\"b', '@"a\\\\b',
                 '@"a\\\\"b', '@"a\\', '@"a\\\r', '@"a\\\u2028', '@"a\\\u2029',
                 '@"a\\😀', '@"a\r', '@"a\n@later', 'x@"a @later', '@"a\\"" @b',
                 'x@"a \\" @b', 'x@"@later', '@"é😀'):
        context(text, kd=any(c in text for c in ("\u2028", "\u2029")))
    context('😀 @한글 tail', 5)
    context('@before 😀', 1)
    context('@one\u00a0two', kd=True)
    context('@one\u3000two', kd=True)

    for value in ('', 'a/b', 'a b', 'a"\\b', ' ', '한😀', '\v', '\u00a0', '\u3000'):
        for flag in (False, True):
            add('P', value, flag, kd=value in ('\u00a0', '\u3000'))
    for name in ('', 'a [b]\\ c', 'x \r\n\t \n y', '\n', '\r', 'a\t b', '한[😀]', '\u00a0\r\u3000'):
        add('M', name, 'id:😀', kd=name.startswith('\u00a0'))
    for auth in AUTH:
        add('A', auth)
    for body in ('', 'x', ' \t\n', '\v\f\r\n hey \t\r\nline', ' \n title', 'x'*40,
                 'x'*41, 'x'*39 + '😀끝', '😀'*41, '\u00a0abc', 'abc\u3000', '\u3000'):
        add('T', body, kd='\u00a0' in body or '\u3000' in body)
    for value in ('', 'plain', CONFLICT, MISSING, CONFLICT + 'payload',
                  '😀 before ' + CONFLICT, CONFLICT + 'first' + CONFLICT + 'last',
                  CONFLICT + MISSING, MISSING + CONFLICT, 'a' + MISSING + 'b'):
        for as_error in (False, True):
            add('E', value, as_error)
    docs = [
        [id_, body, saved, *flags]
        for id_, body, saved, flags in itertools.product(
            [None, '', 'id'], ['', '한'], ['', '한'], itertools.product((False, True), repeat=4))
    ]
    for doc in docs:
        add('D', doc)
    for n in range(65):
        tabs = [[str(i), '탭😀' + str(i), None if i % 3 == 0 else docs[(i + n) % len(docs)]]
                for i in range(n)]
        for active in ('absent', str(n // 2)):
            add('R', tabs, active)
    for keys, opened in [([], []), (['a', 'a', 'b', 'a', 'c'], ['b', 'a']),
                         (['😀', '', 'x'], ['', '😀']), (['a'], []), (['x'] * 64, ['x'])]:
        for built in (False, True):
            add('K', keys, opened, built)

    rng = random.Random(seed)
    # Unicode whitespace differences are tagged explicitly above.
    alphabet = 'abc@"\\ \t\n\r\v\f[](){}\'é😀한\u2028\u2029'
    random_text = lambda: ''.join(rng.choices(alphabet, k=rng.randrange(70)))
    for _ in range(count):
        op = rng.choice('CCPPMMTTEADRK')
        value = random_text()
        if op == 'C':
            # U+2028/29 must still exercise JavaScript dot in quoted escapes.
            value = rng.choice(('', '@', ' @"', 'x@"')) + value
            context(value, rng.randrange(len(value) + 1), kd=True)
        elif op == 'P':
            add(op, value, bool(rng.randrange(2)), kd=True)
        elif op == 'M':
            add(op, value, random_text(), kd=True)
        elif op == 'T':
            add(op, value, kd=True)
        elif op == 'E':
            add(op, value + rng.choice(('', CONFLICT, MISSING, CONFLICT + MISSING)) + random_text(), bool(rng.randrange(2)))
        elif op == 'A':
            add(op, rng.choice(AUTH))
        elif op == 'D':
            add(op, rng.choice(docs))
        elif op == 'R':
            tabs = [[str(i), random_text(), rng.choice(docs + [None])] for i in range(rng.randrange(65))]
            add(op, tabs, str(rng.randrange(66)))
        else:
            pool = ['', 'a', 'b', 'c', '😀']
            add(op, rng.choices(pool, k=rng.randrange(65)), rng.sample(pool, rng.randrange(6)), bool(rng.randrange(2)))
    return cases


def hex_text(text):
    return text.encode().hex() or '-'


def doc_tokens(doc):
    id_, body, saved, *flags = doc
    return [int(id_ is not None), *([] if id_ is None else [hex_text(id_)]),
            hex_text(body), hex_text(saved), *map(int, flags)]


def harness_line(row):
    op, *args = row['input']
    if op == 'A':
        tokens = [AUTH.index(args[0])]
    elif op == 'D':
        tokens = doc_tokens(args[0])
    elif op == 'R':
        tabs, active = args
        tokens = [hex_text(active), len(tabs)]
        for key, title, doc in tabs:
            tokens.extend([hex_text(key), hex_text(title), int(doc is not None)])
            if doc is not None:
                tokens.extend(doc_tokens(doc))
    elif op == 'K':
        keys, opened, built = args
        tokens = [int(built), len(keys), *map(hex_text, keys), len(opened), *map(hex_text, opened)]
    elif op == 'E':
        tokens = [hex_text(args[0])]
    else:
        tokens = [hex_text(x) if isinstance(x, str) else int(x) for x in args]
    return ' '.join(map(str, [op, *tokens]))


def judge(work, args):
    oracle(work, args.lair_copy)
    cases = generate(args.seed, args.random)
    path = work / 'cases.json'
    path.write_text(json.dumps(cases), encoding='utf-8')
    answers = command(['node', '--no-warnings', HERE / 'judge.mjs', work, path]).stdout.splitlines()
    if len(answers) != len(cases):
        raise RuntimeError(f'Node returned {len(answers)} rows for {len(cases)} cases')
    expected = []
    kd_count = 0
    for case, line in zip(cases, answers):
        original, adjusted = line.split('\t')
        if original != adjusted:
            if not case['kd']:
                raise RuntimeError(f'unexpected spec change {case["input"]!r}: {line}')
            kd_count += 1
        expected.append(adjusted)
    wire = ''.join(harness_line(case) + '\n' for case in cases)
    print(f'Lair {COMMIT}: {len(cases)} cases, {kd_count} KD-1 oracle differences', flush=True)
    if kd_count == 0:
        raise RuntimeError('KD-1 pins produced no differences')
    return cases, expected, wire


def load_module(name, path):
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def build(work, name, g2, backend=None, source_path=HERE / 'root.pruv'):
    dest = work / name
    dest.mkdir()
    extra = []
    solution = HERE / 'hand/mentionnote.rs'
    if backend:
        result = g2.compile_pruv('rs', str(source_path), str(dest), backend, [
            '--manifest', str(source_path.with_name('pruv.json')),
            '--proof-cache', str(work / 'proof'), '--module-cache', str(work / 'modules'),
        ])
        if result['rc']:
            return None, result['errors'] or result['stderr']
        solution = Path(result['rs'])
        if backend == 'llvm':
            sys.path.insert(0, str(REPO / 'tests'))
            import llvm_lto
            extra = llvm_lto.bench_link_args(g2.CLANG, result['ll'], REPO / 'pruvc/runtime.c', 'gen',
                                            rustc=g2.RUSTC)
            extra += ['--cfg', 'lane_llvm']
    rustc = os.environ.get('RUSTC') or g2.RUSTC
    template = (HERE / 'harness.rs').read_text(encoding='utf-8')
    harness = dest / 'main.rs'
    harness.write_text(template.replace('"@SOL@"', json.dumps(str(solution), ensure_ascii=False)), encoding='utf-8')
    runner = dest / 'runner'
    command([rustc, '-O', '--edition', '2021', harness, '-o', runner, *extra])
    return runner, None


def compare(exe, name, judged):
    cases, expected, wire = judged
    answers = command([exe, 'cases'], input=wire).stdout.splitlines()
    if len(answers) != len(cases):
        raise RuntimeError(f'{name}: {len(answers)} output lines for {len(cases)} cases')
    errors = [(i, case['input'], want, got)
              for i, (case, want, got) in enumerate(zip(cases, expected, answers)) if got != want]
    for i, case, want, got in errors[:3]:
        print(f'{name} case {i} {repr(case)[:240]}: expected {repr(want)[:240]}, got {repr(got)[:240]}')
    print(f'{name}: {len(cases)} cases, {len(errors)} differences', flush=True)
    return bool(errors)


MUTANTS = [
    ('title_41', 'if count == 40 { break; }', 'if count == 41 { break; }'),
    ('no_brace_open', ' || text[at-1] == 123', ''),
    ('no_bracket_escape', 'b == 92 || b == 91 || b == 93', 'b == 92 || b == 93'),
    ('conflict_first', '''  match prefix_tail(reason, "LAIR_NOTE_MISSING:") {
    Some(_) => { return Marker::Missing; }
    None => {}
  }
  match prefix_tail(reason, "LAIR_NOTE_CONFLICT:") {
    Some(tail) => { return Marker::Conflict(string_from(subview(reason, tail, len(reason)))); }
    None => { return Marker::Plain; }
  }''', '''  match prefix_tail(reason, "LAIR_NOTE_CONFLICT:") {
    Some(tail) => { return Marker::Conflict(string_from(subview(reason, tail, len(reason)))); }
    None => {}
  }
  match prefix_tail(reason, "LAIR_NOTE_MISSING:") {
    Some(_) => { return Marker::Missing; }
    None => { return Marker::Plain; }
  }'''),
    ('no_draft_clause', ' || (draft && len(doc.body) != 0)', ''),
    ('flip_saving', 'saving: flags.1', 'saving: !flags.1'),
    ('no_close_dedupe', ' && !contains(picked, key)', ''),
    ('no_quoted_fallthrough', '    }\n    None => {}\n  }\n  for at',
     '      return None::<Context>;\n    }\n    None => {}\n  }\n  for at'),
]


def mutants(work, g2, judged, selected):
    original = (HERE / 'root.pruv').read_text(encoding='utf-8')
    failed = False
    for name, before, after in MUTANTS:
        if selected and name not in selected:
            continue
        if original.count(before) != 1:
            raise RuntimeError(f'{name}: expected a unique mutation site')
        dest = work / ('source_' + name)
        dest.mkdir()
        root = dest / 'root.pruv'
        root.write_text(original.replace(before, after), encoding='utf-8')
        shutil.copyfile(HERE / 'pruv.json', dest / 'pruv.json')
        exe, error = build(work, 'mutant_' + name, g2, 'rust', root)
        if error:
            killed = isinstance(error, list) and all(
                e.get('stage') in ('proof', 'verify') and e.get('code') not in ('timeout', 'verify_unknown', 'verify_resource_limit', 'verify_timeout') for e in error)
            print(f'{name}: {"killed by verifier" if killed else "build failed"} {error}', flush=True)
        else:
            killed = compare(exe, name, judged)
            print(f'{name}: {"killed by cases" if killed else "SURVIVED"}', flush=True)
        failed |= not killed
    return failed


def smoke(executables, args):
    rows = {lane: {} for lane in executables}
    rss = {lane: [] for lane in executables}
    linux = sys.platform.startswith('linux')
    mac = sys.platform == 'darwin'
    # On macOS, use a fresh parent per measurement so RUSAGE_CHILDREN is local
    # to this lane. /usr/bin/time -l needs sysctl access on this platform.
    rss_child = ('import resource,subprocess,sys; '
                 'child=subprocess.run(sys.argv[1:]); '
                 'print(resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss, file=sys.stderr); '
                 'sys.exit(child.returncode)')
    clock = ['/usr/bin/time', '-v'] if linux else [sys.executable, '-c', rss_child] if mac else []
    lanes = list(executables)
    for repetition in range(args.k):
        for lane in (lanes if repetition % 2 == 0 else lanes[::-1]):
            result = command([*clock, executables[lane], 'smoke', args.rounds])
            for line in result.stdout.splitlines():
                row = json.loads(line)
                rows[lane].setdefault(row['cell'], []).append(row)
            if clock:
                pattern = r'Maximum resident set size \(kbytes\):\s+(\d+)' if linux else r'(?m)^(\d+)$'
                match = re.search(pattern, result.stderr)
                if not match:
                    raise RuntimeError(f'{lane}: max RSS was unavailable')
                rss[lane].append(int(match[1]) * (1024 if linux else 1))

    def metrics(lane, cell):
        reps = rows[lane][cell]
        if len(reps) != args.k or len({rep['check'] for rep in reps}) != 1:
            raise RuntimeError(f'{lane}: incomplete or inconsistent {cell} results')
        return (statistics.median(rep['ns'] for rep in reps),
                statistics.median(rep['allocs'] for rep in reps),
                statistics.median(rep['heap'] for rep in reps), reps[0]['check'])

    if any(set(cells) != set(rows['hand']) for cells in rows.values()) or not rows['hand']:
        raise RuntimeError('missing or inconsistent smoke cells')
    print(f'Smoke K={args.k}, {args.rounds} rounds per process. Time ns / allocs / peak live heap B per round.')
    failed = False
    for cell in rows['hand']:
        hand = metrics('hand', cell)
        columns = [f'{cell:<18} hand={hand[0]:.0f}/{hand[1]:.0f}/{hand[2]:.0f}']
        for lane in lanes[1:]:
            ns, allocations, heap, check = metrics(lane, cell)
            off_gate = lane == 'rs/llvm' and cell in ('tab_rows S', 'close_pick S')
            columns.append(f'{lane}={ns:.0f}/{allocations:.0f}/{heap:.0f} ({ns/max(hand[0], 1):.3f}x)'
                           + (' off-gate LMAPRV-P1/GAPFIX3C-N1' if off_gate else ''))
            if check != hand[3]:
                columns.append('CHECK MISMATCH')
                failed = True
        print('  '.join(columns))
    if clock:
        base = max(rss['hand'])
        print(f'Max RSS B  hand={base}  ' + '  '.join(
            f'{lane}={max(rss[lane])} ({max(rss[lane])/max(base, 1):.3f}x)' for lane in lanes[1:]))
    else:
        print('Max RSS unavailable on this platform')
    return failed


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument('--only', choices=('cases', 'mutants', 'perf'))
    mode.add_argument('--smoke', action='store_true', help='run only performance cells')
    parser.add_argument('--lair-copy', type=Path, help=f'Lair source folder at {COMMIT}')
    parser.add_argument('--seed', type=int, default=1)
    parser.add_argument('--random', type=int, default=3000)
    parser.add_argument('--k', type=int, default=3)
    parser.add_argument('--rounds', type=int, default=3)
    parser.add_argument('--mutant', action='append', choices=[row[0] for row in MUTANTS])
    args = parser.parse_args()
    if args.random < 0 or args.k < 1 or args.rounds < 1:
        parser.error('--random must be nonnegative and --k/--rounds positive')
    run_cases = args.only in (None, 'cases') and not args.smoke
    run_mutants = args.only in (None, 'mutants') and not args.smoke
    run_perf = args.smoke or args.only in (None, 'perf')
    with TemporaryDirectory(dir=HERE, prefix='.mentionnote-') as directory:
        work = Path(directory)
        os.environ['TMPDIR'] = directory
        judged = judge(work, args) if run_cases or run_mutants else None
        executables = {}
        failed = False
        if run_cases or run_perf:
            g2 = load_module('g2', REPO / 'bench/g2/run.py')
            executables['hand'], _ = build(work, 'hand', g2)
            if run_cases:
                failed |= compare(executables['hand'], 'hand', judged)
        common = load_module('common', HERE.parent / 'supervisor/common.py')
        g2, _ = common.configure(work)
        g2.RUSTC = os.environ.get('RUSTC') or g2.RUSTC
        for _, backend in common.PAIRS:
            if backend == 'llvm' and not (run_cases or run_perf):
                continue
            lane = 'rs/' + backend
            try:
                exe, error = build(work, backend, g2, backend)
                if error:
                    print(f'{lane}: compile/verify failed {error}', flush=True)
                    failed = True
                    continue
                executables[lane] = exe
                if run_cases or (run_mutants and backend == 'rust'):
                    failed |= compare(exe, lane, judged)
            except (RuntimeError, OSError, subprocess.TimeoutExpired) as error:
                print(f'{lane}: {error}', file=sys.stderr, flush=True)
                failed = True
        if run_mutants and 'rs/rust' in executables and not failed:
            failed |= mutants(work, g2, judged, args.mutant)
        if run_perf and len(executables) == 3:
            failed |= smoke(executables, args)
        return int(failed)


if __name__ == '__main__':
    try:
        sys.exit(main())
    except (RuntimeError, OSError, subprocess.TimeoutExpired) as error:
        sys.exit(str(error))
