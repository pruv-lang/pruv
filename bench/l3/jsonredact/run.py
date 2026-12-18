"""LMAP-VX / LMAP-ZY structure check, differential cases, mutation checks, and performance smoke (Lair src/backend/app-actions.ts redactValue /
maskSecrets / SECRET_KEY over src/backend/provider-accounts.ts redactProviderKeys)."""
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
COMMIT = 'dc75b4738'
LAIR = Path(os.environ.get('LAIR_REPO', Path.home() / 'Projects/lair'))
ACCOUNTS = 'src/backend/provider-accounts.ts'
BACKEND = 'src/backend/app-actions.ts'
RANGES = [
    (ACCOUNTS, 27, 27, 'd19d71ae39058f7c754042f4b1fb1170bdeb6841284de1f8f64554008e338fa4'),     # REDACTED
    (ACCOUNTS, 172, 172, 'cd9a342d548f97777ae61b47448547c8bc9e3c3ec020f28415a4b887175a7d99'),   # everKeys
    (ACCOUNTS, 174, 174, '0ab5ddeb5c92b029f9aed3eab5c2b19f38d5da0c3077bd31df1c9d914eb9f8d2'),   # everKeysEscaped
    (ACCOUNTS, 248, 340, 'd03682c4f3f95ee6be812d7c040f180ecda79fbb1e0b2c259e4b3e28e26a07f2'),   # redactProviderKeys .. failureTable
    (BACKEND, 238, 238, '9ff8a55fe40169a446153f5e4241058d868577d5ee6454e34b85d744fa57d89e'),    # SECRET_KEY
    (BACKEND, 299, 299, '087de5c8a6de64fcff5913d8fea87de4befb739f42125ba122098b41d46a5cd7'),    # isRecord
    (BACKEND, 779, 793, '0cbcb271da336027d5db873a5cfc7f3a139ec6ed67fe34320a350e8fb8a070f1'),    # redactValue
    (BACKEND, 862, 868, 'f46e1e8c5e73939894ab5286c0b5e2194dd696725d01f55ffdb1a4724f66bc43'),    # maskSecrets
]
# Glue after the judged lines: tablesOf (the Lair one caches {fail, reversed, reversedFail} per form in a module Map;
# only `.fail` is read here, the same table), a setter for the module sets, and the exports.
GLUE = '''const tablesOf = (form: string) => ({ fail: failureTable(form) });
export function setKeys(keys: string[], escaped: string[]): void {
  everKeys.clear(); everKeysEscaped.clear();
  for (const k of keys) everKeys.add(k);
  for (const e of escaped) everKeysEscaped.add(e);
}
export { redactValue, maskSecrets };'''

PIECES = {
    'root': dict(root='root.pruv', manifest='pruv.json', harness='harness.rs', hand='hand/jsonredact.rs'),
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


CHARS = ['a', 'b', 'z', ' ', '/', '"', '\\', '\n', '\t', '\r', '\b', '\f', '\x01', '\x1a', '\x1f', '\x7f', 'é', '한',
         '\U0001f600', '�', ' ', '{', '}', ':', ',', '<', '>']
# Registered keys: plain, with escapable characters (they get escaped forms), multi-byte, overlapping, digit-only (a
# redacted integer-like key moves: KD-1) and short ones that make colliding redacted keys.
KEYS = ['sk-SECRET-0001', 'sk-SECRET-0002', 'ab"cd\\ef', 'tok\nen-1', 'éééé', '\U0001f600-key', 'aaaa', 'aaa',
        'SECRET', 'secret-0', '12', '7', 'x', '<redacted>', 'redacted', 'a\tb', '\x01\x01']
# Key names around SECRET_KEY: each word, case, the (?<!tab|set|pane) look-behind, and escapes that fake a word in the
# raw token (`\t` + `oken`, `\u001a` + `uth`) but not in the decoded key.
NAMES = ['token', 'Token', 'TOKEN', 'mytoken', 'secret', 'clientSecret', 'password', 'passwd', 'apikey', 'apiKey', 'api_key',
         'key', 'Key', 'KEY', 'keys', 'monkey', 'tabKey', 'tabkey', 'TABKEY', 'setKey', 'paneKey', 'PaneKey', 'tabsKey',
         'tablekey', 'settKey', 'xpaneKey', 'pane key', 'pan', 'auth', 'Authorization', 'author', 'oauth', 'credential',
         'credentials', 'cred', 'tok', 'oken', '\token', '\tken', '\x1auth', '\x1aauth', 'a\nuth', 'au\nth', '\x0bey',
         'tab\x0bkey', 'id', 'name', 'value', 'items', 'data', '0', '12', '7', '01', '', 'sk-SECRET-0001', 'aaaa', 'aaab',
         'xaaaa', 'x<redacted>', 'é', 'kéy', 'to​ken', 'Key']
NUMBERS = [0, 1, -1, 42, 2 ** 31, 2 ** 53 + 1, 10 ** 21, 1.5, -0.0, 1e-7, 0.1, 123456.789]


def generate(seed, count):
    rng = random.Random(seed)
    cases = []

    def pick(values):
        return rng.choice(values)

    def rtext(n):
        parts = []
        for _ in range(n):
            r = rng.random()
            parts.append(pick(KEYS) if r < 0.15 else json.dumps(pick(KEYS))[1:-1] if r < 0.2 else pick(CHARS))
        return ''.join(parts)

    def scalar():
        r = rng.random()
        if r < 0.25:
            return pick(NUMBERS)
        if r < 0.35:
            return pick([True, False])
        if r < 0.45:
            return None
        return rtext(rng.randrange(0, 8))

    def rvalue(depth):
        r = rng.random()
        if depth <= 0 or r < 0.4:
            return scalar()
        if r < 0.6:
            return [rvalue(depth - 1) for _ in range(rng.randrange(0, 5))]
        out = {}
        for _ in range(rng.randrange(0, 7)):
            out[pick(NAMES) if rng.random() < 0.7 else rtext(rng.randrange(0, 5))] = rvalue(depth - 1)
        return out

    def keys():
        return rng.sample(KEYS, rng.randrange(0, 6))

    def redact(value, ks=None, redact_keys=None):
        cases.append({'op': 'R', 'value': value, 'keys': keys() if ks is None else ks,
                      'redactKeys': rng.random() < 0.7 if redact_keys is None else redact_keys})

    def mask(value):
        cases.append({'op': 'M', 'value': value})

    def chain(levels, leaf, array=False):
        value = leaf
        for i in range(levels):
            value = [value, i] if array else {'k': value, 'n': i, 'token': i}
        return value

    # SECRET_KEY: every name with a nested, scalar and array value; key redaction of each name.
    for name in NAMES:
        for v in [1, 'v', None, [1, {'token': 2}], {'id': 1, 'password': 'p'}]:
            mask({name: v, 'pad': 1})
        for ks in [['oken'], ['sk-SECRET-0001', 'aaaa'], ['12', '7'], ['\t', 'x'], ['a\tb']]:
            redact({name: name + ' sk-SECRET-0001 ' + name}, ks, True)
            redact({name: name}, ks, False)
    # Depth limits: redactValue 64 (strings, numbers, containers at 63..66), maskSecrets 6 (5..8), objects and arrays.
    for levels in range(60, 68):
        for leaf in ['sk-SECRET-0001', 5, None, {}, [], {'aaaa': 'aaaa'}]:
            for array in (False, True):
                redact(chain(levels, leaf, array), ['sk-SECRET-0001', 'aaaa'], True)
    for levels in range(3, 10):
        for leaf in ['x', 5, {'token': 1}, [1, 2], {}]:
            for array in (False, True):
                mask(chain(levels, leaf, array))
    # maskSecrets keeps 50 items of an array, at every level.
    for n in [0, 1, 49, 50, 51, 120]:
        mask(list(range(n)))
        mask({'a': [{'token': i, 'v': [i] * n} for i in range(n)]})
        redact(['aaaa'] * n, ['aaaa'], True)
    # KD-1: redacted keys that collide or stop being integer-like; escaped forms; text that holds a key's JSON escape.
    for ks in [['aaaa'], ['aaa'], ['12'], ['7', '12'], ['x'], ['<redacted>'], ['ab"cd\\ef'], ['tok\nen-1'], ['a\tb', '\x01\x01']]:
        for value in [{'xaaaa': 1, 'x<redacted>': 2, 'aaaa': 3, '<redacted>': 4}, {'12': 'a', '3': 'b', 'z': 'c', '7': 'd'},
                      {'a': 'ab"cd\\ef', 'b': json.dumps('ab"cd\\ef')[1:-1], 'tok\nen-1': 'tok\\nen-1'},
                      {'x': 'a\tb\x01\x01a\\tb\\u0001', 'y': ['xx', 'xxx', 'xéx']}, 'aaaaaaaaa', 12, '12', ['<redacted>']]:
            for rk in (True, False):
                redact(value, ks, rk)
    # Scalars and empty containers at the root; keys with no match; no keys.
    for root in [None, True, False, 0, -0.0, 1e21, '', 'sk-SECRET-0001', [], {}, [[]], {'': ''}]:
        mask(root)
        redact(root, ['sk-SECRET-0001'], True)
        redact(root, [], True)
    # KD-3: nesting at the pkgs/json limit (128) and past it.
    for levels in [126, 127, 128, 129, 130]:
        for array in (False, True):
            value = chain(levels - 1, {'aaaa': 1} if not array else ['aaaa'], array)
            mask(value)
            redact(value, ['aaaa'], True)
    base = len(cases)
    # LMAPWXWY-T1: every C0 character, quote, backslash, line separators and U+FEFF in values, keys (plain and secret
    # named), a registered key's own text and next to a registered key; empty text and empty key lists. A lone
    # surrogate is outside the domain (KD-4), so it stays host-side. All arguments are explicit: the random stream of
    # the cases below is unchanged.
    for c in [chr(i) for i in range(32)] + ['"', '\\', '\u2028', '\u2029', '\ufeff']:
        value = {'v' + c: c, c + 'token' + c: 'p', c: c + 'sk-SECRET-0001' + c, 'n': ['x' + c + 'y', {c: c}]}
        own = 'ab' + c + 'cd'
        for rk in (True, False):
            redact(value, ['sk-SECRET-0001'], rk)
            redact(value, [], rk)
            redact({own: own + ' sk-SECRET-0001' + c + 'sk-SECRET-0001', 'a': [own, c + own + c]}, [own, 'sk-SECRET-0001'], rk)
        redact(c, [c], True)
        redact(c, [], False)
        mask(value)
        mask({'auth' + c: 1, c + 'key': c, 'tab' + c + 'key': c, 'id': c})
    for root in ['', {'': ''}, [''], {'token': ''}]:
        mask(root)
        for rk in (True, False):
            redact(root, [], rk)
            redact(root, [''], rk)
    for leaf in ({}, []):
        for array in (False, True):
            for levels in (63, 64, 65):
                redact(chain(levels, leaf, array), [], True)
            for levels in (5, 6, 7):
                mask(chain(levels, leaf, array))
        for n in (49, 50, 51):
            mask([leaf] * n)
            mask({'a': [leaf] * n})
    fixed = len(cases)
    print(f'fixed cases: {base} earlier grids + {fixed - base} control / empty cases', flush=True)
    for _ in range(count):
        value = rvalue(rng.randrange(0, 7))
        if rng.random() < 0.6:
            redact(value)
        else:
            mask(value)
    return cases, fixed


def judge(work, args):
    pinned = oracle(work, args.lair_copy)
    cases, fixed = generate(args.seed, args.random)
    data = work / 'cases.json'
    data.write_text(json.dumps(cases), encoding='utf-8')
    result = command(['node', HERE / 'judge.mjs', pinned, data, '--count'])
    rows = result.stdout.splitlines()
    if len(rows) != len(cases):
        raise RuntimeError(f'Node produced {len(rows)} answers for {len(cases)} cases')
    counts = [line for line in result.stderr.splitlines() if line.startswith('kd1-differ')] or ['kd1-differ ?']
    print(f'Lair oracle: {fixed} fixed + {args.random} random cases, seed={args.seed}; {counts[-1]} '
          f'(KD-1 cases where JS and the spec disagree, KD-3 cases)', flush=True)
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


# Rows where root.pruv cannot take the hand's shape, each with its GAPS id. (pruv signature or None, hand or None).
LIB_ROWS = {
    'Node': 'LMAPPLAN162-G1 hand only: tape node (stand-in for pkgs/json)',
    'Reader': 'LMAPPLAN162-G1 hand only: tape reader state (stand-in for pkgs/json)',
    'read_tape': 'LMAPPLAN162-G1 hand only: tape reader (Pruv calls pkgs/parse::parse_json)',
    'body': 'LMAPPLAN162-G1 hand only: slices Node::raw (Pruv: subview of the tape span)',
    'quoted_ok': 'LMAPVX-G1 Pruv only: run-time char boundary check of a tape span',
    'token_ok': 'LMAPVX-G1 Pruv only: run-time char boundary check of a tape span',
    'members_end': 'LMAPPLAN162-G1 Pruv only: object walk over i64 tape ids (hand: Node::next)',
    'member_next': 'LMAPPLAN162-G1 Pruv only: object walk over i64 tape ids (hand: Node::next)',
    'elements_end': 'LMAPPLAN162-G1 Pruv only: array walk over i64 tape ids (hand: Node::next)',
    'element_next': 'LMAPPLAN162-G1 Pruv only: array walk over i64 tape ids (hand: Node::next)',
    'kind_of': 'LMAPPLAN162-G1 Pruv only: i64 tape code to the hand Kind',
}
# Same fn, params differ only by the tape handle (and `&mut String` out against `take out` -> String).
LIB_PARAMS = {
    'push_escaped': 'LMAPPLAN162-G1 builder passed as take / return (hand: &mut String)',
    'push_quoted': 'LMAPPLAN162-G1 builder passed as take / return (hand: &mut String)',
    'push_redacted': 'LMAPPLAN162-G1 builder passed as take / return (hand: &mut String)',
    'redact_node': 'LMAPPLAN162-G1 (text, doc, id: i64) for (tape, at: usize); builder take / return',
    'mask_node': 'LMAPPLAN162-G1 (text, doc, id: i64) for (tape, at: usize); builder take / return',
}


def signatures(path):
    """Every top-level struct / enum / fn in file order as (name, spelling); &str, &[u8] and [u8] are str; &[T] and &Vec<T> are
    Vec<T>. `pred fn` (proof only) and methods are indented or prefixed, so they are not listed."""
    text = re.sub(r'//[^\n]*', '', path.read_text(encoding='utf-8'))
    pat = re.compile(r'^(?:pub )?(?:(struct|enum) (\w+)(?:<[^>]*>)? \{(.*?)\}|fn (\w+)(?:<[^>]*>)?\((.*?)\)(?:\s*->\s*([^\n{!]+))?)', re.M | re.S)

    def ty(t):
        t = t.strip().replace("&'static str", 'str').replace('&[u8]', 'str').replace('&str', 'str')
        t = 'str' if t == '[u8]' else t
        t = re.sub(r'^&(Option|Vec)<', r'\1<', t)
        return re.sub(r'^&?\[(\w+)\]$', r'Vec<\1>', t)
    out = []
    for m in pat.finditer(text):
        kind, name, body, fn, params, ret = m.groups()
        if kind:
            items = [re.sub(r'^pub ', '', x.strip()) for x in body.split(',') if x.strip()]
            out.append((name, f'{kind} {name} {{{", ".join(items)}}}'))
            continue
        ps = []
        for q in filter(None, (x.strip() for x in params.split(','))):
            n, t = q.split(':', 1)
            n = re.sub(r'0$', '', re.sub(r'^(take|mut) ', '', n.strip()))
            ps.append(f'{n}: {ty(t)}')
        out.append((fn, f'fn {fn}({", ".join(ps)}) -> {ty(ret or "()")}'))
    return out


def check_structure():
    pv = signatures(HERE / 'root.pruv')
    hd = signatures(HERE / 'hand/jsonredact.rs')
    a = [row for row in pv if row[0] not in LIB_ROWS]
    b = [row for row in hd if row[0] not in LIB_ROWS]
    diff = []
    if [n for n, _ in a] != [n for n, _ in b]:
        diff.append(('order or names', [n for n, _ in a], [n for n, _ in b]))
    else:
        diff = [(x, y) for (n, x), (_, y) in zip(a, b) if x != y and n not in LIB_PARAMS]
    used = {n for n, _ in pv + hd if n in LIB_ROWS}
    used |= {n for (n, x), (_, y) in zip(a, b) if x != y and n in LIB_PARAMS}
    print(f'structure: {len(pv)} items in root.pruv, {len(hd)} in hand, {len(a)} shared; '
          f'{len(used)} lib-boundary rows, {len(diff)} unexplained differences', flush=True)
    for name, why in [*LIB_ROWS.items(), *LIB_PARAMS.items()]:
        if name in used:
            print(f'  lib boundary {name}: {why}')
    for row in diff[:8]:
        print(f'  DIFFER {row}')
    return bool(diff) or len(used) != len(LIB_ROWS) + len(LIB_PARAMS)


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
    ('redact_depth', 'root', 'if depth > 64 {', 'if depth > 63 {'),
    ('mask_depth', 'root', 'if depth > 6 {', 'if depth > 5 {'),
    ('mask_items', 'root', 'while j < stop && items < 50', 'while j < stop && items < 49'),
    ('redact_keys_off', 'root', '        if redact_keys {\n', '        if !redact_keys {\n'),
    ('array_comma', 'root', '        if j > id + 1 { if len(out) + 1 <= 1099511627776 { out = string_push_str(move out, ","); } }\n        let next: i64 = element_next(doc, id, j, stop);\n        out = redact_node(',
     '        let next: i64 = element_next(doc, id, j, stop);\n        out = redact_node('),
    ('string_kind', 'root', '    Kind::Text => {', '    Kind::Number => {'),
    ('decode_skip', 'root', '  if has_escape(body) {\n    let dec: String = decode(body);\n    let red',
     '  if false && has_escape(body) {\n    let dec: String = decode(body);\n    let red'),
    ('secret_raw', 'root', '  if has_escape(body) {\n    let dec: String = decode(body);\n    return secret_key(dec);',
     '  if false && has_escape(body) {\n    let dec: String = decode(body);\n    return secret_key(dec);'),
    ('decode_tab', 'root', 'else if e == 116 { c = 9; }', 'else if e == 116 { c = 116; }'),
    ('decode_u', 'root', '      k = k + 6;\n      if cp >= 55296', '      k = k + 5;\n      if cp >= 55296'),
    ('secret_mark', 'root', '"\\"***\\""); }', '"\\"**\\""); }'),
    ('look_behind', 'root', '(fold_at(b, at - 3, "tab") || fold_at(b, at - 3, "set"))', 'fold_at(b, at - 3, "tab")'),
    ('word_auth', 'root', '|| fold_at(b, at, "auth")', '|| fold_at(b, at, "autH")'),
    ('escape_quote', 'root', 'if c < 32 || c == 34 || c == 92 {', 'if c < 32 || c == 92 {'),
    ('escaped_forms', 'root', 'let all: Vec<Run> = runs_of(text, escaped, move runs);', 'let all: Vec<Run> = move runs;'),
    ('merge_touch', 'root', 'if open && start <= hi {', 'if open && start < hi {'),
    ('kind_key_text', 'root', 'if code == 7 { return Kind::Key; }', 'if code == 7 { return Kind::Text; }'),
    ('hex_bad_digit', 'root', 'None => { return None; }\n      Some(d) => { v = v * 16 + d; }',
     'None => { return Some(0); }\n      Some(d) => { v = v * 16 + d; }'),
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
    with TemporaryDirectory(dir=HERE, prefix='.jsonredact-') as directory:
        work = Path(directory)
        os.environ['TMPDIR'] = directory
        judged = judge(work, args) if run_cases or run_mutants else None
        executables = {}
        failed = check_structure()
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
