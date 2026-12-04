"""LMAP-BL runner: generated cases (boundaries + random) judged by Node on the Lair source at a82308fe, hand Rust and
Pruv compared on rs/rust and rs/llvm; mutants of root.pruv; a structure check; perf cells (M / L) against hand. The
entries take `str` and `Vec<String>` and return String / Vec<i64> / bool, so every case runs on both back ends.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR] [--no-verify]
          [--mutants a:b]"""
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, json, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path('/Users/spica4345/Projects/lair')
LAIR_COMMIT = 'a82308fe'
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

# The judged lines at LAIR_COMMIT: (first line, last line, sha256 prefix of the lines joined by '\n' plus a final '\n',
# the first line's text). Each range is asserted by number, first line and hash, so a different file cannot pass.
RANGES = [
    (117, 142, 'e7a9f1207dab2a9b', '/** 문자열 안을 지키며 줄 주석, 블록 주석, 끝 쉼표를 지우고 JSON.parse 한다. 앞 BOM 은 뗀다. */'),  # parseJsonc
    (144, 165, '08e1ae80e39d13a2', 'function removeTrailingCommas(text: string): string {'),
    (229, 232, '677d958ad7952b5f', '/** 대소문자를 가리지 않는 플랫폼이면 대소문자 없이 같은 글인가 */'),  # samePathText
    (291, 291, '1be2639a4520c3f8', "export type McpVariableKind = 'input' | 'file-ref' | 'variable';"),
    (293, 304, 'a342fa214eb7cc25', '/** 값 안의 변수 종류들. `${...}`, `{env:X}`, `{file:X}`, 앞이 줄 시작·공백·/·:·= 인 `$NAME`, 어디든 `%NAME%`. */'),  # findVariables
    (324, 324, 'b1128670c9bfcb6b', 'const SECRET_FLAG = /^--?(?:[a-z0-9-]*(?:token|api-?key|password|passwd|secret)[a-z0-9-]*)$/i;'),
    (357, 360, 'fd25957b94e30002', '/** 칸(command·args·cwd) 안의 변수는 command-variable, input·file-ref 는 그대로 구분한다. */'),  # commandKinds
    (454, 466, '14f8d4e1d539545c', 'function secretLooking(args: string[]): boolean {'),
]
# The callee's lines (the lines bench/l3/keyredact judges at 5a1b2e62; unchanged at a82308fe, same hashes)
CALLEE_RANGES = [
    (27, 27, '4bca5ed072db02f7', "export const REDACTED = '<redacted>';"),
    (171, 186, 'a47ce6df4592547d', '/** 이 프로세스가 한 번이라도 받은 키(8자 이상). 바뀌거나 지워져도 앱이 끝날 때까지 가린다. 디스크에 쓰지 않는다. */'),  # everKeys .. addRedacted
    (238, 330, 'bf3c25a568c697c7', '/** 메모리에 든 연결 계정 키(8자 이상)를 글자 그대로 "<redacted>"로 바꾼다. 패턴 가림보다 앞에 건다(논쟁 1). */'),  # redactProviderKeys .. failureTable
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
    for a, b, h, first in ranges:
        w = '\n'.join(lines[a - 1:b])
        assert lines[a - 1] == first, (path, a, lines[a - 1][:60])
        assert hashlib.sha256((w + '\n').encode()).hexdigest()[:16] == h, (path, a, b)
        parts.append(w)
        count += b - a + 1
    print(f'source: {count} lines in {len(ranges)} ranges of {path} match {LAIR_COMMIT} (number, first line, hash)')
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
    return cases


GLUE_LLVM = ('impl Text for sol::pruv_owned::PruvOwned<u8> { fn text(&self) -> &[u8] { self.as_slice() } }\n'
             'impl Ints for sol::pruv_owned::PruvOwned<i64> { fn ints(&self) -> &[i64] { self.as_slice() } }')
GLUE_RUST = ''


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
        extra, err = g.build_llvm_objects(sol['ll'], 'mcpimport', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs']).replace('@HAND@', str(HAND))
                       .replace('@OUTIMPL@', GLUE_LLVM if sol['ll'] else GLUE_RUST))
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
    ('str_escape', '    if t[end] == 92 {\n      end = end + 2;', '    if t[end] == 92 {\n      end = end + 1;'),
    ('line_lf', '  while end < len(t) && t[end] != 10', '  while end < len(t) && t[end] != 13'),
    ('line_keep', '      out = push_span(move out, text, from, index);\n      index = line_end',
     '      out = push_span(move out, text, from, index + 2);\n      index = line_end'),
    ('block_from', 'block_end(text, index + 2)', 'block_end(text, index + 1)'),
    ('block_unclosed', 'return Stripped { ok: false, text: string_new() };', 'return Stripped { ok: true, text: string_new() };'),
    ('block_space', '        out = string_push_str(move out, " ");', '        out = string_push_str(move out, "\\n");'),
    ('block_skip', '      index = end + 2;', '      index = end + 1;'),
    ('ws_vt', '  return b == 32 || (b >= 9 && b <= 13);\n}', '  return b == 32 || (b >= 9 && b <= 12);\n}'),
    ('comma_bracket', '(text[next] == 125 || text[next] == 93)', '(text[next] == 125)'),
    ('comma_keep', '        from = index + 1;\n', '        from = index;\n'),
    ('path_win', '  let fold: bool = platform == 1 || platform == 2;', '  let fold: bool = platform == 1;'),
    ('path_len', '  if len(a) != len(b) {\n    return false;', '  if false {\n    return false;'),
    ('vars_input', '  if starts_at(t, a, "input:") {', '  if starts_at(t, a, "input") {'),
    ('vars_file', '  if starts_at(t, a, "file:") {', '  if starts_at(t, a, "file") {'),
    ('vars_env', 'starts_at(text, p + 1, "env:")', 'starts_at(text, p + 1, "env")'),
    ('vars_file_kind', '        if text[p + 1] == 102 {', '        if text[p + 1] == 101 {'),
    ('vars_resume', '      p = close + 1;', '      p = p + 1;'),
    ('dollar_eq', ' || t[i - 1] == 58 || t[i - 1] == 61 {', ' || t[i - 1] == 58 {'),
    ('percent_encoded', ' && t[i + 3] == 37;', ' && t[i + 3] == 38;'),
    ('percent_hex2', 'is_hex(t[i + 1]) && is_hex(t[i + 2])', 'is_hex(t[i + 1])'),
    ('percent_close', '        if j < len(t) && t[j] == 37 {', '        if j < len(t) {'),
    ('flag_dash', '    if !((c >= 97 && c <= 122) || (c >= 48 && c <= 57) || c == 45) {',
     '    if !((c >= 97 && c <= 122) || (c >= 48 && c <= 57)) {'),
    ('flag_apikey', 'fold_at(flag, k, "apikey") || ', ''),
    ('flag_passwd', '      || fold_at(flag, k, "passwd") || ', '      || '),
    ('cmd_map', '    if vec_get::<i64>(kinds, k) == 2 {', '    if vec_get::<i64>(kinds, k) == 1 {'),
    ('sec_redact', '    if !string_eq(red, arg) {', '    if false {'),
    ('sec_value', '    if eq > 0 && len(arg) > eq + 1 {', '    if eq > 0 && len(arg) > eq {'),
    ('sec_next', '    if eq < 0 && has_next {', '    if eq < 0 {'),
    ('sec_cut', '    flagged = secret_flag(subview(arg, 0, eq));', '    flagged = secret_flag(arg);'),
    ('sec_has_next', 'index + 1 < len(args), keys', 'index < len(args), keys'),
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
                      f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}")


def check_structure():
    pat = re.compile(r'^(?:pub )?fn (\w+)', re.M)
    pv, hd = pat.findall(ROOT.read_text()), pat.findall(HAND.read_text())
    print(f'structure: {len(pv)} fns in root.pruv, {len(hd)} in hand, '
          + ('same names in the same order' if pv == hd else f'DIFFER {pv} != {hd}'))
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
