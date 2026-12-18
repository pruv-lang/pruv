"""LMAP-VY differential cases, mutation checks, and performance smoke (Lair src/backend/app-actions.ts shrinkPage /
longValueText over src/backend/requests/ai-result.ts largestFit / alignOffset / fitSlice, app-actions.ts redactValue and
src/backend/provider-accounts.ts redactProviderKeys)."""
import argparse
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import random
import re
import statistics
import subprocess
import sys
from tempfile import TemporaryDirectory

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
COMMIT = '9a9c5b848'
LAIR = Path(os.environ.get('LAIR_REPO', Path.home() / 'Projects/lair'))
ACCOUNTS = 'src/backend/provider-accounts.ts'
BACKEND = 'src/backend/app-actions.ts'
AI = 'src/backend/requests/ai-result.ts'
RANGES = [
    (ACCOUNTS, 27, 27, 'd19d71ae39058f7c754042f4b1fb1170bdeb6841284de1f8f64554008e338fa4'),     # REDACTED
    (ACCOUNTS, 172, 172, 'cd9a342d548f97777ae61b47448547c8bc9e3c3ec020f28415a4b887175a7d99'),   # everKeys
    (ACCOUNTS, 174, 174, '0ab5ddeb5c92b029f9aed3eab5c2b19f38d5da0c3077bd31df1c9d914eb9f8d2'),   # everKeysEscaped
    (ACCOUNTS, 248, 340, 'd03682c4f3f95ee6be812d7c040f180ecda79fbb1e0b2c259e4b3e28e26a07f2'),   # redactProviderKeys .. failureTable
    (AI, 5, 5, 'e982a4b15987564c5f37eb3ab888ad39efaf336ea0133848b5530403ccbf79b5'),             # AI_RESULT_BYTES
    (AI, 7, 7, 'f3cab9113ccfd1bb719e745742c7009984855483091c161163163c173e4a4f52'),             # bytesOf
    (AI, 22, 33, '73f791843c66fdc6e718133db7300172ca7326faecf4dc39fd2ac4cfa644c5b0'),           # largestFit
    (AI, 35, 36, '30c3a96122439983a96194fc4f4aa73f22ce2a0bb042dfd661b8e61b3e8ce17f'),           # isHighSurrogate / isLowSurrogate
    (AI, 38, 41, '0107bba78453044df5482de9d2a601e4f5da694e7baa41a29be28fa63ec78ee3'),           # alignOffset
    (AI, 64, 76, 'f29eac1fb53f65cae6bc3ea11206b53d65058c8e750cb227a322f83e6ccecad2'),           # fitSlice
    (BACKEND, 201, 201, '1e2c3fbd5da3a87f352f93cd5a6d6625c15bd01edb4cec6eda66ab26d3d69362'),    # RESULT_BYTES
    (BACKEND, 299, 299, '087de5c8a6de64fcff5913d8fea87de4befb739f42125ba122098b41d46a5cd7'),    # isRecord
    (BACKEND, 779, 793, '0cbcb271da336027d5db873a5cfc7f3a139ec6ed67fe34320a350e8fb8a070f1'),    # redactValue
    (BACKEND, 795, 824, 'dd8a5d983c4a43ba809ba9074b6bf2e2833e07ebb7c4c2c60e6ece677df592fb'),    # shrinkPage
    (BACKEND, 835, 844, '99e6def72d3f558e176b2a994b832423c0f20b991f15e2fcf5435961cfc463a6'),    # longValueText
]
# Glue after the judged lines: tablesOf (the Lair one caches {fail, reversed, reversedFail} per form in a module Map;
# only `.fail` is read here, the same table), a setter for the module sets, and the exports.
GLUE = '''const tablesOf = (form: string) => ({ fail: failureTable(form) });
export function setKeys(keys: string[], escaped: string[]): void {
  everKeys.clear(); everKeysEscaped.clear();
  for (const k of keys) everKeys.add(k);
  for (const e of escaped) everKeysEscaped.add(e);
}
export { shrinkPage, longValueText };'''

PIECES = {
    'root': dict(root='root.pruv', manifest='pruv.json', harness='harness.rs', hand='hand/pageshrink.rs'),
}


def command(argv, **kwargs):
    result = subprocess.run([str(arg) for arg in argv], text=True, encoding='utf-8',
                            capture_output=True, timeout=1200, **kwargs)
    if result.returncode:
        raise RuntimeError(f'{argv[0]} exit {result.returncode}\n{result.stdout[-2000:]}{result.stderr[-2000:]}')
    return result


def source(copy, path):
    if copy:
        return (copy / path).read_text(encoding='utf-8')
    if not LAIR.is_dir():
        raise RuntimeError(f'Lair checkout missing at {LAIR}. Pass --lair-copy DIR with {path} from {COMMIT}.')
    return command(['git', '-C', LAIR, 'show', f'{COMMIT}:{path}']).stdout


def oracle(work, copy):
    files = {}
    blocks = []
    for path, first, last, digest in RANGES:
        if path not in files:
            files[path] = source(copy, path).split('\n')
        text = '\n'.join(files[path][first - 1:last])
        if hashlib.sha256(text.encode()).hexdigest() != digest:
            raise RuntimeError(f'{path}:{first}-{last} differs from Lair {COMMIT}')
        blocks.append(text)
    blocks.append(GLUE)
    path = work / 'lair.ts'
    path.write_text('\n\n'.join(blocks), encoding='utf-8')
    return path


ABSENT = object()
CHARS = ['a', 'b', 'z', ' ', '/', '"', '\\', '\n', '\t', '\x01', '\x1f', '\x7f', 'é', '한', '\U0001f600', '\U0001f680',
         ' ', '{', '}', ':', ',']
# Registered keys (they appear in values, never inside object keys: README domain): plain, escapable, multi-byte.
KEYS = ['sk-SECRET-0001', 'sk-SECRET-0002', 'ab"cd\\ef', 'tok\nen-1', 'éééé', '\U0001f600-key', 'SECRET', 'secret-0']
NAMES = ['id', 'name', 'note', 'value', 'title', 'kind', 'ok', 'data', 'items', 'rows', 'list', 'more', 'total', 'offset',
         'nextOffset', 'end', 'text', 'textTotal', 'longValue', 'report', '0', '7', '12', '', 'é', 'kéy', 'q"q',
         'b\\s', 't\tt']
OFFSETS = [0, 1, 2, 3, 5, 10, 100, -1, -5, 2 ** 53 - 3, 2 ** 53, 1.5, '3', None, True, -0.0, 1e21]


def generate(seed, count):
    rng = random.Random(seed)
    cases = []

    def pick(values):
        return rng.choice(values)

    def rtext(n, secrets=True):
        parts = []
        for _ in range(n):
            r = rng.random()
            parts.append(pick(KEYS) if secrets and r < 0.1 else pick(CHARS))
        return ''.join(parts)

    def scalar(secrets=True):
        r = rng.random()
        if r < 0.2:
            return pick([0, 1, -1, 42, 1.5, 2 ** 53 + 1, 1e21, -0.0])
        if r < 0.3:
            return pick([True, False])
        if r < 0.38:
            return None
        return rtext(rng.randrange(0, 12), secrets)

    def rvalue(depth, secrets=True):
        r = rng.random()
        if depth <= 0 or r < 0.5:
            return scalar(secrets)
        if r < 0.7:
            return [rvalue(depth - 1, secrets) for _ in range(rng.randrange(0, 4))]
        return {pick(NAMES): rvalue(depth - 1, secrets) for _ in range(rng.randrange(0, 4))}

    def item(size):
        r = rng.random()
        if r < 0.15:
            return rtext(size)
        if r < 0.25:
            return rng.randrange(-10 ** 6, 10 ** 6)
        if r < 0.3:
            return [rvalue(1)]
        return {'id': rng.randrange(10 ** 6), 'note': rtext(max(0, size - 20)), 'v': rvalue(2)}

    def holder(n, size, layout=None):
        layout = layout if layout is not None else rng.randrange(0, 12)
        items = [item(size) for _ in range(n)]
        start = pick([0, 0, 0, 3, 40, 2 ** 53 - 5000])
        body = {}
        order = ['items', 'offset', 'nextOffset', 'more', 'total', 'name']
        rng.shuffle(order)
        for key in order:
            if key == 'items':
                body[pick(['items', 'items', 'rows', 'list', '12'])] = items
            elif key == 'offset' and layout % 3:
                body['offset'] = start if layout != 4 else pick(OFFSETS)
            elif key == 'nextOffset' and layout % 4:
                body['nextOffset'] = start + n if layout != 5 else pick(OFFSETS)
            elif key == 'total' and rng.random() < 0.6:
                body['total'] = start + n if layout != 6 else pick([start + n + 1, start + n, 'x', None])
            elif key == 'more' and rng.random() < 0.7:
                body['more'] = pick([True, False, False, 1, 'yes', None])
            elif key == 'name' and rng.random() < 0.5:
                body['name'] = rtext(rng.randrange(0, 30))
        if layout == 7:
            body['other'] = [1] * n   # two carriers of the same length
        if layout == 8:
            body['other'] = [1] * (n + 1)
        return body, start

    def shrink(reply, screen, keys=None, outcome=None, args=None, **flags):
        c = {'op': 'S', 'screen': screen, 'keys': rng.sample(KEYS, rng.randrange(0, 5)) if keys is None else keys}
        if reply is not ABSENT:
            c['reply'] = reply
        if outcome is not ABSENT:
            c['outcome'] = pick(['partial', 'unknown', 'ok', 'sk-SECRET-0001 leaked', {'note': 'sk-SECRET-0002'}, 3, None]) \
                if outcome is None else outcome
        if args is not ABSENT and args is not None:
            c['argsOffset'] = args
        cases.append(c)

    def screen_wrap(body):
        out = {}
        for key in rng.sample(['ok', 'data', 'undo', 'warning'], 4):
            out[key] = body if key == 'data' else rvalue(1)
        return out

    def long_case(shown, key='longValue', offset=ABSENT):
        c = {'op': 'L', 'shown': shown, 'key': key}
        if offset is not ABSENT:
            c['offset'] = offset
        cases.append(c)

    def long_text(n):
        r = rng.random()
        if r < 0.3:
            return ''.join(pick(['a', 'é', '한', '\U0001f600', '"', '\n', '\x01', 'b']) for _ in range(n))
        if r < 0.5:
            return '\U0001f600' * n
        if r < 0.6:
            return 'a' * n
        return rtext(n, False)

    def shown_of(value, head_keys, key='longValue'):
        head = {}
        names = list(head_keys) + [key]
        rng.shuffle(names)
        for name in names:
            head[name] = value if name == key else pick([5, 'x', None, rtext(20, False), 2 ** 53, [1, 2]])
        out = {}
        for name in rng.sample(['ok', 'outcome', 'result'], 3):
            out[name] = head if name == 'result' else (True if name == 'ok' else pick(['partial', 'x' * 200]))
        return out

    # shrinkPage: sizes around RESULT_BYTES (items of 10..400 bytes, 2..300 items), both channels, every layout.
    for layout in range(12):
        for n in [2, 3, 5, 20, 80, 300]:
            for size in [10, 60, 400]:
                body, start = holder(n, size, layout)
                shrink(body, False)
                shrink(screen_wrap(body), True, args=pick(OFFSETS))
    # Holder edge cases: offset from args, missing end, end - start < 2, no carrier, non-record holders and replies.
    for args in OFFSETS:
        items = [rtext(200) for _ in range(30)]
        shrink({'items': items, 'nextOffset': 30 if isinstance(args, bool) or not isinstance(args, int) else args + 30}, False, args=args)
        shrink({'items': items, 'total': 31}, False, args=args)
    for reply in [ABSENT, None, 5, 'x', [1, 2, 3], {}, {'items': [1], 'nextOffset': 1}, {'items': [1, 2], 'total': 2, 'nextOffset': 'x'},
                  {'items': [1, 2, 3], 'nextOffset': 3, 'offset': 2}, {'items': ['a' * 5000, 'b'], 'nextOffset': 2},
                  {'nextOffset': ['a' * 3000] * 2, 'total': 2}, {'more': ['a' * 3000] * 2, 'total': 2},
                  {'items': ['a' * 3000] * 3, 'nextOffset': 3, 'more': True}, {'items': ['sk-SECRET-0001' * 300] * 4, 'total': 4}]:
        shrink(reply, False)
        shrink({'data': reply} if reply is not ABSENT else ABSENT, True)
        shrink(reply, True)
    for outcome in [ABSENT, 'partial', 'sk-SECRET-0001', {'x': ['sk-SECRET-0002']}, None, 'x' * 5000]:
        body, start = holder(50, 100, 1)
        shrink(body, False, outcome=outcome)
    # longValueText: strings around AI_RESULT_BYTES with surrogate pairs at the cut, escapes, offsets in pairs and past the end.
    for n in [0, 1, 2, 3, 100, 1499, 1500, 1501, 2999, 3000, 3001, 6000]:
        for kind in ['a', '\U0001f600', 'é', '"', 'mix']:
            value = ('a\U0001f600é"\n' * n)[:n] if kind == 'mix' else kind * n
            for offset in [ABSENT, 0, 1, 2, 3, 1499, 1500, 2999, 3000, 3001, n, n + 1, -3, 1.5, '2', 2 ** 53]:
                long_case(shown_of(value, []), 'longValue', offset)
    for head in [['offset'], ['end', 'text'], ['nextOffset'], ['textTotal', 'nextOffset', 'offset', 'end', 'text'], ['title', '0'],
                 ['x' * 1000], ['big']]:
        for n in [10, 2900, 5000]:
            for offset in [ABSENT, 0, 2000, n]:
                shown = shown_of('\U0001f600a' * (n // 2), head)
                if 'big' in head:
                    shown['result']['big'] = 'y' * 2990
                long_case(shown, 'longValue', offset)
    for value in [{'a': ['\U0001f600' * 2000]}, [1, 2, 3], 5, None, True, '', {'longValue': 'x' * 4000}, ['é' * 1600]]:
        for offset in [ABSENT, 0, 5, 3000]:
            long_case(shown_of(value, ['title']), 'longValue', offset)
            long_case(shown_of(value, ['offset'], 'report'), 'report', offset)
    for shown in [{}, {'result': 5}, {'result': [1]}, {'result': {'other': 1}}, {'ok': True}, {'result': {'text': 'abc'}}]:
        long_case(shown)
        long_case(shown, 'text', 1)
    fixed = len(cases)
    for _ in range(count):
        r = rng.random()
        if r < 0.5:
            body, start = holder(rng.randrange(2, 200), rng.randrange(5, 300))
            if rng.random() < 0.5:
                shrink(body, False, args=pick(OFFSETS + [ABSENT] * 4))
            else:
                shrink(screen_wrap(body), True, args=pick(OFFSETS + [ABSENT] * 4))
        else:
            value = long_text(rng.randrange(0, 5000)) if rng.random() < 0.8 else rvalue(4, False)
            key = pick(['longValue', 'report', 'text', 'offset'])
            heads = rng.sample(['offset', 'end', 'textTotal', 'nextOffset', 'text', 'title', 'more', '3'], rng.randrange(0, 5))
            long_case(shown_of(value, [h for h in heads if h != key], key), key, pick(OFFSETS + [ABSENT] * 4 + [rng.randrange(0, 6000)] * 4))
    return cases, fixed

def judge(work, args):
    pinned = oracle(work, args.lair_copy)
    cases, fixed = generate(args.seed, args.random)
    data = work / 'cases.json'
    data.write_text(json.dumps(cases), encoding='utf-8')
    result = command(['node', HERE / 'judge.mjs', pinned, data])
    rows = result.stdout.splitlines()
    if len(rows) != len(cases):
        raise RuntimeError(f'Node produced {len(rows)} answers for {len(cases)} cases')
    answered = sum(1 for row in rows if not row.endswith('\t~'))
    print(f'Lair oracle: {fixed} fixed + {args.random} random cases, seed={args.seed}; {answered} answered, '
          f'{len(rows) - answered} undefined', flush=True)
    wire = [row.split('\t')[0] + '\n' for row in rows]
    expected = [row.split('\t')[1] for row in rows]
    return cases, expected, wire


def load_module(name, path):
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def build(work, name, g2, piece, backend=None, root_path=None):
    spec = PIECES[piece]
    dest = work / f'{name}_{piece}'
    dest.mkdir()
    root_path = root_path or HERE / spec['root']
    extra = ['--cfg', 'lane_hand']
    solution = HERE / spec['hand']
    if backend:
        result = g2.compile_pruv('rs', str(root_path), str(dest), backend, [
            '--manifest', str(root_path.with_name('pruv.json')),
            '--proof-cache', str(work / 'proof'), '--module-cache', str(work / 'modules'),
        ])
        if result['rc']:
            return None, result['errors'] or result['stderr']
        solution = Path(result['rs'])
        extra = []
        if backend == 'llvm':
            sys.path.insert(0, str(REPO / 'tests'))
            import llvm_lto
            extra = llvm_lto.bench_link_args(g2.CLANG, result['ll'], REPO / 'pruvc/runtime.c', 'gen', rustc=g2.RUSTC)
            extra += ['--cfg', 'lane_llvm']
    rustc = os.environ.get('RUSTC') or g2.RUSTC
    template = (HERE / spec['harness']).read_text(encoding='utf-8')
    harness = dest / 'main.rs'
    harness.write_text(template.replace('"@SOL@"', json.dumps(str(solution), ensure_ascii=False)), encoding='utf-8')
    runner = dest / 'runner'
    command([rustc, '-O', '--edition', '2021', '--check-cfg', 'cfg(lane_hand,lane_llvm)', harness, '-o', runner, *extra])
    return runner, None


def compare(exes, name, judged):
    cases, expected, wire = judged
    answers = [None] * len(cases)
    for piece, exe in exes.items():
        out = command([exe, 'cases'], input=''.join(wire)).stdout.splitlines()
        if len(out) != len(cases):
            raise RuntimeError(f'{name}/{piece}: {len(out)} output lines for {len(cases)} cases')
        answers = out
    errors = [(i, case, want, got) for i, (case, want, got) in enumerate(zip(cases, expected, answers)) if got != want]
    for i, case, want, got in errors[:3]:
        print(f'{name} case {i} {repr(case)[:240]}: expected {repr(want)[:240]}, got {repr(got)[:240]}')
    print(f'{name}: {len(cases)} cases, {len(errors)} differences', flush=True)
    return bool(errors)


MUTANTS = [
    ('result_bytes', 'root', 'const RESULT_BYTES: i64 = 4096;', 'const RESULT_BYTES: i64 = 4095;'),
    ('ai_bytes', 'root', 'const AI_RESULT_BYTES: i64 = 3000;', 'const AI_RESULT_BYTES: i64 = 2999;'),
    ('search_first', 'root', '    if ok { return Search { low: s.max,', '    if ok && false { return Search { low: s.max,'),
    ('search_floor', 'root', 'probe: (low + high + 1) / 2', 'probe: (low + high) / 2'),
    ('more_bool', 'root', '(vk == 1 || vk == 2) && key_is(text, ks, ke, "more")', 'vk == 2 && key_is(text, ks, ke, "more")'),
    ('next_in_place', 'root', '    if key_is(text, ks, ke, "nextOffset") {', '    if false && key_is(text, ks, ke, "nextOffset") {'),
    ('old_next_kept', 'root', '        if end < total { out = put_int(move out, end); }\n', '        if end <= total { out = put_int(move out, end); }\n'),
    ('align_back', 'root', '  if cut.inside && offset > 0 { return At', '  if false && cut.inside && offset > 0 { return At'),
    ('slice_back', 'root', '    if end - 1 > offset { end = end - 1; }', '    if end - 1 >= offset { end = end - 1; }'),
    ('lone_cost', 'root', '    if cut.inside { lone = high_surrogate(text, cut.pos); }\n', ''),
    ('carrier_unique', 'root', '  if found != 1 { return None; }', '  if found < 1 { return None; }'),
    ('args_offset', 'root', '  if !have_start {\n    match args_offset {', '  if false {\n    match args_offset {'),
    ('end_total', 'root', '  if !have_end {\n    let tt', '  if false {\n    let tt'),
    ('want_two', 'root', '  if want < 2 { return None; }', '  if want < 3 { return None; }'),
    ('outcome_omit', 'root', '  if len(outcome) > 0 {', '  if true {'),
    ('units_pair', 'root', "    if c >= '\\u{10000}' { n = n + 1; }\n", ''),
    ('offset_clamp', 'root', 'if asked > total { asked = total; }', ''),
    ('screen_data', 'root', 'holder = member(reply, doc, 0, "data");', 'holder = member(reply, doc, 0, "undo");'),
]


def mutants(work, g2, judged, selected):
    failed = False
    for name, piece, before, after in MUTANTS:
        if selected and name not in selected:
            continue
        original = (HERE / PIECES[piece]['root']).read_text(encoding='utf-8')
        if original.count(before) != 1:
            raise RuntimeError(f'{name}: expected a unique mutation site')
        dest = work / ('source_' + name)
        dest.mkdir()
        root = dest / 'root.pruv'
        root.write_text(original.replace(before, after), encoding='utf-8')
        # The mutant lives in the work folder: the package paths are relative again from there (absolute paths are refused).
        manifest = json.loads((HERE / PIECES[piece]['manifest']).read_text(encoding='utf-8'))
        for dep in manifest['dependencies'].values():
            dep['path'] = os.path.relpath((HERE / dep['path']).resolve(), dest.resolve())
        (dest / 'pruv.json').write_text(json.dumps(manifest), encoding='utf-8')
        exe, error = build(work, 'mutant_' + name, g2, piece, 'rust', root)
        if error:
            killed = isinstance(error, list) and all(
                e.get('stage') in ('proof', 'verify') and e.get('code') not in ('timeout', 'verify_unknown', 'verify_resource_limit', 'verify_timeout') for e in error)
            print(f'{name}: {"killed by verifier" if killed else "build failed"} {error}', flush=True)
        else:
            killed = compare({piece: exe}, name, judged)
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
            peak = 0
            for exe in executables[lane].values():
                result = command([*clock, exe, 'smoke', args.rounds])
                for line in result.stdout.splitlines():
                    row = json.loads(line)
                    rows[lane].setdefault(row['cell'], []).append(row)
                if clock:
                    pattern = r'Maximum resident set size \(kbytes\):\s+(\d+)' if linux else r'(?m)^(\d+)$'
                    match = re.search(pattern, result.stderr)
                    if not match:
                        raise RuntimeError(f'{lane}: max RSS was unavailable')
                    peak = max(peak, int(match[1]) * (1024 if linux else 1))
            rss[lane].append(peak)

    def metrics(lane, cell):
        reps = rows[lane][cell]
        if len(reps) != args.k or len({rep['check'] for rep in reps}) != 1:
            raise RuntimeError(f'{lane}: incomplete or inconsistent {cell} results')
        return (statistics.median(rep['ns'] for rep in reps), statistics.median(rep['allocs'] for rep in reps),
                statistics.median(rep['heap'] for rep in reps), reps[0]['check'])

    if any(set(cells) != set(rows['hand']) for cells in rows.values()) or not rows['hand']:
        raise RuntimeError('missing or inconsistent smoke cells')
    print(f'Smoke K={args.k}, {args.rounds} rounds per process. Time ns / allocs / peak live heap B per round.')
    failed = False
    for cell in rows['hand']:
        hand = metrics('hand', cell)
        columns = [f'{cell:<20} hand={hand[0]:.0f}/{hand[1]:.0f}/{hand[2]:.0f}']
        for lane in lanes[1:]:
            ns, allocations, heap, check = metrics(lane, cell)
            columns.append(f'{lane}={ns:.0f}/{allocations:.0f}/{heap:.0f} ({ns/max(hand[0], 1):.3f}x)'
                           + (' GAP' if ns / max(hand[0], 1) > 1.0 else ''))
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
    parser.add_argument('--random', type=int, default=10000)
    parser.add_argument('--k', type=int, default=3)
    parser.add_argument('--rounds', type=int, default=3)
    parser.add_argument('--mutant', action='append', choices=[row[0] for row in MUTANTS])
    args = parser.parse_args()
    if args.random < 0 or args.k < 1 or args.rounds < 1:
        parser.error('--random must be nonnegative and --k/--rounds positive')
    run_cases = args.only in (None, 'cases') and not args.smoke
    run_mutants = args.only in (None, 'mutants') and not args.smoke
    run_perf = args.smoke or args.only in (None, 'perf')
    with TemporaryDirectory(dir=HERE, prefix='.pageshrink-') as directory:
        work = Path(directory)
        os.environ['TMPDIR'] = directory
        judged = judge(work, args) if run_cases or run_mutants else None
        executables = {}
        failed = False
        if run_cases or run_perf:
            g2 = load_module('g2', REPO / 'bench/g2/run.py')
            executables['hand'] = {piece: build(work, 'hand', g2, piece)[0] for piece in PIECES}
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
                built = {}
                for piece in PIECES:
                    exe, error = build(work, backend, g2, piece, backend)
                    if error:
                        print(f'{lane}/{piece}: compile/verify failed {error}', flush=True)
                        failed = True
                        break
                    built[piece] = exe
                else:
                    executables[lane] = built
                    if run_cases or (run_mutants and backend == 'rust'):
                        failed |= compare(built, lane, judged)
            except (RuntimeError, OSError, subprocess.TimeoutExpired) as error:
                print(f'{lane}: {error}', file=sys.stderr, flush=True)
                failed = True
        if run_mutants and 'rs/rust' in executables and not failed:
            failed |= mutants(work, g2, judged, args.mutant)
        if run_perf and executables:
            failed |= smoke(executables, args)
        return int(failed)


if __name__ == '__main__':
    try:
        sys.exit(main())
    except (RuntimeError, OSError, subprocess.TimeoutExpired) as error:
        sys.exit(str(error))
