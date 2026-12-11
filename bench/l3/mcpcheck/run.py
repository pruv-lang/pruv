"""LMAP-AEB runner: generated cases (boundaries + random) judged by Node on the Lair source at fc7754176, hand Rust and
Pruv compared on rs/rust and rs/llvm (every entry runs on both); mutants of root.pruv; perf cells (M/L) against hand.
usage: run.py [--only cases|mutants|structure|perf] [--seed N] [--random N] [--rounds N] [--cells M,L] [--lair-copy DIR]"""
import os
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, itertools, json, random, re, subprocess
from itertools import zip_longest
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = 'fc7754176'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / 'tests'))
import llvm_lto

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'structure', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=6000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--cells', default='M,L', help='perf cells (harness.rs perf: M 32 tools / 4 KB / 40 chars, L 10,000 / 4 MB / 64 KB)')
ap.add_argument('--lair-copy', help='a folder holding the two src/ files at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/mcpcheck.rs'

RULES = 'src/shared/mcp-field-rules.ts'
REGISTRY = 'src/backend/mcp-registry.ts'
# Line numbers are inclusive. Digests cover the joined lines without a final newline.
RANGES = [
    (RULES, 2, 4, '02b70d06dbebdc8d3d0f4d7f132339825ac7de0f3a26be2140662b03dcedefe8'),
    (REGISTRY, 27, 27, 'd8f1b096e02cff0a3871ba8db8b8c23c93972f0d6ee9c0254a8d73d332bb61e6'),
    (REGISTRY, 32, 32, '8324f72b0ce3a36a791a2b73b7930272375daf71a926e708f818c542a13dfe85'),
    (REGISTRY, 37, 42, 'f70456308bf35a6a80a11563c1b1dde44bb9ed8e8ceec378b3f5d603bee9a942'),
    (REGISTRY, 46, 59, '48712342f643fde592abb87c8b05a4ee3d7adf874e1b6e96684f8c37f1f5a49f'),
    (REGISTRY, 237, 244, 'c994d83b7a91c0bf03009f82d0eb7b0a03a6e22e21d5e2b6f307cbe1cb82367c'),
    (REGISTRY, 245, 253, '23a28931cbe3c2b38d6bbc337640c5f7fefa229faaffa64547609ace14868116'),
    (REGISTRY, 273, 276, '9896c3969bbe431023e09b88e1c51e93ba2062e3268009a0ad8533d2737911e8'),
    (REGISTRY, 440, 462, '1fb034bdc1ee65d07003c54593720acf222afe95d496108059732af819057869'),
    (REGISTRY, 504, 513, '6b86e4a650956020c91e5cd46c3b2c25af3da2b0bb3237d2abab6849a3c1fe91'),
]
PRELUDE = r'''const wire = (key, params) => ({ key, params });
let FINGERPRINT = '';
export function setFingerprint(value) { FINGERPRINT = value; }
const toolFingerprint = (_raw) => FINGERPRINT;
export const RANDOM_FALLBACK = 's########';
const randomBytes = (n) => ({ toString: () => '#'.repeat(2 * n) });
const cut40 = (s) => (t => /[\uD800-\uDBFF]$/.test(t) ? t.slice(0, -1) : t)(s.slice(0, 40));'''
EXPORTS = 'export { slugProblem, fieldNameProblem, labelSlug };'
# spec.ts: the port's rules. KD-1 `\s` of the ASCII white space only (JS also takes NBSP, U+2028, BOM, U+3000, ...);
# KD-2 `toLowerCase()` of A-Z only (JS folds every cased letter; U+212A KELVIN SIGN lowers to `k` and U+0130 to
# `i̇`); KD-3 a surrogate pair `slice(0, 40)` cuts is left out (JS keeps the lone high half). (old, new, count)
ASCII_SPACE = r'[\t\n\v\f\r ]'
ASCII_LOWER = '.replace(/[A-Z]+/g, m => m.toLowerCase())'
SPEC_EDITS = [
    (r'(?<=/\^)\\s(?=\*\\\[)', lambda _: ASCII_SPACE, 1),
    (r'(?<=\\\])\\s(?=\*\(\?:#)', lambda _: ASCII_SPACE, 1),
    (r'(\b\w+)\s*\.\s*toLowerCase\s*\(\s*\)(?=\s*\.\s*replace\s*\()', r'\1' + ASCII_LOWER, 1),
    (r'\b(\w+)\s*\.\s*slice\s*\(\s*0\s*,\s*40\s*\)', r'cut40(\1)', 4),
]


def source_text(path):
    if args.lair_copy:
        return (Path(args.lair_copy) / path).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{path}'], capture_output=True, text=True,
                          check=True).stdout


def lair_copy():
    dst = WORK / 'lair'
    dst.mkdir(exist_ok=True)
    texts = {path: source_text(path).splitlines() for path in (RULES, REGISTRY)}
    parts = []
    for path, first, last, digest in RANGES:
        part = '\n'.join(texts[path][first - 1:last])
        assert hashlib.sha256(part.encode('utf-8')).hexdigest() == digest, (path, first, last)
        parts.append(part)
    print(f'source: {len(parts)} ranges match SHA-256 at {LAIR_COMMIT}', flush=True)
    src = '\n\n'.join(parts)
    (dst / 'lair.ts').write_text('\n\n'.join([PRELUDE, src, EXPORTS]) + '\n')
    for pattern, replacement, expected in SPEC_EDITS:
        src, hits = re.subn(pattern, replacement, src)
        assert hits == expected, (pattern, hits, expected)
    (dst / 'spec.ts').write_text('\n\n'.join([PRELUDE, src, EXPORTS]) + '\n')
    return dst


def hx(s):
    return s.encode('utf-8').hex()


def recipe(chunks):
    """a text as (piece, count) chunks -> the case form `<hex>*<count>` joined by `,` (harness.rs text_of)"""
    chunks = [(p, k) for p, k in chunks if p and k]
    return ','.join(f'{hx(p)}*{k}' for p, k in chunks) or '-'


def t1(s):
    return recipe([(s, 1)])


E, KELVIN, IDOT = '😀', '\u212a', '\u0130'
# field names: each length bound (env 64, header 128), a digit first, every ASCII byte alone and after a letter (the
# tchar set), the six forbidden headers in mixed case and near misses, non-ASCII (Kelvin, İ fold), a surrogate pair at
# the 40-unit cut (KD-3)
N_PINS = ['', 'A', 'a', '_', '9', 'a9', '9a', '_9', 'A' * 64, 'A' * 65, 'a' * 128, 'a' * 129, '_' * 64, 'Z' * 63 + '9',
          'Host', 'HOST', 'host', 'hosT', 'Content-Length', 'CONTENT-TYPE', 'Accept', 'accept ', 'acceptx', 'accep',
          'MCP-Session-Id', 'mcp-protocol-version', 'Mcp-Protocol-Version', 'mcp_session_id', 'x-host', 'hos' + KELVIN,
          KELVIN, IDOT, 'Accept' + KELVIN, 'é', '가', E, 'a' * 39 + E, 'a' * 38 + E, 'a' * 40 + E, E * 20, E * 21,
          'a' * 39 + E + 'x' * 100, 'a' * 39 + E + '!' * 100, 'é' * 50, '가' * 41, 'a b', 'a:b', 'a\tb', '\x00']
N_PINS += [chr(b) for b in range(128)] + ['a' + chr(b) for b in range(32, 127)]
N_ALPHA = ['a', 'Z', '_', '9', '-', '!', '#', '`', '|', '~', ' ', ':', '"', '(', ',', '/', '@', '[', '{', 'é', '가', E,
           KELVIN, IDOT, '\x7f']


def r_name(r):
    n = r.choice([r.randint(0, 6), r.randint(36, 44), r.randint(60, 68), r.randint(124, 132)])
    clean = r.random() < 0.5
    return ''.join(r.choice('aZ_9-!#' if clean else N_ALPHA) if k or r.random() < 0.5 else r.choice(N_ALPHA)
                   for k in range(n))


# slugs: each code, the 24 bound, `__` vs edge `_`, `app` in case variants, near misses
L_PINS = ['', 'a', '0', '_', '__', 'a__b', 'a_b', '_a', 'a_', '_a_', '___', 'app', 'APP', 'App', 'app_', '_app', 'apps',
          'ap', 'a' * 24, 'a' * 25, '_' + 'a' * 23, 'a' * 23 + '_', 'a_' * 12, '_a' * 12, 'a-b', 'a b', 'é', 'a.b',
          '9_9', 'a__', '__a', 'x' * 23 + '__', 'Z', 'a\n', '\x00', 'app\x00']


def r_slug(r):
    return ''.join(r.choice(['a', 'p', 'z', '0', '9', '_', '_', 'A', '-', ' ', 'é']) for _ in range(r.choice(
        [r.randint(0, 5), r.randint(20, 26)])))


# labels: runs of separators and `_`, the 24 cut on and around a separator, `app`, nothing kept, KD-2 letters
B_PINS = ['', 'Docs', 'My Docs Server', 'APP', 'app', 'App!', ' app ', 'a p p', '__a__', 'a' * 24, 'a' * 25, 'a' * 23 + ' b',
          'a' * 22 + ' b', 'a' * 22 + ' bc', 'a' * 21 + ' b c', 'a' * 23 + '_', 'a' * 24 + ' b', ' ' * 5 + 'a' * 30,
          KELVIN + 'elvin', 'Lord ' + KELVIN, IDOT + 'stanbul', IDOT, KELVIN, '!!!', '가나다', 'a_b', 'a__b', '_', '-- x --',
          'x' * 30 + ' y', 'abc ' * 10, E + 'a', 'ÄÖÜ', 'Σ', 'ǅ', 'Straße', 'GitHub (beta) v2', 'a\nb', '___app___',
          'app' + KELVIN, '9', 'A-B-C', 'a ' * 13, 'ab ' * 8 + 'c']


def r_label(r):
    return ''.join(r.choice(['a', 'Z', '0', '_', ' ', '-', 'é', KELVIN, IDOT, '가', E, '.', 'app', 'Docs ', '  '])
                   for _ in range(r.choice([r.randint(0, 6), r.randint(8, 30)])))


# toolVerdict: every rule / policy / fingerprint / default / confirmWrites / annotations combination for one name,
# then random names (own-property traps, a number, absent)
POL = ['allow', 'ask', 'deny']
FP = '0123456789abcdef'


def v_case(name, nm, has, rp, rfp, dp, cw, ann):
    return {'p': 'V', 'name': t1(name) if nm == 0 else '-', 'nm': nm, 'hasRule': has, 'rp': rp, 'rfp': rfp,
            'fp': t1(FP), 'dp': dp, 'cw': cw, 'ann': ann}


def v_pins():
    out = []
    for has, rp, rfp, dp, cw, ann in itertools.product((0, 1), range(3), (None, t1(FP), t1('fedcba9876543210')), range(3),
                                                       (0, 1), range(8)):
        out.append(v_case('read_file', 0, has, rp, rfp, dp, cw, ann))
    return out


def verdict_fixed_cases():
    rules = [
        (0, 0, None), (1, 0, t1(FP)), (1, 0, t1(FP[:-1] + 'e')),
        (1, 0, None), (1, 1, None), (1, 2, None),
    ]
    cases = [v_case('read_file', 0, has, policy, fingerprint, default, confirm, ann)
             for (has, policy, fingerprint), default, confirm, ann in itertools.product(rules, range(3), (0, 1), (0, 4))]
    cases += [v_case('', 0, 0, 0, None, default, 0, 0) for default in range(3)]
    return cases


V_NAMES = ['', 'read_file', '__proto__', 'constructor', 'hasOwnProperty', 'toString', 'valueOf', 'a', '도구', E]


def r_verdict(r):
    rfp = r.choice([None, t1(FP), t1(FP[:-1] + 'e'), t1('')])
    return v_case(r.choice(V_NAMES), r.choice([0, 0, 0, 0, 1, 2]), r.randint(0, 1), r.randrange(3), rfp, r.randrange(3),
                  r.randint(0, 1), r.randrange(8))


# codexTableNames: line by line; each regex part, its JS `\s` (KD-1), `.` and the line terminators, CRLF / lone CR /
# a CR at the end of the text, quoted names holding `]`, `.`, quotes and non-ASCII, duplicates (first-seen order)
T_PINS = [
    '', '\n', '[mcp_servers.a]', '[mcp_servers.a]\n', '[mcp_servers.a]\r\n[mcp_servers.b]', '[mcp_servers.a]\r',
    '[mcp_servers.a] #c\r', '[mcp_servers.a] #c\r\n', '[mcp_servers.a] #c\rx', '[mcp_servers.a]\r\r\n',
    '  [mcp_servers.a]  ', '\t[mcp_servers.a]\t# x', '[mcp_servers.a]#', '[mcp_servers.a] x', '[mcp_servers.a]]',
    '[mcp_servers.]', '[mcp_servers]', '[mcp_server.a]', '[MCP_SERVERS.a]', '[mcp_servers.a-b_C9]',
    '[mcp_servers.a b]', '[mcp_servers.a.env]', '[mcp_servers.a.]', '[mcp_servers.a.b.c]', '[mcp_servers.a.b]c]',
    '[mcp_servers."a b"]', '[mcp_servers.""]', '[mcp_servers."a"b"]', '[mcp_servers."a]b"]', '[mcp_servers."a.b".env]',
    "[mcp_servers.'q']", "[mcp_servers.'']", "[mcp_servers.'a\"b']", '[mcp_servers."a\'b"]', '[mcp_servers."서버"]',
    '[mcp_servers."😀"]', '[mcp_servers."a', '[mcp_servers."a"', '[mcp_servers.a\n]', '[mcp_servers.서버]',
    '[mcp_servers.a]\n[mcp_servers.a]\n[mcp_servers."a"]', '[mcp_servers.b]\n[mcp_servers.a]\n[mcp_servers.b]',
    '\u00a0[mcp_servers.a]', '[mcp_servers.a]\u00a0', '\ufeff[mcp_servers.a]', '[mcp_servers.a]\u3000# z',
    '\u2028[mcp_servers.a]', '[mcp_servers.a] # \u2028', '[mcp_servers.a] # \u2029x', '[mcp_servers.a] # \u0085',
    '[mcp_servers.a] # é😀', '\x0b\x0c[mcp_servers.a]\x0b', '[mcp_servers.a]\x1c', '[mcp_servers."a\rb"]',
    '[mcp_servers."a\u2028b"]', '[mcp_servers.a.\u2028]', 'x[mcp_servers.a]', '# [mcp_servers.a]', '[[mcp_servers.a]]',
    '[mcp_servers.a]\r\n\r\n[mcp_servers.b] # c\r\n', '\r\n' * 3, '[mcp_servers.a\r]', '[mcp_servers."a"\r]',
]
T_FRAG = [' ', '\t', '\u00a0', '\u3000', '\ufeff', '\r', '\x0b', '\u2028', '[mcp_servers.', '[mcp_servers.',
          '[mcp_server.', '[MCP_SERVERS.', 'a-b_C9', 'x', '', 'a.b', 'a b', '"x y"', "'q'", '""', '"a"b"', '"서버"',
          '.env', '.', '.x]', ']', ']', ']]', '# c', '#', '# \u2028', '#\r', 'é', '😀', '\u0085']


def r_config(r):
    lines = []
    for _ in range(r.randint(0, 6)):
        if r.random() < 0.6:
            line = ''.join([r.choice(['', '', ' ', '\t', r.choice(T_FRAG)]), '[mcp_servers.',
                            r.choice(['a', 'b', 'a-b_C9', '"x y"', "'q'", '"서버"', '""', 'a b', '"a]b"', r.choice(T_FRAG)]),
                            r.choice(['', '', '.env', '.', '.x]', r.choice(T_FRAG)]), r.choice([']', ']', ']]', '']),
                            r.choice(['', '', ' ', ' # c', '#', r.choice(T_FRAG)])])
        else:
            line = ''.join(r.choice(T_FRAG) for _ in range(r.randint(0, 6)))
        lines.append(line)
    seps = ['\n', '\r\n', '\n', '\r']
    return ''.join(l + r.choice(seps) for l in lines)[:None if r.random() < 0.5 else -1]


def s_case(id, env, headers):
    return {'p': 'S', 'id': t1(id), 'env': [[hx(n), s] for n, s in env], 'headers': [[hx(n), s] for n, s in headers]}


def r_fields(r):
    return [(r.choice(['', 'API_KEY', 'TOKEN', 'X-Token', 'a/b', '서버', E, 'A']), r.randint(0, 1)) for _ in range(r.randint(0, 5))]


def gen_cases():
    r = random.Random(args.seed)
    cases = []
    for n in N_PINS:
        cases.append({'p': 'R', 'name': t1(n)})
        cases += [{'p': 'N', 'name': t1(n), 'header': h} for h in (0, 1)]
    ids = ['', 'srv-0001', '서버', 'a/b', 'srv-' + 'x' * 60]
    for id, kind, name in itertools.product(ids, (0, 1), ['', 'API_KEY', 'X-Token', E, 'a/b']):
        cases.append({'p': 'K', 'id': t1(id), 'kind': kind, 'name': t1(name)})
    cases += [{'p': 'O', 'id': t1(id), 'part': p} for id in ids for p in range(3)]
    cases += [s_case('', [], []), s_case('s', [('A', 1)], []), s_case('s', [], [('H', 1)]), s_case('s', [('A', 0)], [('H', 0)]),
              s_case('s', [('A', 1), ('B', 0), ('C', 1)], [('H', 0), ('I', 1), ('J', 1)]), s_case('s', [('A', 1), ('A', 1)], [('A', 1)])]
    cases += [{'p': 'L', 'slug': t1(s)} for s in L_PINS]
    cases += [{'p': 'B', 'label': t1(s)} for s in B_PINS]
    cases += [{'p': 'B', 'label': recipe([('ab ', 20000)])}, {'p': 'N', 'name': recipe([('a', 70000)]), 'header': 1}]
    cases += v_pins()
    cases += [{'p': 'T', 'text': t1(s)} for s in T_PINS]
    cases.append({'p': 'T', 'text': recipe([('[mcp_servers.a]\n', 3000), ('[mcp_servers."b c"] # x\r\n', 3000)])})
    for _ in range(args.random):
        k = r.random()
        if k < 0.15:
            cases.append({'p': 'R', 'name': t1(r_name(r))})
        elif k < 0.3:
            cases.append({'p': 'N', 'name': t1(r_name(r)), 'header': r.randint(0, 1)})
        elif k < 0.38:
            cases.append(s_case(r.choice(['', 's', 'srv-0001']), r_fields(r), r_fields(r)))
        elif k < 0.48:
            cases.append({'p': 'L', 'slug': t1(r_slug(r))})
        elif k < 0.63:
            cases.append({'p': 'B', 'label': t1(r_label(r))})
        elif k < 0.78:
            cases.append(r_verdict(r))
        else:
            cases.append({'p': 'T', 'text': t1(r_config(r))})
    return cases + verdict_fixed_cases()


def recs(items):
    return '/'.join(f'{h}:{s}' for h, s in items) or '-'


def harness_line(cs):
    p = cs['p']
    t = [p]
    if p == 'R':
        t.append(cs['name'])
    elif p == 'K':
        t += [cs['id'], str(cs['kind']), cs['name']]
    elif p == 'O':
        t += [cs['id'], str(cs['part'])]
    elif p == 'S':
        t += [cs['id'], recs(cs['env']), recs(cs['headers'])]
    elif p == 'L':
        t.append(cs['slug'])
    elif p == 'N':
        t += [cs['name'], str(cs['header'])]
    elif p == 'B':
        t.append(cs['label'])
    elif p == 'V':
        rfp = '~' if cs['rfp'] is None else cs['rfp']
        t += [cs['name'], str(cs['hasRule']), str(cs['rp']), rfp, cs['fp'], str(cs['dp']), str(cs['cw']),
              str(int(cs['ann'] == 4))]
    elif p == 'T':
        t.append(cs['text'])
    return ' '.join(t)


def manifest(root):
    """pruvc wants the manifest's root to be the input file, so a copied root.pruv gets its own pruv.json."""
    root = Path(root)
    if root == ROOT:
        return MANIFEST
    mf = root.parent / 'pruv.json'
    mf.write_text(json.dumps({**json.loads(MANIFEST.read_text()), 'root': root.name}))
    return mf


OUTIMPL = 'impl Text for sol::pruv_owned::PruvText { fn bytes(&self) -> &[u8] { self.as_slice() } }'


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
        extra = llvm_lto.bench_link_args(g.CLANG, sol['ll'], REPO / 'pruvc/runtime.c', 'mcpcheck', g.RUSTC)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs']).replace('@HAND@', str(HAND))
                       .replace('@OUTIMPL@', OUTIMPL if sol['ll'] else ''))
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-3000:])
    return exe, None


def judged_cases():
    cases = gen_cases()
    print(f'judged: {len(cases)} cases ({len(verdict_fixed_cases())} fixed re-pin cases)', flush=True)
    (WORK / 'cases.json').write_text(json.dumps(cases))
    lair = lair_copy()
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.json')], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    expect = p.stdout.split('\n')[:-1]
    assert len(expect) == len(cases), (len(expect), len(cases))
    (WORK / 'cases.txt').write_text('\n'.join(harness_line(cs) for cs in cases) + '\n')
    return cases, expect


def kd_kind(cs, ts):
    """the KD row a case belongs to when lair.ts and spec.ts differ: T is KD-1, B KD-2, N KD-3 when the shown name ends
    in the lone high half (EF BF BD once encoded); anything else is unexplained"""
    if cs['p'] == 'T':
        return 'KD-1'
    if cs['p'] == 'B':
        return 'KD-2'
    if cs['p'] == 'N' and ts.endswith('efbfbd'):
        return 'KD-3'
    return '?'


def compare(exe, cases, expect, lanes=('hand', 'pruv')):
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=1200)
    if p.returncode:
        return None, p.stderr[-500:]
    got = p.stdout.split('\n')[:-1]
    assert len(got) == len(cases)
    diffs, kd = [], []
    for cs, e, line in zip(cases, expect, got):
        h, s = line.split('\t')
        ts, want = e.split('\t')
        if ts != want:
            kd.append(kd_kind(cs, ts))
        res = {'hand': h, 'pruv': s}
        for lane in lanes:
            if res[lane] != want:
                diffs.append((lane, cs, want, res[lane]))
    return (diffs, kd), None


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
        print(f'rs/{backend}: {len(cases)} cases {per}, {len(diffs)} unexplained differences {by}; KD judged by spec: '
              f'{len(kd)} {kinds}')
        for lane, cs, want, got in diffs[:10]:
            print('  DIFF', lane, str(cs)[:300], '\n    want', want[:200], '\n    got ', got[:200])
        failed |= bool(diffs) or '?' in kinds
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits of root.pruv)
MUTANTS = [
    ('env_digit_first', '(k > 0 && c >= 48 && c <= 57)', '(c >= 48 && c <= 57)'),
    ('env_len', 'if len(name) == 0 || len(name) > 64 {', 'if len(name) == 0 || len(name) > 65 {'),
    ('header_len', 'if len(name) == 0 || len(name) > 128 {', 'if len(name) == 0 || len(name) > 127 {'),
    ('tchar_tick', ' c == 96 || c == 124', ' c == 124'),
    ('forbidden_accept', ' || eq_fold(name, "accept")', ''),
    ('eq_fold_lower', 'if lower(a[k]) != lit[k] {', 'if a[k] != lit[k] {'),
    ('key_env', 'out = string_push_str(move out, "/env/");', 'out = string_push_str(move out, "/evn/");'),
    ('oauth_part', '"client-secret"', '"client_secret"'),
    ('keys_env_flag', 'if field.secret && len(field.name) <= 1073741824 {\n      out = vec_push::<String>(move out, mcp_secret_key(server_id, FieldKind::Env', 'if !field.secret && len(field.name) <= 1073741824 {\n      out = vec_push::<String>(move out, mcp_secret_key(server_id, FieldKind::Env'),
    ('keys_header_kind', 'mcp_secret_key(server_id, FieldKind::Header, field.name)', 'mcp_secret_key(server_id, FieldKind::Env, field.name)'),
    ('slug_len', 'if len(slug) == 0 || len(slug) > 24 {', 'if len(slug) == 0 || len(slug) > 25 {'),
    ('slug_double', 'if slug[j] == 95 && slug[j - 1] == 95 {', 'if slug[j] == 95 && slug[j - 1] == 96 {'),
    ('slug_edge_end', 'if slug[0] == 95 || slug[len(slug) - 1] == 95 {', 'if slug[0] == 95 {'),
    ('slug_app', 'if string_eq(slug, "app") {', 'if string_eq(slug, "apq") {'),
    ('cut_limit', 'let shown: String = cut_units(name, 40);', 'let shown: String = cut_units(name, 41);'),
    ('cut_pair', 'if units + u > limit {', 'if units + u >= limit {'),
    ('astral', 'if c >= 240 {\n        u = 2;', 'if c >= 240 {\n        u = 1;'),
    ('cont_byte', 'if c < 128 || c >= 192 {', 'if c < 128 || c >= 128 {'),
    ('forbidden_code', 'if forbidden_header(name) {\n      return Some(FieldProblem::ForbiddenHeader);', 'if forbidden_header(name) {\n      return Some(FieldProblem::BadHeaderName);'),
    ('label_sep_23', 'if len(out) >= 23 {', 'if len(out) >= 24 {'),
    ('label_lower', 'let c: u8 = lower(label[k]);', 'let c: u8 = label[k];'),
    ('label_sep_byte', 'out = string_push_char(move out, 95);', 'out = string_push_char(move out, 45);'),
    ('label_check', 'Some(problem) => { return None; }', 'Some(problem) => { return Some(move out); }'),
    ('verdict_hidden', '  if len(name) == 0 {\n    return Verdict::Hidden;', '  if len(name) == 0 || default_policy == Policy::Deny {\n    return Verdict::Hidden;'),
    ('verdict_fp', 'if string_eq(f, fp) {', 'if true {'),
    ('verdict_ro', 'if confirm_writes && !read_only {', 'if confirm_writes {'),
    ('verdict_default', 'if policy == Policy::Allow {\n    return Verdict::Allow;\n  }\n  return Verdict::Ask;', 'return Verdict::Ask;'),
    ('changed', 'Some(f) => { return !string_eq(f, fp); }',
     'Some(f) => { return string_eq(f, fp); }'),
    ('space_cr', 'return c == 32 || (c >= 9 && c <= 13);', 'return c == 32 || (c >= 9 && c <= 12);'),
    ('name_dash', '|| c == 95 || c == 45;', '|| c == 95;'),
    ('prefix_len', 'k = k + 13;', 'k = k + 12;'),
    ('quote_empty', 'if j == hi || j == s {', 'if j == hi {'),
    ('sub_table', 'if k < hi && t[k] == 46 {', 'if k < hi && t[k] == 47 {'),
    ('comment_cr', 'if t[k] == 13 || (t[k] == 226', 'if (t[k] == 226'),
    ('comment_hash', 'if t[k] != 35 {', 'if t[k] != 36 {'),
    ('crlf_last', 'if end < n && hi > start && text[hi - 1] == 13 {', 'if hi > start && text[hi - 1] == 13 {'),
    ('dedupe', 'if !includes(names, name) {', 'if true {'),
    ('deny_hides_ruled', '    Some(r) => {\n      if r.policy == Policy::Deny {',
     '    Some(r) => {\n      if r.policy != Policy::Allow && default_policy == Policy::Deny { return Verdict::Hidden; }\n      if r.policy == Policy::Deny {'),
    ('deny_rule_asks', 'if r.policy == Policy::Deny {\n        return Verdict::Deny;',
     'if r.policy == Policy::Deny {\n        return Verdict::Ask;'),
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
            code = err[0].get('code') if isinstance(err, list) and err and isinstance(err[0], dict) else None
            status = f'rejected ({code})' if code else f'BROKEN ({str(err)[:80]})'
        else:
            res, rerr = compare(exe, cases, expect, lanes=('pruv',))
            status = 'detected (runner failed)' if rerr else f'detected ({len(res[0])} cases)' if res[0] else 'SURVIVED'
        results.append({'mutant': name, 'status': status})
        print(f'mutant {name}: {status}', flush=True)
    (WORK / 'mutants.json').write_text(json.dumps(results, indent=1))
    return any(r['status'] == 'SURVIVED' or r['status'].startswith('BROKEN') for r in results)


# ---------------------------------------------------------------- perf
def run_perf():
    results = []
    failed = False
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}')
            failed = True
            continue
        for cell in args.cells.split(','):
            p = subprocess.run([str(exe), 'perf', str(args.rounds), cell],
                               capture_output=True, text=True, timeout=1800)
            if p.returncode:
                print(f'rs/{backend}/{cell}: perf failed: {p.stderr[-500:]}')
                failed = True
                continue
            lanes = {row['lane']: row for row in map(json.loads, p.stdout.splitlines())}
            for name in ('verdict', 'codex', 'label', 'keysof'):
                hand, port = lanes[f'{name}_hand'], lanes[f'{name}_pruv']
                if hand['check'] != port['check']:
                    print(f'rs/{backend}/{name} {cell}: checksums differ: {hand["check"]}, {port["check"]}')
                    failed = True
                for metric in ('median_ns', 'allocs_per_round', 'peak_bytes'):
                    h, v = hand[metric], port[metric]
                    ratio = v / h if h else ('inf' if v else 1)
                    results.append(dict(backend=backend, benchmark=name, cell=cell, rounds=args.rounds, metric=metric,
                                        hand=h, pruv=v, ratio=ratio, hand_check=hand['check'], pruv_check=port['check']))
                    display = f'{ratio:.4f}x' if ratio != 'inf' else 'inf'
                    print(f'smoke rs/{backend}/{name} {cell} {metric}: {v}/{h} = {display}', flush=True)
    (WORK / 'smoke.json').write_text(json.dumps(results, indent=2) + '\n')
    return failed


def run_structure():
    def normalize(text):
        text = re.sub(r'\s+|\bpub\b', '', text)
        return re.sub(r'&\[(\w+)\]', r'Vec<\1>', text).replace('&', '')

    def shapes(src, pruv):
        src = re.sub(r'//[^\n]*', '', src)
        headers = list(re.finditer(r'^(pub )?fn (\w+)\((.*?)\)\s*->\s*(\w+(?:<\w+>)?)', src, re.M | re.S))
        functions = []
        for i, head in enumerate(headers):
            visible, name, params, result = head.groups()
            body = src[head.end():headers[i + 1].start() if i + 1 < len(headers) else len(src)]
            body = body.split('\n{', 1)[1] if pruv else body.split('{', 1)[1]
            flow = re.findall(r'\b(?:if|match|while|break|return)\b', body)
            if pruv:
                alloc_map = {'vec_new': 'new_vec', 'vec_push': 'push_vec', 'string_with_capacity': 'new_string',
                             'string_push_str': 'push_str', 'string_push_char': 'push_char', 'string_from': 'own_text'}
                operations = re.findall(r'\b(?:vec_new|vec_push|string_with_capacity|string_push_str|string_push_char|string_from)\b', body)
            else:
                alloc_map = {'Vec::new': 'new_vec', '.push': 'push_vec', 'String::with_capacity': 'new_string',
                             '.push_str': 'push_str', 'out.push': 'push_char', '.to_string': 'own_text'}
                operations = re.findall(r"Vec::new|String::with_capacity|out\.push(?=\((?:'_|c as char))|\.push_str|\.push|\.to_string", body)
            allocations = [alloc_map[op] for op in operations]
            functions.append((name, bool(visible), normalize(params).rstrip(','), result, flow, allocations))
        types = [(kind, name, normalize(body).rstrip(','))
                 for kind, name, body in re.findall(r'^pub (enum|struct) (\w+)\s*\{([^}]*)}', src, re.M)]
        return functions, types

    hand = shapes(HAND.read_text(), False)
    pruv = shapes(ROOT.read_text(), True)
    diffs = 0
    for hand_items, pruv_items in zip(hand, pruv):
        for a, b in zip_longest(hand_items, pruv_items):
            if a != b:
                print(f'  hand {a}\n  pruv {b}')
                diffs += 1
    print(f'structure diff vs hand: {diffs} ({len(pruv[0])} functions, {len(pruv[1])} types; signatures, flow, allocations)')
    return bool(diffs)


failed = run_structure()
if args.only == 'structure':
    sys.exit(int(failed))
g, run = c.configure(WORK)
if args.only in (None, 'cases', 'mutants'):
    cases, expect = judged_cases()
    if args.only in (None, 'cases'):
        failed |= run_cases(cases, expect)
    if args.only in (None, 'mutants'):
        failed |= run_mutants(cases, expect)
if args.only in (None, 'perf'):
    failed |= run_perf()
sys.exit(int(failed))
