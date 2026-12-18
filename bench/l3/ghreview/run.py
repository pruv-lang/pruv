"""LMAP-WF differential cases, mutation checks, and performance smoke (Lair src/backend/github.ts storedPr pick,
checkLogPage, text / cut / lineOf, the readThreads node walk and the readPrReviews review loop over
src/backend/requests/ai-result.ts largestFit / alignOffset / fitSlice)."""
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
COMMIT = '3a86c2288'
LAIR = Path(os.environ.get('LAIR_REPO', Path.home() / 'Projects/lair'))
GITHUB = 'src/backend/github.ts'
AI = 'src/backend/requests/ai-result.ts'
# (path, first, last, sha256, prefix, suffix): the judged lines, wrapped where they are statements of a host function.
RANGES = [
    (AI, 5, 5, 'e982a4b15987564c5f37eb3ab888ad39efaf336ea0133848b5530403ccbf79b5', '', ''),             # AI_RESULT_BYTES
    (AI, 7, 7, 'f3cab9113ccfd1bb719e745742c7009984855483091c161163163c173e4a4f52', '', ''),             # bytesOf
    (AI, 22, 33, '73f791843c66fdc6e718133db7300172ca7326faecf4dc39fd2ac4cfa644c5b0', '', ''),           # largestFit
    (AI, 35, 36, '30c3a96122439983a96194fc4f4aa73f22ce2a0bb042dfd661b8e61b3e8ce17f', '', ''),           # isHigh/LowSurrogate
    (AI, 38, 41, '0107bba78453044df5482de9d2a601e4f5da694e7baa41a29be28fa63ec78ee3', '', ''),           # alignOffset
    (AI, 64, 76, 'f29eac1fb53f65cae6bc3ea11206b53d65058c8e750cb227a322f83e6ccecad2', '', ''),           # fitSlice
    (GITHUB, 170, 171, 'a2296b52d8f1ef4c66e4f11976c2332d7c8ad22eff9579a8e41170d1c89f9efa',
     'export function ghJsonRead(ran) {', '}'),                                                          # ghJson JSON.parse
    (GITHUB, 420, 420, '22bed89535689939acffef1bcf1115b944ac3bceca9aea94f5c13fa0a0ebfdd1', '', ''),     # text
    (GITHUB, 1318, 1318, 'f35616c73fd22d2331ea762a9fb4a19df759165f461bf231b2d888e4235c4e83', '', ''),   # REVIEW_TEXT_CHARS
    (GITHUB, 1324, 1325, '77075c2f660e92f5e9523eb6bc4b6dada8d404aeab36aa7e431cab51e61361d3',
     'export function storedPrPick(store, found, number) {', '}'),                                      # storedPr pick
    (GITHUB, 1333, 1346, '9e53d39f53367a2ea62dab51bc2857eac534de3bd2f4a67107c524f0ef17b024', '', ''),   # checkLogPage
    (GITHUB, 1401, 1405, 'bb9d2357657809dd234373eaabfd02b51cb823204d86c6bad2a38ff09ee25955', '', ''),   # cut, lineOf
    (GITHUB, 1415, 1430, 'e49093cdfdab0521f3cd8f585be79dbd521a261db6b9548e8c5df4d9f3c04042',
     'export function readThreadsWalk(ran) {', '}'),                                                     # readThreads walk
    (GITHUB, 1446, 1451, '1a17d0cd168ac1d8624226f1857f567416e546fb53eb1058444652d91d7e81a1',
     'export function reviewsLoop(view) {\n  const errors = [];\n  const errorsEn = [];', '  return reviews;\n}'),  # reviews loop
]
# Host stubs before the judged lines (only which failure branch was taken is compared) and the exports after them.
STUBS = '''const reasonText = (text: string) => text;
const unreadableWire = (_text: string) => 'UNREADABLE';
const wire = (key: string) => ({ key });
const wireLocal = (_i18n: unknown, reason: string) => reason;'''
GLUE = 'export { checkLogPage };'

PIECES = {
    'root': dict(root='root.pruv', manifest='pruv.json', harness='harness.rs', hand='hand/ghreview.rs'),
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
    blocks = [STUBS]
    for path, first, last, digest, prefix, suffix in RANGES:
        if path not in files:
            files[path] = source(copy, path).split('\n')
        text = '\n'.join(files[path][first - 1:last])
        if hashlib.sha256(text.encode()).hexdigest() != digest:
            raise RuntimeError(f'{path}:{first}-{last} differs from Lair {COMMIT}')
        blocks.append('\n'.join(part for part in (prefix, text, suffix) if part))
    blocks.append(GLUE)
    path = work / 'lair.ts'
    path.write_text('\n\n'.join(blocks), encoding='utf-8')
    return path


CHARS = ['a', 'b', 'z', ' ', '/', '"', '\\', '\n', '\t', '\x01', '\x1f', '\x7f', 'é', '한', '\U0001f600', '\U0001f680',
         '\u00a0', '\u2028', '\ufeff', '\u3000', '\u0085', '{', ':', ',']
SPACES = [' ', '\t', '\n', '\r', '\u00a0', '\u2028', '\u2029', '\ufeff', '\u3000', '\u1680', '\u2000', '\u200a', '\u202f',
          '\u205f', '\x0b', '\x0c']
NOT_SPACES = ['\u0085', '\u200b', '\u180e', 'x']
STAMPS = ['2026-12-09T10:00:00.000Z', '2026-12-09T10:00:00.001Z', '2026-12-09T09:59:59.999Z', '2026-01-01T00:00:00.000Z',
          '2025-12-31T23:59:59.999Z', '2026-12-09T10:00:00Z', '2026-12-10T00:00:00.000Z', '']
BUCKETS = ['pass', 'fail', 'pending', 'cancel', 'skip', 'unknown']


def units(text):
    return len(text.encode('utf-16-le')) // 2


def cut_safe(text):
    """Moves a surrogate pair off the 4000-unit cut (README KD-5) by putting an ASCII char first."""
    data = text.encode('utf-16-le')
    while len(data) // 2 > 4000 and 0xd800 <= int.from_bytes(data[7998:8000], 'little') < 0xdc00:
        text = 'a' + text
        data = text.encode('utf-16-le')
    return text


def generate(seed, count):
    rng = random.Random(seed)
    cases = []

    def pick(values):
        return rng.choice(values)

    def rtext(n):
        return ''.join(pick(CHARS) for _ in range(n))

    def dump(value):
        return json.dumps(value, ensure_ascii=rng.random() < 0.3, separators=pick([(',', ':'), (', ', ': ')]))

    # storedPr
    def pr_case(number, prs):
        cases.append({'op': 'P', 'number': number, 'prs': prs})

    def rpr():
        p = {'number': rng.randrange(1, 5)}
        if rng.random() < 0.85:
            p['lastCheckedAt'] = pick(STAMPS)
        return p

    pr_case(1, [])
    pr_case(1, [{'number': 2, 'lastCheckedAt': STAMPS[0]}])
    pr_case(1, [{'number': 1}, {'number': 1}])
    pr_case(1, [{'number': 1}, {'number': 1, 'lastCheckedAt': ''}, {'number': 1, 'lastCheckedAt': STAMPS[1]}])
    pr_case(1, [{'number': 1, 'lastCheckedAt': STAMPS[0]}, {'number': 1, 'lastCheckedAt': STAMPS[0]}])
    pr_case(1, [{'number': 1, 'lastCheckedAt': STAMPS[2]}, {'number': 1, 'lastCheckedAt': STAMPS[0]}, {'number': 1, 'lastCheckedAt': STAMPS[1]}])
    pr_case(3, [{'number': 3, 'lastCheckedAt': ''}, {'number': 3}])
    for _ in range(200):
        pr_case(rng.randrange(1, 5), [rpr() for _ in range(rng.randrange(0, 14))])

    # checkLogPage
    def rcheck():
        c = {'kind': pick(['check-run', 'status-context']), 'name': rtext(rng.randrange(0, 40)),
             'required': pick([True, False, 'unknown']), 'bucket': pick(BUCKETS)}
        for f in ['workflow', 'status', 'conclusion', 'state', 'url', 'startedAt', 'completedAt', 'runId', 'jobId', 'headOid']:
            if rng.random() < 0.6:
                c[f] = rtext(rng.randrange(0, 30)) if rng.random() < 0.5 else pick(STAMPS)
        return c

    def log_text(n):
        r = rng.random()
        if r < 0.3:
            return ''.join(pick(['a', 'é', '한', '\U0001f600', '"', '\n', '\x01', 'b']) for _ in range(n))
        if r < 0.45:
            return '\U0001f600' * n
        if r < 0.55:
            return 'a' * n
        if r < 0.65:
            return '\x01' * n
        return rtext(n)

    def log_case(masked, offset=None, check=None):
        c = {'op': 'C', 'check': check or rcheck(), 'masked': masked, 'redactions': pick([0, 0, 1, 3, 12345]),
             'truncatedByLimit': rng.random() < 0.3}
        if offset is not None:
            c['offset'] = offset
        cases.append(c)

    for n in [1, 2, 3, 100, 499, 500, 501, 1000, 1499, 1500, 1501, 2700, 2999, 3000, 3001, 6000, 20000]:
        for kind in ['a', '\U0001f600', 'é', '"', '\x01', 'mix']:
            masked = ('a\U0001f600é"\n' * n)[:n] if kind == 'mix' else kind * n
            total = units(masked)
            for offset in [None, 0, 1, 2, 3, 1499, 1500, 2999, 3000, 3001, total - 1, total, total + 1, total + 5000]:
                if offset is not None and offset < 0:
                    continue
                log_case(masked, offset)
    big = rcheck()
    big['name'] = 'n' * 2900
    for offset in [None, 0, 10]:
        log_case('x' * 4000, offset, big)
        log_case('\U0001f600' * 4000, offset, big)
    huge = rcheck()
    huge['name'] = '"' * 600
    for offset in [None, 0]:
        log_case('y' * 5000, offset, huge)

    # readThreads
    def body(n=None):
        if n is None:
            n = pick([0, 1, 5, 40, 3999, 4000, 4001, 4002, 6000])
        r = rng.random()
        if r < 0.3:
            text = ''.join(pick(['a', 'é', '한', '\U0001f600', '"', '\n']) for _ in range(n))
        elif r < 0.4:
            text = '\U0001f600' * (n // 2 + 1)
        else:
            text = rtext(n)
        return cut_safe(text)

    def line():
        return pick([None, 0, 1, 12, 4000, -3, 2 ** 53 - 1, -(2 ** 53 - 1), 1.5, -0.25, '12', True, [], {}])

    def comment():
        c = {}
        for key in rng.sample(['author', 'body', 'url', 'createdAt', 'extra'], rng.randrange(2, 6)):
            if key == 'author':
                c[key] = pick([{'login': rtext(rng.randrange(0, 12))}, {'login': 5}, None, 'x', {}, [], {'name': 'n'}])
            elif key == 'body':
                c[key] = pick([body(), body(), body(), 5, None, True, ['x']])
            elif key == 'extra':
                c[key] = {'nested': [1, {'b': 'body'}]}
            else:
                c[key] = pick([rtext(rng.randrange(0, 20)), pick(STAMPS), None, 7])
        return c

    def node():
        r = rng.random()
        if r < 0.06:
            return pick([None, 0, 'x', True, False])
        if r < 0.1:
            return pick([[], [1, 2], [{'path': 'p'}]])
        n = {}
        keys = ['isResolved', 'isOutdated', 'path', 'line', 'originalLine', 'comments', 'id']
        for key in rng.sample(keys, rng.randrange(3, len(keys) + 1)):
            if key in ('isResolved', 'isOutdated'):
                n[key] = pick([True, False, None, 1, 'true'])
            elif key == 'path':
                n[key] = pick([rtext(rng.randrange(0, 30)), 3, None])
            elif key in ('line', 'originalLine'):
                n[key] = line()
            elif key == 'comments':
                n[key] = pick([{'nodes': [comment() for _ in range(rng.randrange(0, 5))]},
                               {'nodes': [comment(), None, 3, 'x', [1], comment()]},
                               {'nodes': None}, {'nodes': {'0': comment()}}, None, [], {'totalCount': 3}])
            else:
                n[key] = rtext(8)
        return n

    def threads_value():
        r = rng.random()
        nodes = [node() for _ in range(rng.randrange(0, 6))]
        if r < 0.75:
            return {'data': {'repository': {'pullRequest': {'reviewThreads': {'nodes': nodes}}}}}
        if r < 0.82:
            return {'data': {'repository': {'pullRequest': {'reviewThreads': {'nodes': pick([None, {}, 'x', 3])}}}}}
        if r < 0.9:
            return {'data': pick([None, {'repository': None}, {'repository': {'pullRequest': None}}]),
                    'errors': pick([[{'message': rtext(rng.randrange(1, 30))}], [{'message': ''}], [], [{}], [None],
                                    {'0': {'message': 'object errors'}}, 'errors', [{'message': 'first'}, {'message': 'second'}],
                                    [[{'message': 'nested'}]]])}
        return pick([None, 5, 'text', [], [nodes], {'errors': [{'message': 'only errors', 'type': 'NOT_FOUND'}]}])

    def threads_case(text):
        cases.append({'op': 'T', 'stdout': text})

    for raw in ['', ' ', 'not json', '{"data":', '{"data":{}}', 'null', '[]', '"x"', '{"errors":[{"message":"a\\u00e9b"}]}',
                '{"data":{"repository":{"pullRequest":{"reviewThreads":{"nodes":[]}}}}}',
                '{"data":{"repository":{"pullRequest":{"reviewThreads":{"nodes":[{"path":"a"}]}}}},"data":null}',
                '{"data":null,"data":{"repository":{"pullRequest":{"reviewThreads":{"nodes":[{"path":"a","path":"b","line":3,"line":null}]}}}}}',
                '{"d\\u0061ta":{"repository":{"pullRequest":{"reviewThreads":{"nodes":[{"p\\u0061th":"esc\\ud83d\\ude00"}]}}}}}',
                '{"errors":[{"message":"m1"}],"errors":{"0":{"message":"m2"}}}',
                '{"data":{"repository":{"pullRequest":{"reviewThreads":{"nodes":[{"line":-0,"originalLine":12.5e0}]}}}}}',
                '  {"data":{"repository":{"pullRequest":{"reviewThreads":{"nodes":[{"isResolved":true,"isOutdated":false}]}}}}}  \n',
                '{"data":{"repository":{"pullRequest":{"reviewThreads":{"nodes":[1,2,3]}}}}} x']:
        threads_case(raw)
    for n in [3998, 3999, 4000, 4001, 4002]:
        for fill in ['a', 'é', '\U0001f600', '"']:
            text = cut_safe((fill * n)[:max(n, 1)])
            threads_case(dump({'data': {'repository': {'pullRequest': {'reviewThreads': {'nodes': [
                {'path': 'p', 'line': 1, 'originalLine': None, 'isResolved': True, 'isOutdated': False,
                 'comments': {'nodes': [{'author': {'login': 'me'}, 'body': text, 'url': 'u', 'createdAt': STAMPS[0]}]}}]}}}}}))
    for _ in range(300):
        threads_case(dump(threads_value()))

    # readPrReviews
    def review():
        r = rng.random()
        if r < 0.08:
            return pick([None, 3, 'x', True, [], ['a']])
        v = {}
        for key in rng.sample(['author', 'state', 'body', 'submittedAt', 'url', 'id', 'commit'], rng.randrange(2, 8)):
            if key == 'author':
                v[key] = pick([{'login': rtext(rng.randrange(0, 12))}, None, {'login': None}, 'x'])
            elif key == 'body':
                v[key] = pick([body(), body(), ''.join(pick(SPACES) for _ in range(rng.randrange(0, 6))),
                               ''.join(pick(SPACES) for _ in range(3)) + pick(NOT_SPACES) + pick(SPACES), 5, None])
            elif key == 'url':
                v[key] = pick(['', 'https://github.com/o/r/pull/1#pullrequestreview-9', rtext(5), None, 3])
            elif key in ('state', 'submittedAt'):
                v[key] = pick(['APPROVED', 'COMMENTED', 'CHANGES_REQUESTED', '', None, pick(STAMPS)])
            else:
                v[key] = {'oid': rtext(6)}
        return v

    def reviews_case(text):
        cases.append({'op': 'R', 'stdout': text})

    for raw in ['', 'x', '{"reviews":', 'null', '5', '[]', '{}', '{"reviews":null}', '{"reviews":{"0":{"body":"b"}}}',
                '{"reviews":[{"body":"\\u00a0\\u2028 \\ufeff"},{"body":"\\u0085"},{"body":"\\t ok \\n","url":"u","url":""}]}',
                '{"reviews":[{"body":"a"}],"reviews":[{"body":"b","author":{"login":"l","login":"m"}}]}',
                '{"reviews":[{"body":"x","url":"\\u0068ttp"}]} ']:
        reviews_case(raw)
    for _ in range(300):
        reviews_case(dump({'reviews': [review() for _ in range(rng.randrange(0, 8))]} if rng.random() < 0.9
                          else pick([{'reviews': None}, {'reviews': 'x'}, {'other': []}, [], None])))

    fixed = len(cases)
    for _ in range(count):
        r = rng.random()
        if r < 0.2:
            pr_case(rng.randrange(1, 5), [rpr() for _ in range(rng.randrange(0, 20))])
        elif r < 0.5:
            masked = log_text(rng.randrange(1, 7000))
            total = units(masked)
            log_case(masked, pick([None, None, 0, rng.randrange(0, total + 2), total, total + 10]))
        elif r < 0.75:
            threads_case(dump(threads_value()))
        else:
            reviews_case(dump({'reviews': [review() for _ in range(rng.randrange(0, 8))]}))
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
    print(f'Lair oracle: {fixed} fixed + {args.random} random cases, seed={args.seed}', flush=True)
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
    ('ai_bytes', 'root', 'const AI_RESULT_BYTES: i64 = 3000;', 'const AI_RESULT_BYTES: i64 = 2999;'),
    ('later_tie', 'root', 'Some(y) => { return str_cmp(x, y) > 0; },', 'Some(y) => { return str_cmp(x, y) >= 0; },'),
    ('later_empty', 'root', 'None => { return len(x) > 0; },', 'None => { return true; },'),
    ('pick_number', 'root', 'if vec_get::<StoredPr>(prs, i).number == number {', 'if vec_get::<StoredPr>(prs, i).number >= number {'),
    ('next_offset', 'root', '  if end < total {\n    out = put(move out, ",\\"nextOffset\\":");', '  if end <= total {\n    out = put(move out, ",\\"nextOffset\\":");'),
    ('lead_unit', 'root', '          if back.inside { lead = Some(low_surrogate(masked, back.pos)); }\n', ''),
    ('tail_unit', 'root', '    if cut.inside { lone = Some(high_surrogate(text, cut.pos)); }\n', ''),
    ('start_pair', 'root', '      if back.inside { start = start + 1; }\n', ''),
    ('offset_clamp', 'root', '        if asked > total { asked = total; }\n', ''),
    ('slice_back', 'root', '    if end - 1 > offset { end = end - 1; }', '    if end - 1 >= offset { end = end - 1; }'),
    ('required_text', 'root', 'Required::Unknown => { out = put(move out, "\\"unknown\\""); },', 'Required::Unknown => { out = put(move out, "false"); },'),
    ('last_key', 'root', 'name) { found = Some(j + 1); }', 'name) { match found { None => { found = Some(j + 1); }, Some(_) => {}, } }'),
    ('errors_object', 'root', '        first = get(text, doc, errors, "0");\n', ''),
    ('empty_message', 'root', '  if len(m) == 0 { return None; }\n', ''),
    ('record_arrays', 'root', '  return doc.tape[6 * at] == 5 || doc.tape[6 * at] == 6;', '  return doc.tape[6 * at] == 6;'),
    ('true_only', 'root', 'doc.tape[6 * v] == 2; },', 'doc.tape[6 * v] >= 1; },'),
    ('blank_body', 'root', '  if is_record(doc, j) && has_text(text, doc, get(text, doc, item, "body")) {', '  if is_record(doc, j) {'),
    ('url_empty', 'root', '      if len(url) > 0 { link = Some(move url); }', '      link = Some(move url);'),
    ('cut_cap', 'root', 'if !units_over(value, 0, n, 4000) {', 'if !units_over(value, 0, n, 3999) {'),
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
    with TemporaryDirectory(dir=HERE, prefix='.ghreview-') as directory:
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
