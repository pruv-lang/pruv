"""LMAP-AV / AAJ runner: generated cases (boundaries + random + fixed) judged by Node on the Lair source at the pin, hand
Rust and Pruv compared on rs/rust and rs/llvm (every entry runs on both); mutants of root.pruv; structure against the
hand; perf cells (M/L) against hand.
usage: run.py [--only cases|mutants|perf|structure] [--seed N] [--random N] [--rounds N] [--lair-copy DIR] [--no-big]"""
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, json, os, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path(os.environ.get('LAIR_REPO', Path.home() / 'Projects/lair'))
LAIR_COMMIT = 'dc75b4738'
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / 'tests'))
import llvm_lto  # noqa: E402
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf', 'structure'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=3000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--cells', default='1048576:4096:50,67108864:65536:10000',
                help='perf cells <stream bytes>:<chunk bytes>:<denied entries> (M, L)')
ap.add_argument('--no-big', action='store_true', help='leave out the 16 MiB MAX_LINE boundary cases (mutant runs keep them)')
ap.add_argument('--lair-copy', help='a folder holding the three src/ files at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/agylines.rs'

# The judged lines at LAIR_COMMIT: (file, first line, last line, sha256 of the lines joined by '\n'). Each range is
# cut by number and checked by hash, so no Lair text is kept here and a different file cannot pass.
STREAM = 'src/backend/agy-stream.ts'
EXTRA = 'src/shared/i18n/wire-extra.ts'
WIRE = 'src/shared/i18n/wire.ts'
RANGES = [
    (STREAM, 15, 16, 'b36c8da291ef35e163a6e09df9837bb7c832057e4a198889612db891d04ee8db'),    # MAX_LINE
    (STREAM, 36, 41, 'de62c0a5614551e27bb619d87f11b56bb0505bf1dcc8fba7922c449fde621ee8'),    # tool kinds
    (STREAM, 127, 148, '436f327c30e9a40ae79c3d8b2fb7681b49c861f786208072896031348b2e136c'),  # the parser
    (STREAM, 150, 165, '2ff0cfaaaff6e3d5de4bb1c9b34547931f03fee3d907b1bf5a413613695e1184'),  # deniedName, deniedNote
    (EXTRA, 47, 52, '6f1d02f3e561331e15abece66a9e567b1c67e28b2e295148beff35bbe370e0e7'),     # ko denied texts
    (EXTRA, 186, 191, '1e628f2e54927314d44254d42cf07f90029e6d9f1ae679e9d7e791226d883f15'),   # en denied texts
    (WIRE, 31, 34, 'b778e37ef6328f83a9340969b3817f7077a81c3b626db286fa2b2fa731c9dc1a'),      # wire
    (WIRE, 161, 173, '5fb9a6fddd7d1110d76bfc7ef57903b823d74e0f73938d65e9b7bbc43ec8033a'),    # render
    (WIRE, 182, 184, '51a497638b24ccc67aefad1b7210e12671432528e91da9a8899fb9ae58b3da21'),    # wireLocal
]
# Stub fixtures of this folder (not Lair text): parseAgyLine hands the trimmed line back (its parsing is not ported);
# the rest is what the cut wire.ts functions look up.
STUBS = [
    "const parseAgyLine = (line: string) => ({ kind: 'line', line });",
    "const isWireText = (v: any): v is { key: string } => typeof v?.key === 'string';",
    "const argsOf = (v: any): Record<string, unknown> => v.args ?? {};",
    "const uiLanguage = () => 'ko';",
    "const t = { has: (key: string) => key in ko || key in en };",
]
EXPORTS = 'export { MAX_LINE, deniedName };'
# The probe (lair.ts and spec.ts), put before STREAM line PROBE_AT: the judge reads the buffer a push leaves.
PROBE_AT, PROBE = 146, '    get buffer() { return buffer; },'
# spec.ts: the port's rules (README KD-1..KD-4), each replacing one STREAM line by number.
SPEC_EDITS = {
    132: "    const line = raw.replace(/^[\\t\\n\\v\\f\\r ]+|[\\t\\n\\v\\f\\r ]+$/g, '');",                       # KD-1
    152: "  const key = `${item.action} ${item.displayName}`.replace(/[A-Z]+/g, w => w.toLowerCase());",        # KD-2
    41: "export function agyActivityKind(name: string): WorkerActivityKind "
        "{ return Object.hasOwn(AGY_TOOL_KIND, name) ? AGY_TOOL_KIND[name] : 'other'; }",                      # KD-3
    158: "  return (s => { let e = Math.min(60, s.length); if (e < s.length && /[\\uD800-\\uDBFF]/.test(s[e - 1])) e--; "
         "return s.slice(0, e); })(item.displayName || item.action);",                                          # KD-4
}


def source_text(path):
    if args.lair_copy:
        return (Path(args.lair_copy) / path).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{path}'], capture_output=True, text=True,
                          check=True).stdout


def lair_copy():
    """lair.ts (stubs + the cut ranges + probe + EXPORTS) and spec.ts (lair.ts with SPEC_EDITS)"""
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    texts = {path: source_text(path).split('\n') for path in (STREAM, EXTRA, WIRE)}
    cuts = []
    for path, a, b, h in RANGES:
        lines = texts[path][a - 1:b]
        assert hashlib.sha256('\n'.join(lines).encode()).hexdigest() == h, (path, a, b)
        cuts.append(lines)
    print(f'source: {sum(len(x) for x in cuts)} lines in {len(RANGES)} ranges match {LAIR_COMMIT} (number, sha256)')
    pinned = {line for lines in texts.values() for line in lines}
    for line in [*STUBS, PROBE, *SPEC_EDITS.values()]:
        assert line not in pinned, line
    stream, ko, en, wire = cuts[:4], cuts[4], cuts[5], cuts[6:]

    def assemble(edits):
        body = []
        for (_, a, b, _), lines in zip(RANGES[:4], stream):
            for n, line in zip(range(a, b + 1), lines):
                if n == PROBE_AT:
                    body.append(PROBE)
                body.append(edits.get(n, line))
        parts = ['const ko: Record<string, string> = {', *ko, '};', 'const en: Record<string, string> = {', *en, '};',
                 *STUBS, *(line for lines in wire for line in lines), *body, EXPORTS]
        return '\n'.join(parts) + '\n'
    covered = {n for _, a, b, _ in RANGES[:4] for n in range(a, b + 1)}
    assert {PROBE_AT, *SPEC_EDITS} <= covered
    (dst / 'lair.ts').write_text(assemble({}))
    (dst / 'spec.ts').write_text(assemble(SPEC_EDITS))
    return dst


# ---------------------------------------------------------------- cases
def hx(s):
    return s.encode('utf-8').hex()


def recipe(chunks):
    """a text as (piece, count) runs -> `<hex>*<count>` joined by `+` (harness.rs text_of), `-` if empty"""
    chunks = [(p, k) for p, k in chunks if p and k]
    return '+'.join(f'{hx(p)}*{k}' for p, k in chunks) or '-'


M = 16 * 1024 * 1024
E = '😀'
# white space: the ASCII set the port trims (KD-1), and JS-only trim chars (NBSP, U+2028/9, BOM, U+3000, U+1680, U+FEFF)
JS_SPACE = [' ', ' ', ' ', '﻿', '　', ' ', ' ', ' ']
S_PINS = [
    [], [''], ['a'], ['a\n'], ['\n'], ['\n\n\n'], ['a\nb'], ['a', 'b\n', 'c'], ['a', 'b', 'c'], ['  x  \n'], ['\r\n'],
    ['x\r\n'], ['\t\v\f\r \n'], ['\t\v\f\r '], [' a b \n c d '], ['a\n', '', '\nb'], ['{"event":"init"}\n{"x":1}\n'],
    ['가나\n다', '라\n'], [E + '\n' + E], [E, E, '\n'], ['\n', ' '], ['x\n', '   '], ['x\n', '   y'],
] + [[f'{sp}x{sp}\n'] for sp in JS_SPACE] + [[f'{sp}\n'] for sp in JS_SPACE] + [['x' + sp] for sp in JS_SPACE] + [
    ['\u0085x\u0085\n'], ['​x​\n'], [' \t x 　\n'], ['x\u000b\u000c\n'],
]
# MAX_LINE: (runs per chunk); units vs UTF-8 bytes: 'a' 1/1, '가' 1/3, E 2/4
BIG = [
    [[('a', M)]], [[('a', M + 1)]], [[('a', M - 1)], [('a', 1)]], [[('a', M - 1)], [('a', 2)]],
    [[('a', M)], [('\n', 1)]], [[('a', M + 1), ('\n', 1)]], [[('a', M + 5), ('\n', 1), ('b', 3)]],
    [[('a', M + 1)], [('b\n', 1)], [('c\n', 1)]], [[('가', M)]], [[('가', M + 1)]], [[(E, M // 2)]],
    [[(E, M // 2), ('a', 1)]], [[('a', M - 1), (E, 1)]], [[('a', 10_000_000)], [('a', 6_777_216)], [('a', 1)]],
    [[('x\n', 1), ('a', M)], [('\n', 1), ('y', M + 1)], [('z\n', 1)]], [[(' ', M), ('a', 1)]],
]


def s_case(chunks):
    return {'p': 'S', 'chunks': [recipe([(ch, 1)]) for ch in chunks]}


def r_chunks(r):
    alpha = ['a', 'b', 'xyz', ' ', '\n', '\n', '\r', '\t', '\r\n', '\n\n', ' ', '가', E, ' ', '　', '{"x":1}',
             '﻿', '\v']
    out = []
    for _ in range(r.randint(0, 8)):
        out.append(''.join(r.choice(alpha) for _ in range(r.choice([0, 1, 2, 5, 20, r.randint(0, 80)]))))
    return out


K_PINS = ['view_file', 'list_dir', '', 'View_file', 'VIEW_FILE', 'view_file ', ' view_file', 'view_fil', 'xview_file',
          'list_dir\n', 'list_dirs', 'constructor', 'toString', '__proto__', 'hasOwnProperty', 'valueOf', 'isPrototypeOf',
          'propertyIsEnumerable', 'toLocaleString', '__defineGetter__', '__lookupSetter__', 'run_command',
          'read_url_content', 'write_to_file', 'grep_search', 'other', 'read', 'list', '한글', E, 'view_file\x00']

# deniedName actions / display names: every pattern word in mixed case, the precedence of the regex chain, the word split
# by the joining space, the non-ASCII case folds (KD-2: U+0130, U+212A) and the 60-unit cut (KD-4).
WORDS = ['write', 'edit', 'create', 'replace', 'command', 'shell', 'bash', 'terminal', 'read_url', 'fetch', 'browse',
         'read', 'view', 'list', 'grep', 'search', 'mcp']
ACTIONS = ['', 'write_to_file', 'run_command', 'read_url_content', 'view_file', 'mcp_tool', 'unknown_tool', 'READ', 'Edit',
           'BaSh', 'rea', 'wri', 'read_ur', 'url', 'mc', 'MCP', 'delete_path', 'x' * 61, 'Codebase', 'deploy', 'VİEW',
           'LİST', 'li̇st', 'KILL', 'Kill', 'ſearch', 'ﬆ', 'edit_read', 'mcp_read', 'fetch_list']
DISPLAYS = ['', 'Write File', 'te', 'd', 'l', 'Run Command', 'Open URL', 'p', 'Unknown', 'Deploy app', '파일 지우기',
            'a' * 59, 'a' * 60, 'a' * 61, 'a' * 59 + E, 'a' * 58 + E, 'a' * 60 + E, E * 30, E * 31, E * 29 + 'a' + E,
            '가' * 60, '가' * 61, '가' * 59 + E, '{names}', '$&, x', 'a, b', 'TERMINAL', 'Search Web', '﻿x', 'ver']


def d_cases(r):
    out = []
    for a in ACTIONS:
        for d in DISPLAYS:
            out.append({'p': 'D', 'lang': r.randint(0, 1), 'action': hx(a) or '-', 'display': hx(d) or '-'})
    for w in WORDS:
        for form in (w, w.upper(), w.capitalize(), 'x' + w + 'y'):
            for lang in (0, 1):
                out.append({'p': 'D', 'lang': lang, 'action': hx(form), 'display': '-'})
                out.append({'p': 'D', 'lang': lang, 'action': '-', 'display': hx(form)})
    for w in WORDS:        # every word split across the space never matches
        for k in range(1, len(w)):
            out.append({'p': 'D', 'lang': 1, 'action': hx(w[:k]), 'display': hx(w[k:])})
    return out


def r_name(r):
    pool = ACTIONS + DISPLAYS + WORDS
    if r.random() < 0.6:
        return r.choice(pool)
    alpha = ['a', 'Z', '_', ' ', '가', E, 'e', 'd', 'i', 't', 'r', 'MCP', 'View', 'İ', 'K', ',']
    return ''.join(r.choice(alpha) for _ in range(r.choice([0, 1, 3, 10, 30, 59, 60, 61, 70])))


def n_case(lang, items):
    return {'p': 'N', 'lang': lang, 'denied': ','.join(f'{hx(a)}:{hx(d)}' for a, d in items) if items else '-'}


N_PINS = [
    [], [('', '')], [('', ''), ('', '')], [('write_to_file', '')], [('write_to_file', ''), ('replace', 'Edit')],
    [('run_command', ''), ('write_to_file', ''), ('run_command', 'x')], [('deploy', ''), ('deploy', ''), ('Deploy', '')],
    [('a', 'b'), ('c', 'b'), ('b', '')], [('', '{names}'), ('x', '$&')], [('x', 'a, b'), ('y', 'a'), ('z', 'b')],
    [('x', 'a' * 61), ('y', 'a' * 60)], [('x', 'a' * 59 + E), ('y', 'a' * 59)], [('mcp', ''), ('MCP', ''), ('', 'mcp')],
    [(w, '') for w in WORDS], [('', w) for w in reversed(WORDS)], [('u', f'T{k % 7}') for k in range(60)],
]


def fixed_cases():
    """inputs the random generator rarely makes (GAPS LMAPWXWY-T1)"""
    out = []

    def d_both(a, d):
        out.extend({'p': 'D', 'lang': lang, 'action': hx(a) or '-', 'display': hx(d) or '-'} for lang in (0, 1))

    def n_both(items):
        out.extend(n_case(lang, items) for lang in (0, 1))
    for cp in range(32):          # U+0000-U+001F in the chunk, the buffer, the tool name, the action and the display
        x = chr(cp)
        out.append(s_case([f'{x}a{x}b{x}\n{x}']))
        out.append(s_case([f'p{x}', f'{x}q\n', x]))
        out.append({'p': 'K', 'name': hx(x + 'list_dir')})
        out.append({'p': 'K', 'name': hx('view_fil' + x)})
        d_both(x + 'read', '')
        d_both('', x + 'zz' + x)
        n_both([(x, ''), ('', x + 'q'), ('mc' + x + 'p', x)])
    out += [s_case([]), s_case(['']), s_case(['', '']), s_case(['', 'a']), s_case(['a', ''])]
    n_both([])
    d_both('', '')
    for word in ('write', 'shell', 'fetch', 'grep', 'mcp', 'zzz'):     # every DeniedKind and none
        d_both(word, '')
        n_both([(word, '')])
    out += [{'p': 'K', 'name': hx(n)} for n in ('list_dix', 'view_filf', 'LIST_DIR', 'constructor', '__proto__',
                                                'view_file', 'list_dir')]
    for display in ('a' * 59 + E, 'a' * 59 + E + 'b', '가' * 59 + E):  # a surrogate pair across the 60-unit cut
        d_both('zz', display)
        n_both([('zz', display)])
    # one label from different sources
    n_both([('write', ''), ('zz', 'file write'), ('zz', '파일 쓰기'), ('edit', ''), ('zz', 'MCP tool'), ('mcp', '')])
    return out


def gen_cases(big):
    r = random.Random(args.seed)
    cases = [{'p': 'C'}]
    cases += [s_case(ch) for ch in S_PINS]
    if big:
        cases += [{'p': 'S', 'chunks': [recipe(runs) for runs in chunks]} for chunks in BIG]
    cases += [{'p': 'K', 'name': hx(n) or '-'} for n in K_PINS]
    cases += d_cases(r)
    cases += [n_case(lang, items) for items in N_PINS for lang in (0, 1)]
    for _ in range(args.random):
        k = r.random()
        if k < 0.4:
            cases.append(s_case(r_chunks(r)))
        elif k < 0.5:
            cases.append({'p': 'K', 'name': hx(r_name(r)) or '-'})
        elif k < 0.8:
            cases.append({'p': 'D', 'lang': r.randint(0, 1), 'action': hx(r_name(r)) or '-', 'display': hx(r_name(r)) or '-'})
        else:
            n = r.choice([0, 1, 2, 3, 5, 10, 50, r.randint(0, 120)])
            items = [(r_name(r), r_name(r) if r.random() < 0.7 else '') for _ in range(n)]
            if items and r.random() < 0.5:
                items += [r.choice(items) for _ in range(r.randint(1, 5))]
            cases.append(n_case(r.randint(0, 1), items))
    fixed = fixed_cases()
    print(f'cases: {len(cases)} generated + {len(fixed)} fixed')
    return cases + fixed


def harness_line(cs):
    p = cs['p']
    if p == 'C':
        return 'C'
    if p == 'S':
        return ' '.join(['S'] + cs['chunks'])
    if p == 'K':
        return f"K {cs['name']}"
    if p == 'D':
        return f"D {cs['lang']} {cs['action']} {cs['display']}"
    return f"N {cs['lang']} {cs['denied']}"


def manifest(root):
    """pruvc wants the manifest's root to be the input file, so a copied root.pruv gets its own pruv.json."""
    root = Path(root)
    if root == ROOT:
        return MANIFEST
    m = root.parent / 'pruv.json'
    m.write_text(json.dumps({**json.loads(MANIFEST.read_text()), 'root': root.name}))
    return m


def build(backend, tag, root=None):
    """root: optional mutant root.pruv. Returns (exe, err)."""
    root = root or ROOT
    out = WORK / tag
    out.mkdir(exist_ok=True)
    sol = g.compile_pruv('rs', str(root), str(out), backend, ['--manifest', str(manifest(root))])
    if sol['rc']:
        return None, sol['errors'] or sol['stderr']
    extra = []
    if sol['ll']:
        extra = llvm_lto.bench_link_args(os.environ.get('PRUV_CLANG') or shutil.which('clang') or 'clang', sol['ll'],
                                         REPO / 'pruvc/runtime.c', rustc=g.RUSTC)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs']).replace('@HAND@', str(HAND)))
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-3000:])
    return exe, None


def judged_cases(big):
    cases = gen_cases(big)
    (WORK / 'cases.json').write_text(json.dumps(cases))
    lair = lair_copy()
    p = subprocess.run(['node', '--max-old-space-size=8192', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.json')],
                       capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    expect = p.stdout.split('\n')[:-1]
    assert len(expect) == len(cases), (len(expect), len(cases))
    (WORK / 'cases.txt').write_text('\n'.join(harness_line(cs) for cs in cases) + '\n')
    return cases, expect


def kd_kind(cs, ts, want):
    """the KD row a case belongs to when lair.ts and spec.ts differ"""
    if cs['p'] == 'S':
        return 'KD-1'
    if cs['p'] == 'K':
        return 'KD-3'
    if 'efbfbd' in ts and 'efbfbd' not in want:   # a lone high surrogate kept by slice(0, 60)
        return 'KD-4'
    return 'KD-2'


def compare(exe, cases, expect, lanes=('hand', 'pruv')):
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=1800)
    if p.returncode:
        return None, p.stderr[-500:]
    got = p.stdout.split('\n')[:-1]
    assert len(got) == len(cases)
    diffs, kd = [], []
    for cs, e, line in zip(cases, expect, got):
        h, s = line.split('\t')
        ts, want = e.split('\t')
        if ts != want:
            kd.append(kd_kind(cs, ts, want))
        res = {'hand': h, 'pruv': s}
        for lane in lanes:
            if res[lane] != want:
                diffs.append((lane, cs, want, res[lane]))
    return (diffs, kd), None


def short(cs):
    return {k: (v[:120] + '...' if isinstance(v, str) and len(v) > 120 else v) for k, v in cs.items()}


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
        by, kinds, per = {}, {}, {}
        for lane, cs, _, _ in diffs:
            by[f"{lane}:{cs['p']}"] = by.get(f"{lane}:{cs['p']}", 0) + 1
        for k in kd:
            kinds[k] = kinds.get(k, 0) + 1
        for cs in cases:
            per[cs['p']] = per.get(cs['p'], 0) + 1
        print(f'rs/{backend}: {len(cases)} cases {per}, {len(diffs)} unexplained differences {by}; '
              f'KD judged by spec: {len(kd)} {kinds}', flush=True)
        for lane, cs, want, got in diffs[:10]:
            print('  DIFF', lane, str(short(cs))[:300], '\n    want', want[:200], '\n    got ', got[:200])
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits of root.pruv)
MUTANTS = [
    ('max_line', 'return 16777216;', 'return 16777215;'),
    ('space_set', 'return b == 32 || (b >= 9 && b <= 13);', 'return b == 32 || (b >= 9 && b <= 12);'),
    ('trim_end', 'while i > lo && is_space(s[i - 1])', 'while i > lo && s[i - 1] == 32'),
    ('push_empty', '  if hi > lo && is_char_boundary(raw, i64(lo))', '  if hi >= lo && is_char_boundary(raw, i64(lo))'),
    ('utf16_astral', 'if c >= 240 {\n      units = units + 2;', 'if c >= 240 {\n      units = units + 1;'),
    ('utf16_cont', '} else if c < 128 || c >= 192 {\n      units = units + 1;', '} else {\n      units = units + 1;'),
    ('overflow_keep', '    return AgyPush { lines: vec_new::<String>(), rest: string_from(buffer), overflow: true };',
     '    return AgyPush { lines: vec_new::<String>(), rest: string_from(buffer), overflow: false };'),
    ('no_buffer', '    rest = string_push_str(move rest, buffer);\n', ''),
    ('head_buffer', '    head = string_push_str(move head, buffer);\n', ''),
    ('next_start', '      start = k + 1;', '      start = k;'),
    ('overflow_gt', 'if len(rest) > max_line() && utf16_len(rest) > max_line() {',
     'if len(rest) > max_line() && utf16_len(rest) >= max_line() {'),
    ('overflow_bytes', 'if len(rest) > max_line() && utf16_len(rest) > max_line() {', 'if len(rest) > max_line() {'),
    ('overflow_rest', '    return AgyPush { lines: move lines, rest: string_new(), overflow: true };',
     '    return AgyPush { lines: move lines, rest: move rest, overflow: true };'),
    ('end_overflow', '  if overflow {\n    return None;', '  if !overflow && overflow {\n    return None;'),
    ('kind_list', '    return Some(ActivityKind::List);', '    return Some(ActivityKind::Search);'),
    ('kind_other', '      return ActivityKind::Other;', '      return ActivityKind::Edit;'),
    ('lower', 'if b >= 65 && b <= 90 {\n    return b + 32;', 'if b >= 65 && b < 90 {\n    return b + 32;'),
    ('has_last', 'while i + len(w) <= len(s)', 'while i + len(w) < len(s)'),
    ('key_display', 'return has_word(action, w) || has_word(display, w);', 'return has_word(action, w);'),
    ('chain_url', 'if key_has(action, display, "read_url") || key_has(action, display, "fetch")',
     'if key_has(action, display, "read_ur") || key_has(action, display, "fetch")'),
    ('chain_order', '     || key_has(action, display, "replace") {\n    return Some(DeniedKind::Write);',
     '     || key_has(action, display, "replace") {\n    return Some(DeniedKind::Command);'),
    ('chain_mcp_none', '    return Some(DeniedKind::Mcp);', '    return None;'),
    ('label_lang_swap', '  match lang {\n    UiLanguage::En => {\n      match kind {',
     '  let other: UiLanguage = match lang { UiLanguage::En => UiLanguage::Ko, UiLanguage::Ko => UiLanguage::En };\n'
     '  match other {\n    UiLanguage::En => {\n      match kind {'),
    ('label_mcp', 'return "MCP tool";', 'return "MCP tools";'),
    ('cut_pair', '    let mut u: usize = 2;', '    let mut u: usize = 1;'),
    ('cut_width', '      w = 3;', '      w = 2;'),
    ('cut_60', 'return cut_units(display, 60);', 'return cut_units(display, 61);'),
    ('name_display', '  if len(display) > 0 {\n    return cut_units(display, 60);', '  if len(action) > 0 {\n    return cut_units(display, 60);'),
    ('dedupe', 'if len(n) > 0 && !listed(seen, n) {', 'if len(n) > 0 {'),
    ('drop_empty', 'if len(n) > 0 && !listed(seen, n) {', 'if !listed(seen, n) {'),
    ('note_action', '    let name: String = denied_name(a, b, lang);', '    let name: String = denied_name(b, b, lang);'),
    ('sep', 'string_push_str(move out, ", ");', 'string_push_str(move out, ",");'),
    ('note_first', '      if len(seen) > 0 {', '      if k > 0 {'),
    ('note_ko', 'out = string_push_str(move out, "agy 가 허용받지 못한 동작: ");', 'out = string_push_str(move out, "agy 가 허용받지 못한 동작:");'),
    ('push_overflow_flag', '    return AgyPush { lines: move lines, rest: string_new(), overflow: true };',
     '    return AgyPush { lines: move lines, rest: string_new(), overflow: false };'),
]


def run_mutants(cases, expect):
    mdir = WORK / 'mutants'
    mdir.mkdir(exist_ok=True)
    results = []
    src = ROOT.read_text()
    for name, old, new in MUTANTS:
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


# ---------------------------------------------------------------- perf (smoke)
def max_rss_kb(exe, cell, lane):
    """the max RSS (KB) of a process that runs one lane"""
    nbytes, chunk, entries = cell
    p = subprocess.Popen([str(exe), 'perf', '3', nbytes, chunk, entries, lane], stdout=subprocess.PIPE, text=True)
    p.stdout.read()
    _, status, usage = os.wait4(p.pid, 0)
    p.returncode = os.waitstatus_to_exitcode(status)
    assert p.returncode == 0, (cell, lane, p.returncode)
    return usage.ru_maxrss // 1024 if sys.platform == 'darwin' else usage.ru_maxrss


def run_perf():
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); continue
        print(f'\nrs/{backend} perf, smoke (median ns over {args.rounds} rounds; ratio = Pruv / hand; Pruv/hand allocs '
              f'per round, peak heap bytes, max RSS KB)')
        for cell in args.cells.split(','):
            nbytes, chunk, entries = cell.split(':')
            p = subprocess.run([str(exe), 'perf', str(args.rounds), nbytes, chunk, entries], capture_output=True, text=True,
                               timeout=3600)
            if p.returncode:
                print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); break
            rows = {j['lane']: j for j in map(json.loads, p.stdout.splitlines())}
            for name in ('push', 'note'):
                j, h = rows[name + '_pruv'], rows[name + '_hand']
                rp = max_rss_kb(exe, (nbytes, chunk, entries), name + '_pruv')
                rh = max_rss_kb(exe, (nbytes, chunk, entries), name + '_hand')
                print(f"  {name:<5} {j['n']:<18} pruv {j['median_ns']:>13} hand {h['median_ns']:>13} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']} "
                      f"peak {j['peak']}/{h['peak']} rss {rp}/{rh}"
                      f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}", flush=True)


# ---------------------------------------------------------------- structure
def check_structure():
    """root.pruv against the hand: the same fns and the same types (structs / enums with their member names) in file
    order, and per fn the same count of loops, vector reservations and vector pushes."""
    hand = re.sub(r'//[^\n]*', '', HAND.read_text())
    root = re.sub(r'(?m)^\s*//[^\n]*', '', ROOT.read_text())

    def fns(src):
        return re.findall(r'^(?:pub )?fn (\w+)', src, re.M)

    def types(src):
        out = []
        for kind, name, body in re.findall(r'^(?:pub )?(struct|enum) (\w+) \{(.*?)\}', src, re.M | re.S):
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
        h = tuple(len(re.findall(p, body(hand, name))) for p in (r'\b(?:while|for) ', r'Vec::with_capacity\(', r'\.push\('))
        r = tuple(len(re.findall(p, body(root, name))) for p in (r'\b(?:while|for) ', r'vec_reserve::', r'vec_push::'))
        if h != r:
            diffs += 1
            print(f'  {name}: hand loops/reservations/pushes {h}, root {r}')
    print(f'structure diff vs hand: {diffs} ({len(hf)} fns, {len(ht)} types)')
    return bool(diffs)


failed = check_structure()
if args.only in (None, 'cases', 'mutants'):
    cases, expect = judged_cases(not args.no_big)
    if args.only in (None, 'cases'):
        failed |= run_cases(cases, expect)
    if args.only in (None, 'mutants'):
        failed |= run_mutants(cases, expect)
if args.only in (None, 'perf'):
    run_perf()
sys.exit(1 if failed else 0)
