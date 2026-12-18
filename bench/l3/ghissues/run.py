"""LMAP-WH differential cases, mutation checks, and performance smoke (Lair src/backend/github.ts `readIssues` query clip
and list walk, `readIssue` detail read, with `text`, `positive`, the issue constants and ghJson's JSON.parse)."""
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
COMMIT = 'f049c81ab'
LAIR = Path(os.environ.get('LAIR_REPO', Path.home() / 'Projects/lair'))
GITHUB = 'src/backend/github.ts'
# (path, first, last, sha256, prefix, suffix): the judged lines, wrapped where they are statements of a host function.
RANGES = [
    (GITHUB, 170, 171, 'a2296b52d8f1ef4c66e4f11976c2332d7c8ad22eff9579a8e41170d1c89f9efa',
     'export function ghJsonRead(ran) {', '}'),                                                          # ghJson JSON.parse
    (GITHUB, 420, 420, '22bed89535689939acffef1bcf1115b944ac3bceca9aea94f5c13fa0a0ebfdd1', '', ''),     # text
    (GITHUB, 1228, 1232, '4c740d5b68e656e87e100b50935eac5b22fdcf4a995e08d5acd815693cc95575', '', ''),                                                            # constants, positive
    (GITHUB, 1242, 1243, '1b746d27c4aa72d9500014d5a545ddd543893b04038b4a45ef247a8631353e66',
     'export function issueQuery(search) {\n  const args = [];', '  return args;\n}'),                    # readIssues query
    (GITHUB, 1241, 1253, '0c3b3617736a5be2ae657adcd37577baae6e51b6079ff3fd99230f1fbb9b02ac',
     "export async function readIssuesWalk(ran) {\n  const status = { kind: 'connected', host: 'github.com', baseRepo: 'o/r' };\n"
     "  const folder = '';\n  const search = undefined;\n  const ghJson = async () => ghJsonRead(ran);", '}'),    # readIssues body
    (GITHUB, 1261, 1269, '1c27fecb3274937c31bd35ed7757a2d52c6213db696a59e23e0ed4798bbe93e8',
     "export async function readIssueWalk(number, ran) {\n  const status = { kind: 'connected', host: 'github.com', baseRepo: 'o/r' };\n"
     "  const folder = '';\n  const ghJson = async () => ghJsonRead(ran);", '}'),                           # readIssue body
]
# Host stubs before the judged lines (only which failure branch was taken is compared) and the exports after them.
STUBS = '''const reasonText = (text: string) => text;
const unreadableWire = (_text: string) => 'UNREADABLE';
const wire = (key: string) => ({ key });
const wireLocal = (_i18n: unknown, reason: string) => reason;'''
GLUE = ''

PIECES = {
    'root': dict(root='root.pruv', manifest='pruv.json', harness='harness.rs', hand='hand/ghissues.rs'),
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
         ' ', ' ', '﻿', '　', '\u0085', '{', ':', ',']
SPACES = [' ', '\t', '\n', '\r', ' ', ' ', ' ', '﻿', '　', ' ', ' ', ' ', ' ',
          ' ', '\x0b', '\x0c']
NOT_SPACES = ['\u0085', '​', '᠎', 'x']
JS_SPACE = ''.join(SPACES) + '         '
STAMPS = ['2026-12-09T10:00:00Z', '2026-01-01T00:00:00Z', '']


def units(text):
    return len(text.encode('utf-16-le')) // 2


def at_unit(text, index):
    """The UTF-16 unit at `index`, or 0."""
    data = text.encode('utf-16-le')
    return int.from_bytes(data[2 * index:2 * index + 2], 'little') if 2 * index + 2 <= len(data) else 0


def cut_safe(text, cap):
    """Moves a surrogate pair off the `cap`-unit cut (README KD-5) by putting an ASCII char first."""
    while units(text) > cap and 0xd800 <= at_unit(text, cap - 1) < 0xdc00:
        text = 'a' + text
    return text


def query_safe(text):
    """The same for the query clip, measured on the trimmed text as JS does (README KD-5)."""
    if text is None:
        return None
    for _ in range(4):
        trimmed = text.strip(JS_SPACE)
        if units(trimmed) > 200 and 0xd800 <= at_unit(trimmed, 199) < 0xdc00:
            text = 'a' + text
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

    def pad(n):
        return ''.join(pick(SPACES) for _ in range(n))

    # issue_query
    def query_case(search):
        cases.append({'op': 'Q', 'search': search})

    for s in [None, '', ' ', '\t \n', pad(5), 'x', ' x ', 'x ' * 3, '\u0085', '\u0085x\u0085', '​x', pad(3) + 'a' + pad(3),
              'a' * 199, 'a' * 200, 'a' * 201, 'a' * 199 + ' b', 'a' * 198 + '  b', 'a' * 200 + ' ' * 10, ' ' * 10 + 'a' * 300,
              'a' * 199 + ' b', 'a' * 197 + '　　b', 'a' * 199 + '﻿', '한' * 201, 'é' * 205, '"' * 250]:
        query_case(s)
    for n in [196, 197, 198, 199, 200, 201, 202, 203, 399, 400, 401]:
        for fill in ['a', 'é', '한', '\U0001f600', '"', '\x01', 'ab']:
            for lead in ['', ' ', ' \n']:
                for tail in ['', ' ', ' ﻿']:
                    query_case(query_safe(lead + (fill * n)[:max(n, 1)] + tail))
    for _ in range(200):
        text = ''.join(pick(['a', 'é', '한', '\U0001f600', '"', ' ', '\t', ' ', '　', '\u0085', '-', 'is:open']) for _ in range(rng.randrange(0, 260)))
        query_case(query_safe(pick([text, pad(rng.randrange(0, 4)) + text + pad(rng.randrange(0, 4))])))

    # readIssues
    def number():
        return pick([1, 2, 7, 12, 4000, 2147483647, 2147483646, 2147483648, 0, -1, -5, 9007199254740991, 9007199254740993,
                     99999999999999999999, 1.5, -0.25, '12', True, False, None, [], {}, [3]])

    def named(key, items=None):
        n = rng.randrange(0, 5)
        return [pick([{key: rtext(rng.randrange(0, 12))}, {key: rtext(rng.randrange(1, 12))}, {key: ''}, {key: 5}, {key: None}, {},
                      None, 'x', 3, [key], {'other': 'o', key: 'k'}]) for _ in range(n)]

    def item():
        r = rng.random()
        if r < 0.06:
            return pick([None, 0, 'x', True, False, [], [1, 2], [{'number': 3}]])
        d = {}
        for key in rng.sample(['number', 'title', 'labels', 'assignees', 'author', 'updatedAt', 'url', 'state', 'id', 'extra'], rng.randrange(2, 11)):
            if key == 'number':
                d[key] = number() if rng.random() < 0.3 else rng.randrange(1, 4000)
            elif key == 'labels':
                d[key] = pick([named('name'), named('name'), [], None])
            elif key == 'assignees':
                d[key] = pick([named('login'), named('login'), [], None])
            elif key == 'author':
                d[key] = pick([{'login': rtext(rng.randrange(0, 12))}, {'login': 5}, None, 'x', {}, [], {'name': 'n'}, {'login': None}])
            elif key in ('title', 'url'):
                d[key] = pick([rtext(rng.randrange(0, 30)), 3, None, '', True])
            elif key == 'updatedAt':
                d[key] = pick([pick(STAMPS), None, 7])
            elif key == 'extra':
                d[key] = {'nested': [1, {'number': 9, 'name': 'x'}]}
            else:
                d[key] = rtext(6)
        return d

    def list_case(text):
        cases.append({'op': 'L', 'stdout': text})

    for raw in ['', ' ', 'x', '[', '[{"number":', 'null', '5', '"x"', 'true', '{}', '{"number":1}', '[]', ' [] ', '[null]', '[1,"a",true,[],{}]',
                '[{"number":1}]', '[{"number":0}]', '[{"number":-1}]', '[{"number":2147483647}]', '[{"number":2147483648}]',
                '[{"number":1.5}]', '[{"number":"1"}]', '[{"number":true}]', '[{"number":null}]', '[{"number":9007199254740993}]',
                '[{"number":99999999999999999999}]', '[{"number":1e400}]', '[{"number":-0}]', '[{"number":01}]',
                '[{"number":1,"number":-1}]', '[{"number":-1,"number":2,"title":"t","title":"u"}]',
                '[{"n\\u0075mber":3,"t\\u0069tle":"a\\u00e9\\ud83d\\ude00","labels":[{"n\\u0061me":"l\\u00e9"}]}]',
                '[{"number":3,"labels":null,"assignees":null,"author":null}]',
                '[{"number":3,"labels":[],"assignees":[],"author":{}}]',
                '[{"number":3,"labels":[null,{"name":"a"},"x",{"name":5},{"name":""},{"name":"b"},[],{"name":["c"]}]}]',
                '[{"number":3,"assignees":[{"login":"a"},{"login":""},{},null,{"login":"b","login":"c"}]}]',
                '[{"number":3,"author":"str"},{"number":4,"author":{"login":"l","login":"m"}},{"number":5,"author":{"login":["x"]}}]',
                '[{"number":3,"labels":[{"name":"a","name":null}]}]', '[{"labels":[{"name":"a"}]},{"number":4}]',
                '[[{"number":1}],{"number":2}]', '[{"number":1,"extra":{"number":2,"labels":[1]}}]',
                '[{"number":6,"title":"x"}] trailing', '  \n[{"number":8,"url":"u"}]\n ', '[{"number":9}],', '[{"number":9}][]']:
        list_case(raw)
    for _ in range(300):
        items = [item() for _ in range(rng.randrange(0, 7))]
        list_case(dump(items if rng.random() < 0.92 else pick([None, 5, 'text', {}, {'issues': items}, [[items]]])))

    # readIssue
    def view_case(num, text):
        cases.append({'op': 'V', 'number': num, 'stdout': text})

    def body(n=None):
        if n is None:
            n = pick([0, 1, 5, 40, 9999, 10000, 10001, 10002, 12000])
        r = rng.random()
        if r < 0.3:
            text = ''.join(pick(['a', 'é', '한', '\U0001f600', '"', '\n']) for _ in range(n))
        elif r < 0.4:
            text = '\U0001f600' * (n // 2 + 1)
        else:
            text = rtext(n)
        return cut_safe(text, 10000)

    def view(num):
        r = rng.random()
        if r < 0.06:
            return pick([None, 0, 'x', True, [], [{'number': num}], {}])
        d = {}
        keys = rng.sample(['number', 'title', 'body', 'author', 'url', 'state', 'id', 'labels'], rng.randrange(3, 9))
        if 'number' not in keys and rng.random() < 0.8:
            keys.append('number')
        for key in keys:
            if key == 'number':
                d[key] = pick([num, num, num, num, num, num, num + 1, str(num), None, 1.5, True, [num]])
            elif key == 'body':
                d[key] = pick([body(), body(), body(), 5, None, True, ['x'], {}])
            elif key == 'author':
                d[key] = pick([{'login': rtext(rng.randrange(0, 12))}, {'login': 5}, None, 'x', {}, [], {'name': 'n'}])
            elif key in ('title', 'url', 'state'):
                d[key] = pick([rtext(rng.randrange(0, 20)), 'OPEN', 'CLOSED', None, 7, ''])
            else:
                d[key] = rtext(5)
        return d

    for num in [1, 7, 2147483647]:
        for raw in ['', 'x', '{"number":' + str(num), 'null', '[]', '"x"', str(num), '{}', '{"number":%d}' % num,
                    '{"number":%d,"number":%d}' % (num + 1 if num < 2147483647 else 1, num),
                    '{"number":%d,"number":0}' % num, '{"number":"%d"}' % num, '{"number":%d.0}' % num if False else '{"number":%d}' % num,
                    '{"number":%d,"title":"t\\u00e9","body":"b\\ud83d\\ude00","author":{"login":"a","login":"b"},"url":"u","state":"OPEN"}' % num,
                    '{"number":%d,"title":null,"body":null,"author":null}' % num,
                    '{"n\\u0075mber":%d,"b\\u006fdy":"x"}' % num, ' {"number":%d,"body":"x"} ' % num,
                    '{"number":%d} x' % num, '[{"number":%d}]' % num, '{"number":%d,"body":["x"],"author":"s"}' % num]:
            view_case(num, raw)
    for num in [0, -1, -5, 2147483648, 3000000000, 9007199254740991, -9007199254740991]:
        for raw in ['', 'x', '{"number":%d}' % num, '[]']:
            view_case(num, raw)
    for n in [9998, 9999, 10000, 10001, 10002, 10003]:
        for fill in ['a', 'é', '\U0001f600', '"', '\n', '한']:
            text = cut_safe((fill * n)[:max(n, 1)], 10000)
            view_case(5, dump({'number': 5, 'title': 't', 'body': text, 'author': {'login': 'me'}, 'url': 'u', 'state': 'OPEN'}))
    for _ in range(300):
        num = pick([1, 2, 7, 12, 4000, 2147483647, 5, 5, 5])
        view_case(pick([num, num, num, num, 0, -1, 2147483648]) if rng.random() < 0.9 else num, dump(view(num)))

    fixed = len(cases)
    for _ in range(count):
        r = rng.random()
        if r < 0.3:
            text = ''.join(pick(['a', 'é', '한', '\U0001f600', '"', ' ', '\t', ' ', '　', '\u0085', '-', 'is:open']) for _ in range(rng.randrange(0, 420)))
            query_case(query_safe(pick([None, text, pad(rng.randrange(0, 4)) + text + pad(rng.randrange(0, 4))])))
        elif r < 0.65:
            list_case(dump([item() for _ in range(rng.randrange(0, 8))]))
        else:
            num = pick([1, 2, 7, 12, 4000, 2147483647, 5, 5, 5])
            view_case(num, dump(view(num)))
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
    extra = []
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
    rustc = os.environ.get('RUSTC') or g2.RUSTC
    template = (HERE / spec['harness']).read_text(encoding='utf-8')
    harness = dest / 'main.rs'
    harness.write_text(template.replace('"@SOL@"', json.dumps(str(solution), ensure_ascii=False)), encoding='utf-8')
    runner = dest / 'runner'
    command([rustc, '-O', '--edition', '2021', harness, '-o', runner, *extra])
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
    ('query_cap', 'root', 'let cut: usize = units_prefix(view, 200);', 'let cut: usize = units_prefix(view, 199);'),
    ('query_lead', 'root', '      let lo: usize = trim_start(text, 0, n);', '      let lo: usize = 0;'),
    ('query_clip_trim', 'root', '  let end: usize = trim_end(view, 0, cut);', '  let end: usize = cut;'),
    ('back_nbsp', 'root', 'b[end - 2] == 194 && last == 160 { return 2; }', 'b[end - 2] == 194 && last == 161 { return 2; }'),
    ('back_ideographic', 'root', '|| (a == 227 && middle == 128 && last == 128)', '|| (a == 227 && middle == 128 && last == 129)'),
    ('back_bom', 'root', '|| (a == 239 && middle == 187 && last == 191) { return 3; }', '|| (a == 239 && middle == 187 && last == 190) { return 3; }'),
    ('body_cap', 'root', 'if !units_over(value, 0, n, 10000) {', 'if !units_over(value, 0, n, 9999) {'),
    ('body_prefix', 'root', 'let p: usize = units_prefix(value, 10000);', 'let p: usize = units_prefix(value, 9999);'),
    ('body_flag', 'root', 'subview(value, 0, i64(p))), truncated: true };', 'subview(value, 0, i64(p))), truncated: false };'),
    ('positive_low', 'root', 'if x > 0 && x <= 2147483647 { return x; }', 'if x > 1 && x <= 2147483647 { return x; }'),
    ('positive_high', 'root', 'if x > 0 && x <= 2147483647 { return x; }', 'if x > 0 && x < 2147483647 { return x; }'),
    ('last_key', 'root', 'name) { found = Some(j + 1); }', 'name) { match found { None => { found = Some(j + 1); }, Some(_) => {}, } }'),
    ('names_empty', 'root', 'if len(name) > 0 && len(out) + 1 < 1099511627776 {', 'if len(out) + 1 < 1099511627776 {'),
    ('label_key', 'root', 'get(text, doc, item, "labels"), "name");', 'get(text, doc, item, "labels"), "login");'),
    ('assignee_key', 'root', 'get(text, doc, item, "assignees"), "login");', 'get(text, doc, item, "assignees"), "name");'),
    ('author_key', 'root', '  let author: String = text_of(text, doc, get(text, doc, get(text, doc, item, "author"), "login"));',
     '  let author: String = text_of(text, doc, get(text, doc, get(text, doc, item, "author"), "name"));'),
    ('updated_key', 'root', 'get(text, doc, item, "updatedAt")', 'get(text, doc, item, "updated")'),
    ('url_key', 'root', '  let url: String = text_of(text, doc, get(text, doc, item, "url"));', '  let url: String = text_of(text, doc, get(text, doc, item, "html_url"));'),
    ('not_array', 'root', '|| doc.tape[0] != 5 {', '|| (doc.tape[0] != 5 && doc.tape[0] != 6) {'),
    ('skip_number', 'root', '    if number > 0 && len(issues) + 1 < 1099511627776 {', '    if number > 1 && len(issues) + 1 < 1099511627776 {'),
    ('view_number', 'root', 'if positive(text, doc, get(text, doc, root, "number")) != number { return IssueRead::NotIssue; }',
     'if positive(text, doc, get(text, doc, root, "number")) < number { return IssueRead::NotIssue; }'),
    ('bad_number', 'root', 'if number < 1 || number > 2147483647 { return IssueRead::BadNumber; }', 'if number < 0 || number > 2147483647 { return IssueRead::BadNumber; }'),
    ('view_state', 'root', 'get(text, doc, root, "state")', 'get(text, doc, root, "status")'),
    ('view_body', 'root', 'cut_of(text, doc, get(text, doc, root, "body"))', 'cut_of(text, doc, get(text, doc, root, "title"))'),
    ('view_author', 'root', 'get(text, doc, get(text, doc, root, "author"), "login")', 'get(text, doc, get(text, doc, root, "author"), "name")'),
    ('view_title', 'root', 'let title: String = text_of(text, doc, get(text, doc, root, "title"));', 'let title: String = text_of(text, doc, get(text, doc, root, "name"));'),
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
    with TemporaryDirectory(dir=HERE, prefix='.ghissues-') as directory:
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
