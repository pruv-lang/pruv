"""LMAP-BL / LMAP-ZV runner: generated cases (boundaries + random + fixed) judged by Node on the Lair source at dc75b4738, hand Rust and
Pruv compared on rs/rust and rs/llvm; mutants of root.pruv; a structure check; perf cells (M / L) against hand. One
harness serves both back ends.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR] [--no-verify]
          [--mutants a:b]"""
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, json, os, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / 'tests'))
import llvm_lto  # noqa: E402
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = 'dc75b4738'
SRC = 'src/backend/mcp-import-sources.ts'
CALLEE = 'src/backend/provider-accounts.ts'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=6000)
ap.add_argument('--rounds', type=int, default=7)
ap.add_argument('--sizes', default='M,L', help='perf cells, a comma list of M / L')
ap.add_argument('--lair-copy', help=f'a folder holding {SRC} and {CALLEE} at LAIR_COMMIT (lanes without the Lair repo)')
ap.add_argument('--mutants', help='a slice a:b of MUTANTS')
ap.add_argument('--no-verify', action='store_true', help='pass --no-verify to pruvc')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/mcpimport.rs'

# The judged lines at LAIR_COMMIT: (first line, last line, sha256 prefix of the lines joined by '\n' plus a final
# '\n'). Each range is asserted by number and hash, so a different file cannot pass.
RANGES = [
    (118, 143, 'e7a9f1207dab2a9b'),  # parseJsonc
    (145, 166, '08e1ae80e39d13a2'),  # removeTrailingCommas
    (230, 233, '677d958ad7952b5f'),  # samePathText
    (292, 292, '1be2639a4520c3f8'),  # McpVariableKind
    (294, 305, 'a342fa214eb7cc25'),  # findVariables
    (326, 326, 'b1128670c9bfcb6b'),  # SECRET_FLAG
    (359, 362, 'fd25957b94e30002'),  # commandKinds
    (456, 468, '14f8d4e1d539545c'),  # secretLooking
]
# The callee's lines (the lines bench/l3/keyredact judges at dc75b4738)
CALLEE_RANGES = [
    (27, 27, '4bca5ed072db02f7'),    # REDACTED
    (171, 186, 'a47ce6df4592547d'),  # everKeys .. addRedacted
    (248, 340, 'bf3c25a568c697c7'),  # redactProviderKeys .. failureTable
]
# Glue: SRC's import of redactProviderKeys as a relative .ts import and the module-private names exported; for the
# callee, tablesOf (the Lair one caches {fail, reversed, reversedFail} per form; only `.fail` is read here, the same
# table) and a setter for the module sets.
GLUE = ("import { redactProviderKeys } from './provider-accounts.ts';\n"
        'export { removeTrailingCommas, samePathText, SECRET_FLAG, commandKinds, secretLooking };')
CALLEE_GLUE = '''const tablesOf = (form: string) => ({ fail: failureTable(form) });
export function setKeys(keys: string[], escaped: string[]): void {
  everKeys.clear(); everKeysEscaped.clear();
  for (const k of keys) everKeys.add(k);
  for (const e of escaped) everKeysEscaped.add(e);
}'''
# spec.ts = lair.ts with the port's rule. KD-1: `\s` is ASCII white space (removeTrailingCommas, the `$NAME` regex).
# KD-2: samePathText folds A-Z only.
SPEC_EDITS = [
    ('/\\s/.test(text[next]!)', '/[\\t\\n\\v\\f\\r ]/.test(text[next]!)'),
    ('/(?:^|[\\s/:=])\\$', '/(?:^|[\\t\\n\\v\\f\\r /:=])\\$'),
    ('a.toLowerCase() === b.toLowerCase()',
     'a.replace(/[A-Z]/g, x => x.toLowerCase()) === b.replace(/[A-Z]/g, x => x.toLowerCase())'),
]


def source_text(path):
    if args.lair_copy:
        return (Path(args.lair_copy) / path).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{path}'], capture_output=True, text=True,
                          check=True).stdout


def pick(path, ranges):
    lines = source_text(path).split('\n')
    parts, count = [], 0
    for a, b, h in ranges:
        w = '\n'.join(lines[a - 1:b])
        assert hashlib.sha256((w + '\n').encode()).hexdigest()[:16] == h, (path, a, b)
        parts.append(w)
        count += b - a + 1
    print(f'source: {count} lines in {len(ranges)} ranges of {path} match {LAIR_COMMIT} (number, hash)')
    return '\n'.join(parts)


def lair_copy():
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    (dst / 'provider-accounts.ts').write_text(pick(CALLEE, CALLEE_RANGES) + '\n' + CALLEE_GLUE + '\n')
    s = pick(SRC, RANGES) + '\n' + GLUE + '\n'
    (dst / 'lair.ts').write_text(s)
    for old, new in SPEC_EDITS:
        assert s.count(old) == 1, old
        s = s.replace(old, new)
    (dst / 'spec.ts').write_text(s)
    return dst


# ---------------------------------------------------------------- cases
def hx(s):
    return s.encode('utf-8').hex() or '-'


def lst(v):
    return ','.join('k' + s.encode('utf-8').hex() for s in v) if v else '-'


BOM = '\ufeff'
UNI_WS = ['\u00a0', '\u2028', '\u3000', '\ufeff', '\u0085', '\u1680']


def gen_cases():
    r = random.Random(args.seed)
    cases = []
    # parseJsonc / removeTrailingCommas: BOM, comments in and out of strings, unclosed block / string / escape at the
    # end, comment ends at the end, trailing commas before } ] with ASCII and Unicode white space (KD-1), multi-byte
    jfix = ['', '{}', BOM, BOM + '{}', BOM + BOM + '{}', 'a' + BOM, '//', '//x', '/*', '/**', '/**/', '/*/', '/* */x',
            '/* a', 'a/*b*/c', 'a//b\nc', 'a//b\r\nc', '"//"', '"/*"', '"a\\"//"', '"\\\\"//x', '"unclosed', '"a\\',
            '"\\', '{"a":1,}', '{"a":[1,2,],}', '[1,\n]', '[1, // c\n]', '[1,/* c */]', '[1 ,  ]', ',', ',}', ',]',
            ', }', ',\t\n\v\f\r]', ',x}', '",}"', '"a,]"', '{"é":"😀",}', '{"\\é":1}', '"\\😀",]', '/* 😀 */1',
            '// 한글\n{"a":1}', '{"a":/*x*/1/*y*/,}', '/**//**/', '*/', '/ /', 'a/', '"a"/', '"\\"",]', '"a"//"\n,}',
            ',//x\n}', ',/*x*/}', '/*"*/"/*"', '"\\\\\\""//']
    jfix += [',' + u + '}' for u in UNI_WS] + [',' + u + ']' for u in UNI_WS] + ['[1,' + u + ']' for u in UNI_WS]
    for t in jfix:
        cases.append(f'J {hx(t)}')
        cases.append(f'C {hx(t)}')
    jalpha = ['"', '\\', '/', '/', '*', '\n', ',', ',', ' ', '}', ']', '{', 'a', '1', ':', 'é', '😀', '\t', '\r',
              '\u00a0', '\u2028', '한']
    # variables: each form, unclosed, nested, `{env:` / `{file:` / `{envx:`, `$NAME` after each lead byte, `%NAME%`,
    # the brief's `%E2%80%` / `%A%` / `%AB%C%`, Unicode spaces before `$` (KD-1)
    vfix = ['', '$', '${', '${}', '${x}', '${input:a}', '${file:a}', '${env:a}', '${input:}', '${inputx}', '${ input:a}',
            '${a', 'a}${b}', '${${x}}', '${a}${b}', '${a}}', '{env:A}', '{file:A}', '{env:}', '{envx:A}', '{env:A',
            '{file:a}{env:b}', '{{env:a}}', '${{env:a}}', '{env:${x}}', '$a', 'x$a', ' $a', '/$a', ':$a', '=$a',
            '\t$a', '\n$a', '$1', '$_', '$$a', 'a=$B', '%A%', '%a_1%', '%E2%80%', '%AB%C%', '%E2%', '%%', '%1%',
            '%_%', '%Ab%', '%AG%', '%ab%cd%', 'a%E2%80%b%PATH%', '%E2%80%A%', '% A%', '%A', '%A %', '${x} $A %B%',
            'path/${workspaceFolder}/x', '{file:~/.k} %APPDATA%', '${input:a}{file:b}${c}', '😀${x}', '${😀}', '$é',
            'é$a', '%é%', '}${a}', '${a}{env:b', '{env:a${b}', '${input:a}}{file:x}', '%AB%', '%Ab%x%', '%FF%A%', '${file}', '${filex:a}', '${input}', '${inputs:a}']
    vfix += [u + '$a' for u in UNI_WS]
    for t in vfix:
        cases.append(f'V {hx(t)}')
        cases.append(f'K {hx(t)}')
    valpha = ['$', '{', '}', '%', 'A', 'a', '_', '1', 'E', '2', ':', '/', '=', ' ', 'input:', 'file:', 'env:',
              '\u00a0', 'é', '\n', 'F', '8']
    # paths: case folds per platform, multi-byte cased letters (KD-2), different lengths
    pfix = [('', ''), ('a', 'A'), ('A', 'a'), ('a', 'b'), ('ab', 'a'), ('/Users/X', '/users/x'), ('C:\\A', 'c:\\a'),
            ('é', 'É'), ('İ', 'i̇'), ('İ', 'i'), ('K', 'k'), ('K', 'K'), ('ß', 'SS'), ('Σ', 'σ'), ('ſ', 's'),
            ('@', '`'), ('[', '{'), ('Z', 'z'), ('z', 'Z'), ('😀', '😀'), ('a😀', 'A😀'), ('Ǆ', 'ǆ'), ('Ａ', 'ａ')]
    for x, y in pfix:
        for k in range(3):
            cases.append(f'P {k} {hx(x)} {hx(y)}')
    palpha = ['a', 'A', 'z', 'Z', '/', '.', 'é', 'É', 'İ', 'i', 'K', 'k', '@', '[', '`', '{', '😀']
    # SECRET_FLAG: the anchors, one / two / three dashes, each keyword in each case, api-key / apikey / api--key,
    # bytes outside the class, the non-ASCII letters /i does not fold to ASCII (ſ, K)
    ffix = ['', '-', '--', '---', 'token', '-token', '--token', '---token', '-TOKEN', '--Api-Key', '--apikey',
            '--api--key', '--apiKey', '--api_key', '-password', '-passwd', '-passwrd', '--secret', '--my-secret-file',
            '--client-secret2', '--tokens', '-tok-en', '--token=', '--token ', ' --token', '--to ken', '--tokén',
            '--ſecret', '--toKen', '--token\n', 'x--token', '-9token9', '--secret.', '--sec', '-s', '--a-p-i-key',
            '-api-key-', '--PASSWORD', '--pass-word', '-secret', '--Secret', '--sEcReT', '-apikey']
    for t in ffix:
        cases.append(f'F {hx(t)}')
    falpha = ['-', '-', 'token', 'TOKEN', 'api', 'key', '-key', 'Api', 'secret', 'pass', 'word', 'wd', 'x', '9', '_',
              'é', '=', 'ſ', 'K', ' ']
    # secretLooking: a key anywhere (also inside a flag value), escaped forms only, flags with / without `=`, a value
    # after the flag or none (the last arg), `=` first, empty values, empty args
    sfix = [
        ([], [], []), ([], [], ['--token']), ([], [], ['--token', 'v']), ([], [], ['--token=']), ([], [], ['--token=v']),
        ([], [], ['=v']), ([], [], ['--token=v=w']), ([], [], ['--x=--token']), ([], [], ['-y', '--api-key', 'k']),
        ([], [], ['--api-key']), ([], [], ['']), ([], [], ['', '']), ([], [], ['--password', '']),
        (['secretkey1'], [], ['run', 'secretkey1']), (['secretkey1'], [], ['--x=secretkey1']),
        (['secretkey1'], [], ['secretkey']), (['a"bcdefgh'], ['a\\"bcdefgh'], ['x a\\"bcdefgh']),
        ([], ['a\\"bcdefgh'], ['a\\"bcdefgh']), (['secretkey1'], [], ['--name', 'server']), (['키키키키'], [], ['키키키키']),
        ([], [], ['--Token', 'x']), ([], [], ['-token', 'x']), ([], [], ['token', 'x']), ([], [], ['--tok', 'x']),
        ([], [], ['--token', '--token']), ([], [], ['x', '--secret=a']), ([], [], ['--secret==']),
    ]
    for k, e, a in sfix:
        cases.append(f'S {lst(k)} {lst(e)} {lst(a)}')
    sargs = ['--token', '--api-key=', '--api-key=v', '--name', 'value', 'secretkey1', '--x=secretkey1', '=', '=v',
             '', '-p', '--password', 'pass=word', '--secret=x=y', '--port', '8080', 'a"bcdefgh', 'a\\"bcdefgh']
    for i in range(args.random):
        k = i % 6
        if k == 0:
            t = ''.join(r.choice(jalpha) for _ in range(r.randint(0, 40)))
            if r.random() < 0.1:
                t = BOM + t
            cases.append(f'J {hx(t)}')
            cases.append(f'C {hx(t)}')
        elif k == 1:
            t = ''.join(r.choice(valpha) for _ in range(r.randint(0, 24)))
            cases.append(f'V {hx(t)}')
            cases.append(f'K {hx(t)}')
        elif k == 2:
            x = ''.join(r.choice(palpha) for _ in range(r.randint(0, 6)))
            y = ''.join(ch.swapcase() if ch.isascii() and r.random() < 0.5 else ch for ch in x)
            if r.random() < 0.3:
                y = ''.join(r.choice(palpha) for _ in range(r.randint(0, 6)))
            cases.append(f'P {r.randrange(3)} {hx(x)} {hx(y)}')
        elif k == 3:
            t = ''.join(r.choice(falpha) for _ in range(r.randint(0, 6)))
            cases.append(f'F {hx(t)}')
        else:
            a = [r.choice(sargs) for _ in range(r.randint(0, 4))]
            keys = r.choice([[], [], ['secretkey1'], ['a"bcdefgh'], ['secretkey1', 'word=x']])
            esc = ['a\\"bcdefgh'] if 'a"bcdefgh' in keys and r.random() < 0.7 else []
            cases.append(f'S {lst(keys)} {lst(esc)} {lst(a)}')
    fixed_cases(cases)
    return cases


# GAPS LMAPWXWY-T1: inputs random generators rarely make: every C0 control character and the JSON / Unicode edge
# characters in every text input, empty texts and lists. A lone surrogate cannot reach a `str` entry (host side).
FIXED_COUNT = 0


def fixed_cases(cases):
    global FIXED_COUNT
    start = len(cases)
    for ch in [chr(k) for k in range(32)] + ['"', '\\', '\u2028', '\u2029', '\ufeff']:
        # inside a JSONC string, outside it, and after a `\`
        for t in ['{"a' + ch + 'b":1,}', '[1,' + ch + ']' + ch + '//x', '{"a\\' + ch + '":1,}', ch, '/*' + ch + '*/,' + ch + '}']:
            cases += [f'J {hx(t)}', f'C {hx(t)}']
        for t in [ch + '$NAME', 'a' + ch + '$NAME', '${' + ch + '}', '%A' + ch + '%', '{env:' + ch + '}', ch]:
            cases += [f'V {hx(t)}', f'K {hx(t)}']
        for k in range(3):
            cases.append(f'P {k} {hx("A" + ch)} {hx("a" + ch)}')
        cases += [f'F {hx("--token" + ch)}', f'F {hx(ch + "--token")}', f'F {hx(ch)}']
        key = 'secretkey1'
        cases += [
            f'S {lst([key])} - {lst([ch + key + ch])}', f'S {lst([key + ch])} - {lst(["x" + key + ch])}',
            f'S - {lst([ch + key])} {lst([ch + key])}', f'S - - {lst(["--token" + ch, "v"])}',
            f'S - - {lst(["--token=" + ch])}', f'S - - {lst([ch])}',
        ]
    for t in ['', BOM, '/*', 'a/*', '"a"/*']:
        cases += [f'J {hx(t)}', f'C {hx(t)}']
    for t in ['', '%E2%80%', '%A%', '%AB%C%']:
        cases += [f'V {hx(t)}', f'K {hx(t)}']
    cases += ['P 0 - -', 'F -', f'F {hx("-")}', f'F {hx("--")}', 'S - - -', 'S k k -', 'S k k k',
              f'S {lst(["secretkey1"])} - {lst(["secretkey1"])}', f'S - - {lst(["-"])}', f'S - - {lst(["--"])}',
              f'S - - {lst(["-", "v"])}', f'S - - {lst(["--", "v"])}']
    FIXED_COUNT = len(cases) - start


def manifest(root):
    root = Path(root)
    if root == ROOT:
        return MANIFEST
    m = root.parent / 'pruv.json'
    m.write_text(json.dumps({**json.loads(MANIFEST.read_text()), 'root': root.name}))
    return m


def build(backend, tag, root=None):
    root = root or ROOT
    out = WORK / tag
    out.mkdir(exist_ok=True)
    flags = ['--manifest', str(manifest(root))] + (['--no-verify'] if args.no_verify else [])
    sol = g.compile_pruv('rs', str(root), str(out), backend, flags)
    if sol['rc']:
        return None, sol['errors'] or sol['stderr']
    extra = []
    if sol['ll']:
        extra, err = llvm_lto.host_objects(g.RUSTC, g.CLANG, sol['ll'], REPO / 'pruvc/runtime.c', str(out), 'gen')
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs']).replace('@HAND@', str(HAND)))
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-3000:])
    return exe, None


def judged_cases():
    cases = gen_cases()
    (WORK / 'cases.json').write_text(json.dumps({'cases': cases}))
    lair = lair_copy()
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.json')], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    expect = p.stdout.split('\n')[:-1]
    assert len(expect) == len(cases), (len(expect), len(cases))
    print(f'{len(cases)} cases, {FIXED_COUNT} fixed')
    (WORK / 'cases.txt').write_text('\n'.join(cases) + '\n')
    return cases, expect


def compare(exe, cases, expect, lanes=('hand', 'pruv')):
    try:
        p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=300)
    except subprocess.TimeoutExpired:
        return None, 'timeout 300 s'
    if p.returncode:
        return None, p.stderr[-500:]
    got = p.stdout.split('\n')[:-1]
    assert len(got) == len(cases)
    diffs, kd = [], []
    for cs, e, line in zip(cases, expect, got):
        h, s = line.split('\t')
        ts, want, tag = e.split('\t')
        if tag != '-':
            kd.append(f'{tag}:{cs[0]}')
        res = {'hand': h, 'pruv': s}
        for lane in lanes:
            if res[lane] != want:
                diffs.append((lane, cs[:200], want[:200], res[lane][:200]))
    return (diffs, kd), None


def run_cases(cases, expect):
    failed = False
    per = {}
    for cs in cases:
        per[cs[0]] = per.get(cs[0], 0) + 1
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        res, err = compare(exe, cases, expect)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        diffs, kd = res
        by, kinds = {}, {}
        for lane, cs, _, _ in diffs:
            by[f'{lane}:{cs[0]}'] = by.get(f'{lane}:{cs[0]}', 0) + 1
        for k in kd:
            kinds[k] = kinds.get(k, 0) + 1
        print(f'rs/{backend}: {len(cases)} cases {per}, {len(diffs)} unexplained differences {by}; KD judged by spec: '
              f'{len(kd)} {kinds}')
        for d in diffs[:6]:
            print('  DIFF', d)
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits of root.pruv)
MUTANTS = [
    ('bom_len', '    index = 3;\n', '    index = 2;\n'),
    ('str_escape', '    if b[end] == 92 {\n      end = end + 2;', '    if b[end] == 92 {\n      end = end + 1;'),
    ('line_lf', '  while end < len(t) && b[end] != 10', '  while end < len(t) && b[end] != 13'),
    ('line_keep', '      out = push_span(move out, text, from, index);\n      index = line_end',
     '      out = push_span(move out, text, from, index + 2);\n      index = line_end'),
    ('block_from', 'block_end(text, index + 2)', 'block_end(text, index + 1)'),
    ('block_unclosed', 'None => { return None; }', 'None => { return Some(string_new()); }'),
    ('block_space', 'out = string_push_str(move out, " ");', 'out = string_push_str(move out, "\\n");'),
    ('block_skip', 'index = end + 2;', 'index = end + 1;'),
    ('ws_vt', '  return b == 32 || (b >= 9 && b <= 13);\n}', '  return b == 32 || (b >= 9 && b <= 12);\n}'),
    ('comma_bracket', '(t[next] == 125 || t[next] == 93)', '(t[next] == 125)'),
    ('comma_keep', '        from = index + 1;\n', '        from = index;\n'),
    ('path_win', 'platform == Platform::Darwin || platform == Platform::Win32;', 'platform == Platform::Darwin;'),
    ('path_len', '  if len(a) != len(b) {\n    return false;', '  if false {\n    return false;'),
    ('vars_input', '  if starts_at(t, a, "input:") {', '  if starts_at(t, a, "input") {'),
    ('vars_file', '  if starts_at(t, a, "file:") {', '  if starts_at(t, a, "file") {'),
    ('vars_env', 'starts_at(text, p + 1, "env:")', 'starts_at(text, p + 1, "env")'),
    ('vars_file_kind', 'if t[p + 1] == 102 {', 'if t[p + 1] == 101 {'),
    ('vars_resume', 'p = close + 1;', 'p = p + 1;'),
    ('dollar_eq', ' || w == 58 || w == 61 {', ' || w == 58 {'),
    ('percent_encoded', ' && b[i + 3] == 37;', ' && b[i + 3] == 38;'),
    ('percent_hex2', 'is_hex(first) && is_hex(second)', 'is_hex(first)'),
    ('percent_close', 'if j < len(t) && b[j] == 37 {', 'if j < len(t) {'),
    ('flag_dash', '    if !((c >= 97 && c <= 122) || (c >= 48 && c <= 57) || c == 45) {',
     '    if !((c >= 97 && c <= 122) || (c >= 48 && c <= 57)) {'),
    ('flag_apikey', 'fold_at(flag, k, "apikey") || ', ''),
    ('flag_passwd', '      || fold_at(flag, k, "passwd") || ', '      || '),
    ('cmd_map', 'out = vec_push::<ReconnectKind>(move out, ReconnectKind::FileRef);',
     'out = vec_push::<ReconnectKind>(move out, ReconnectKind::CommandVariable);'),
    ('sec_redact', 'if !string_eq(red, arg) {', 'if false {'),
    ('sec_value', 'len(arg) > e + 1 {', 'len(arg) > e {'),
    ('sec_next', 'if has_next {', 'if true {'),
    ('sec_cut', 'flagged = secret_flag(subview(arg, 0, i64(e)));', 'if len(arg) <= MAX_TEXT { flagged = secret_flag(arg); }'),
    ('sec_has_next', 'index + 1 < len(args), keys', 'index < len(args), keys'),
    ('unclosed_some', 'None => { return None; }', 'None => { return Some(move out); }'),
    ('cmd_var_input', 'move out, ReconnectKind::CommandVariable)', 'move out, ReconnectKind::Input)'),
]


def run_mutants(cases, expect):
    mdir = WORK / 'mutants'
    mdir.mkdir(exist_ok=True)
    results = []
    src = ROOT.read_text()
    a, b = (int(x) if x else None for x in (args.mutants or ':').split(':'))
    for name, old, new in MUTANTS[a:b]:
        assert src.count(old) == 1, name
        d = mdir / name
        d.mkdir(exist_ok=True)
        (d / 'root.pruv').write_text(src.replace(old, new))
        exe, err = build('rust', f'mut_{name}', d / 'root.pruv')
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
        print(f'\nrs/{backend} perf (median ns over {args.rounds} rounds; ratio = Pruv / hand; allocs per round)')
        for (lane, n), j in sorted(rows.items(), key=lambda kv: (kv[0][1], kv[0][0])):
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                print(f"  {lane[:-5]:<7} {n} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']}"
                      f" peak {j['peak_bytes']}/{h['peak_bytes']}"
                      f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}")


def signatures(path):
    """every struct / enum / fn in file order, with fields, variants, params and result in one common spelling
    (&str and &[u8] are str; &[T] is Vec<T>; `take x0` / `mut x` is x; `inout x: T` is x: &mut T)"""
    text = re.sub(r'//[^\n]*', '', path.read_text())
    out = []
    pat = re.compile(r'^(?:pub )?(?:(struct|enum) (\w+) \{(.*?)\}|fn (\w+)\((.*?)\)(?:\s*->\s*([^\n{!]+))?)', re.M | re.S)

    def ty(t):
        t = t.strip().replace("&'static str", 'str').replace('&[u8]', 'str').replace('&str', 'str')
        t = t.replace('ref [u8]', 'str')
        return re.sub(r'&\[(\w+)\]', r'Vec<\1>', t)
    for m in pat.finditer(text):
        kind, name, body, fn, params, ret = m.groups()
        if kind:
            items = [re.sub(r'^pub ', '', x.strip()) for x in body.split(',') if x.strip()]
            out.append(f'{kind} {name} {{{", ".join(items)}}}')
            continue
        ps = []
        for p in filter(None, (x.strip() for x in params.split(','))):
            n, t = p.split(':', 1)
            mutref = n.startswith('inout ') or t.strip().startswith('&mut ')
            n = re.sub(r'^(take|mut|inout) ', '', n.strip())
            n = re.sub(r'0$', '', n)
            t = ty(t.replace('&mut ', ''))
            ps.append(f'{n}: {"&mut " if mutref else ""}{t}')
        out.append(f'fn {fn}({", ".join(ps)}) -> {ty(ret or "()")}')
    return out


def check_structure():
    pv, hd = signatures(ROOT), signatures(HAND)
    diff = [(a, b) for a, b in zip(pv, hd) if a != b]
    fns = sum(x.startswith('fn ') for x in pv)
    print(f'structure: {len(pv)} items ({fns} fns, {len(pv) - fns} types) in root.pruv, {len(hd)} in hand, '
          + ('same signatures in the same order' if pv == hd else f'DIFFER {diff[:4]}'))
    return pv != hd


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
