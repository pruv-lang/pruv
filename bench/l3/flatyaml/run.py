"""LMAP-BF runner: generated cases (boundaries + random) judged by Node on the Lair source at 7afd7290, hand Rust and
Pruv compared on rs/rust and rs/llvm (every entry runs on both); mutants of root.pruv; perf cells (M/L) against hand.
usage: run.py [--only cases|mutants|perf|hand] [--seed N] [--random N] [--rounds N] [--cells ...] [--lair-copy DIR]
`--only hand` judges the hand alone (the hand built as both harness lanes), for use before root.pruv builds."""
import os
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, json, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = '7afd7290'
SOURCE = 'src/backend/migrate/other-tool-rules.ts'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf', 'hand'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=2000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--cells', default='parse:M,parse:L,split:M,split:L,points:M,points:L',
                help='perf cells: parse / split (M 2 KB, L 1 MB with 10,000 keys and a 10,000-item block list), '
                     'points (M 1 path, L 10,000 paths)')
ap.add_argument('--lair-copy', help=f'a folder holding {SOURCE} at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/flatyaml.rs'

# The judged lines of SOURCE at LAIR_COMMIT, in order: (first line, last line, sha256 of the lines joined by '\n').
# Each range is asserted by number and hash, so a different file cannot pass. classify / triggerClass / collect* /
# walk* / addFile / userBase are not ported. The private pieces are exported by one appended line (EXPORTS).
RANGES = [
    (23, 23, '0710b4abe6074c0ae998bb8c0421bd15fce6ad71fda7f7931501de62f4331c38'),    # TREE_DEPTH (used by RULE_PLACES)
    (29, 29, '64c7d7673ef9b48e257f8803da472917460cb117ba9c63ba9ec975f36a874a2b'),    # DETAIL_LIMIT
    (39, 61, '1202c41f9da91da3077db01372997786555ae354db7ded7f9ecc6fbe53f4933e'),    # RuleJudge .. RulePlace types
    (63, 64, '2804d6224cf8fcabe9db4f52230fead9a4d7e71de09646381e9ef6faf4b6d28f'),    # MD, MD_TXT
    (73, 104, '358bea882fee4e05b892fea0550cb5e73e9680fa22f31096c788db44525ab02f'),   # RULE_PLACES
    (106, 126, '28fc124371d4970909c29aec062f1afb7e918bcbadc8fa273178d02dc304aab0'),  # lowerLast .. pointsAtToolRule
    (128, 245, 'e834e8f0b76927f20cc17e910ce09923aeba1c0015e3322615bfe0a299914a80'),  # FrontValue .. splitFrontmatter
    (251, 261, '5e00883b41522817ad1c667213ec3d64a02ba80465746011010075c885cf6a1e'),  # textOf, listOf, flagOf, detailOf
    (470, 474, 'a228a12ecf12e3d876212c6a091912a4d1807af72d8cd084ca42fbf49a8a282b'),  # aiderReads
]
EXPORTS = ('export { splitInline, stripComment, scalar, detailOf, aiderReads, textOf, listOf, flagOf, lowerLast, '
           'RULE_FILE_NAMES, RULE_FILE_PREFIXES, RULE_DIR_FRAGMENTS, RULE_DIR_PREFIXES };')

# kd1.ts (README KD-1): `trim()`, `trimStart()` and `\s` of the ASCII white space only (JS also has NBSP, U+2028, BOM,
# U+3000, ...). kd12.ts: kd1.ts and KD-2: ASCII `toLowerCase()`. spec.ts: kd12.ts and KD-3: `values` has no prototype,
# so a `__proto__` key is a plain key (on `{}` it sets the prototype and is not an own key). (old, new, count) edits.
WS = r'[\t\n\v\f\r ]'
KD1_EDITS = [
    ('.trim()', rf".replace(/^{WS}+|{WS}+$/g, '')", 11),
    ('.trimStart()', rf".replace(/^{WS}+/, '')", 2),
    (r'\s', WS, 7),
]
KD2_EDITS = [('.toLowerCase()', '.replace(/[A-Z]+/g, c => c.toLowerCase())', 5)]
# a regex edit: (pattern, replacement, hit count)
KD3_EDITS = [(r'(\bvalues\b[^=\n]*= )\{\};', r'\1Object.create(null);', 1)]


def source_text():
    if args.lair_copy:
        return (Path(args.lair_copy) / SOURCE).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{SOURCE}'], capture_output=True, text=True,
                          check=True).stdout


def lair_copy():
    """lair.ts (the judged lines as of LAIR_COMMIT + EXPORTS), kd1.ts, kd12.ts, spec.ts"""
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    lines = source_text().split('\n')
    parts, count = [], 0
    for a, b, h in RANGES:
        w = '\n'.join(lines[a - 1:b])
        assert hashlib.sha256(w.encode()).hexdigest() == h, (a, b)
        parts.append(w)
        count += b - a + 1
    print(f'source: {count} lines in {len(RANGES)} ranges of {SOURCE} match {LAIR_COMMIT} (number, sha256)')
    s = '\n\n'.join(parts) + '\n\n' + EXPORTS + '\n'
    (dst / 'lair.ts').write_text(s)
    for name, edits in (('kd1.ts', KD1_EDITS), ('kd12.ts', KD2_EDITS)):
        for old, new, count in edits:
            assert s.count(old) == count, (old, s.count(old))
            s = s.replace(old, new)
        (dst / name).write_text(s)
    for pattern, new, count in KD3_EDITS:
        s, hits = re.subn(pattern, new, s)
        assert hits == count, (pattern, hits)
    (dst / 'spec.ts').write_text(s)
    return dst


# ---------------------------------------------------------------- cases
def hx(s):
    return s.encode('utf-8').hex() or '-'


def recipe(chunks):
    """a text as (piece, count) chunks -> the case form `<hex>*<count>` joined by `,` (harness.rs text_of)"""
    chunks = [(p, k) for p, k in chunks if p and k]
    return ','.join(f'{hx(p)}*{k}' for p, k in chunks) or '-'


def one(s):
    return recipe([(s, 1)])


E = '😀'
LS, PS, NB = '\u2028', '\u2029', '\u00a0'
BOM = '\ufeff'

# pointsAtToolRule: every table row, case, Windows separators, near misses, the KD-2 chars (İ lowers to i + U+0307,
# the Kelvin sign to k; no table text has a k or an i before the char after it, so nothing changes)
P_PATHS = [
    '', '/', '\\', 'a', '.cursorrules', '/x/.cursorrules', 'C:\\x\\.CursorRules', '/x/.cursorrules/', '/x/.cursorrulesx',
    '.cursor/rules/a.mdc', '/x/.cursor/rules', '/x/.cursor/rules/', '/x/.CURSOR/RULES/a', 'x\\.cursor\\rules\\a.mdc',
    '/x/.windsurf/rules/a.md', '/x/.windsurfrules', '/x/global_rules.md', '/x/GLOBAL_RULES.MD', '/x/.devin/rules/a',
    '/x/AGENTS.md', '/x/agents.md', '/x/GEMINI.md', '/x/gemini.md', '/x/copilot-instructions.md', '/x/.github/instructions/a',
    '/x/instructions/a', '/x/.aider.conf.yml', '/x/.clinerules', '/x/.clinerules/a.md', '/x/.cline/rules/a', '/x/Cline/Rules/a',
    '/x/Documents/Cline/Rules/a.md', '/x/.roo/rules/a', '/x/.roo/rules-code/a', '/x/.roo/rulesx', '/x/.roo/rule',
    '/x/.roorules', '/x/.roorules-', '/x/.roorules-code', '/x/.ROORULES-Code', '/x/a.roorules-', '/x/.roorule',
    '.roo/rules', 'roo/rules/x', '/x/.cursor\\rules/a', '/x/.wİndsurfrules', '/x/.devİn/rules/a', '/x/gemİnİ.md',
    '/x/.roorules-\u212a', '/x/.\u212aursorrules', '/x/İ/.cursorrules', '/x/\u212a/.roo/rules', '/x/.ROO/RULES',
    '/x/.cursor/rules' + E, '/x/' + E + '/.clinerules', '/x/가/.roorules', '/x/.Roo/Rules-',
]
P_SEGS = ['.cursor', 'rules', '.cursorrules', '.windsurf', '.windsurfrules', 'global_rules.md', '.devin', 'AGENTS.md',
          'GEMINI.md', '.github', 'instructions', 'copilot-instructions.md', '.clinerules', '.cline', 'Cline', 'Rules',
          '.roo', 'rules-', 'rules-code', '.roorules', '.roorules-', '.roorules-x', 'src', 'a.md', 'İ', '\u212a', E, '가',
          'x', '', 'Documents']


def p_rand(r):
    segs = [r.choice(P_SEGS) for _ in range(r.randint(0, 5))]
    segs = [s.upper() if r.random() < 0.2 else s for s in segs]
    out = ''
    for k, s in enumerate(segs):
        out += (r.choice(['/', '\\']) if k else r.choice(['', '/', 'C:\\'])) + s
    return out


# parseFlatYaml lines: key forms (ok and broken), value forms, comments, quotes, inline / block lists, block text,
# U+2028 / U+2029 (JS `.` does not match them), the KD-1 spaces, `__proto__` (KD-3)
Y_LINES = [
    'key: value', 'key:value', 'key:', 'key: ', 'key:\t', 'key:\t\tv', 'Key_1.a-b c: v', 'k : v', 'k\t: v', 'k' + NB + ': v',
    ' k: v', '1k: v', '-k: v', 'k.: v', 'k: "a # b" # c', "k: 'it''s'", 'k: "a\\"b" x', 'k: a #b', 'k: a#b', 'k: #only',
    'k:  # only', 'k: [a, b]', 'k: [a, "b, c", \'d\']', 'k: []', 'k: [ ]', 'k: [', 'k: [a, b', 'k: [a] # c',
    'k: [, a,, ]', 'k: [#x]', 'k: ["#", b # c]', 'k: [a]x', 'k: |', 'k: >+2', 'k: |-', 'k: >9', 'k: |x', 'k: ||', 'k: >-10',
    '  - item', '- item', '-item', '-', '- ', '  -  "q" # c', "- 'a, b'", '- [a]', '-\titem', '- a' + LS + 'b',
    '-' + NB + 'a', 'k: a' + LS + 'b', 'k: a' + PS, LS, 'k:' + LS, '# comment', '   # c', '', '   ', '\t', NB, '__proto__: x',
    '__proto__: [a]', '__proto__:', 'constructor: y', 'toString: z', 'read: a.md', 'read:', 'k: ' + NB + 'v' + NB,
    'k:' + NB + 'v', 'k: v\u3000', 'k: "unterminated', 'k: "a" "b"', 'k: 가나 # 주석', 'k: ' + E + ' x', 'k: a ' + NB + '#c',
    'key:: v', 'a.b: v', 'a b: v', 'a b : v', 'k: \'a\' # c', 'k: "a" #', 'k:\tv # c', 'k: v\t#c', 'k: \\"x', 'k: x\\',
    '  more text', '\tmore', ' ', 'k:\x0bv', 'k: \x0cv', 'k: v\x0b', 'k: a\x00b', 'k: [a' + LS + ']', 'k: [ "a" ]',
    '\u3000k: v', BOM + 'k: v',
]
Y_ENDS = ['\n', '\r\n', '\r', '\n\n', '\r\r\n']

Y_PINS = [
    '', '\n', BOM, BOM + 'k: v', BOM + BOM + 'k: v', 'k: v', 'k: v\n', 'k: v\r\nj: w', 'k: v\rj: w', 'k: v\n\rj: w',
    # duplicates: first position, last value; old list items go
    'k: a\nk: b', 'k:\n- x\n- y\nj: 1\nk: b', 'k: a\nj: 1\nk:\n- x', 'k:\n- x\nk:\n- y\n- z', 'k: [a, b]\nk: [c]',
    'k: [a]\nj:\n- b\nk: |\n  t', 'k:\n- a\nk:', 'a: 1\nb: 2\na:\n  - x\nb: [y]\na: z',
    # block lists
    'k:\n  - a\n  - "b # c" # d\n\n  # note\n  - c\nj: v', 'k:\n-\n- \n- x', 'k:\n  -\tx\n  -y', 'k: # c\n- a',
    'k:\n- a\n  b: c', 'k:\nj: v', 'k:\n\n\n', 'k:\n- a' + LS + 'b\n- c', 'k:\n- a\n- b',
    # block text
    'k: |\n  line one\n\n  line two\n\nj: v', 'k: >+2\n\ta\n \n  b  \n', 'k: |\nj: v', 'k: |\n\n\n', 'k: |\n x\n' + NB + 'y\nz: 1',
    'k: |\n  a\n  - b\nj: [x]', 'k: >\n  a\n  b:\n  c', 'k: |\r\n  a\r\n\r\n  b\r\n', 'k: |\r\n  a\r\n  b',
    # inline
    'k: [a, "b, c", \'d, e\', "", \'\', f]', 'k: [ ]', 'k: ["a" # c]', 'k: [a, b # c', 'k: [a, \'b # c\']',
    # broken lines
    'nested:\n  inner: 1', '  k: v', 'k v', ': v', 'k:v\nj: w',
    # __proto__ (KD-3)
    '__proto__: x\nk: v', '__proto__: [a, b]\nk: v', '__proto__:\n- a\nread: b', 'k: v\n__proto__: y\nk: w',
]


def y_rand(r):
    n = r.choice([0, 1, 2, 3, 5, 8, 15])
    s = BOM if r.random() < 0.1 else ''
    for k in range(n):
        s += r.choice(Y_LINES)
        if k < n - 1 or r.random() < 0.5:
            s += r.choice(Y_ENDS)
    return s


S_PINS = [
    '', '---', '---\n', '---\n---', '---\n---\n', '---\n...', '---\n...\n', '---\nk: v\n---\nbody', '---\r\nk: v\r\n---\r\nbody',
    '---\rk: v\r---\rbody', '--- \t\nk: v\n... \t\nbody', '---x\nk: v\n---\n', '----\nk: v\n---\n', ' ---\nk: v\n---\n',
    BOM + '---\nk: v\n---\nb', BOM + BOM + '---\nk: v\n---\nb', BOM + 'no front', 'no front\n---\n', '---\nk: v\n--- x\nj: w\n---\nbody',
    '---\nk: v\n---  \r\nb', '---\nk: v\n.... \nj: w\n...', '---\nk: v\n---', '---\r\r---', '---\r\n---', '---\n\n---\n',
    '---\nk: v\n-- -\n', '---\nk: v\n --- \n---\n', '---\nk: v\n---\n---\n', '---\n' + BOM + 'k: v\n---\n',
    '---\nk: v\n---' + LS + '\n---\nb', '---\nk: v\nnested:\n  x: 1\n---\nbody', '---\n__proto__: a\nread: b\n---\n',
    '---\t\t\nk: [a, b]\n...\r\n\r\nbody\r\n', '---\nk: |\n  a\n---\nbody', '---\nk: |\n  a\n  ---\nb: c\n---\n',
]
S_DELIMS = ['---', '...', '--- ', '---\t', '-- ', '----', ' ---', '..', '...x']


def s_rand(r):
    s = BOM if r.random() < 0.15 else ''
    if r.random() < 0.9:
        s += r.choice(['---', '--- ', '---\t', '----', '-- ']) + r.choice(Y_ENDS[:3])
    s += y_rand(r)
    if r.random() < 0.85:
        s += r.choice(Y_ENDS[:3] + ['']) + r.choice(S_DELIMS) + r.choice(Y_ENDS[:3] + [''])
    if r.random() < 0.6:
        s += y_rand(r)
    return s


A_PINS = [
    '', 'read: a.md', 'read: [a, b]', 'read:\n  - a\n  - b', 'read:', 'read: ""', "read: ''", 'read: [a, "", b]',
    'read:\n- ""\n- x', 'read: a\nread: [b]', 'read: [a]\nread: b', 'read:\n- a\nread:', 'Read: a', 'READ: a',
    '__proto__: x\nread: y', '__proto__: [read]\nk: v', 'read: |\n  a\n  b', 'read : x', 'read: [ ]', 'read: "a" # c',
    'model: x\nread:\n  - CONVENTIONS.md\n  - "docs/a b.md"\nauto-commits: false', BOM + 'read: x', 'reads: x', 'read.x: y',
]


def a_rand(r):
    s = y_rand(r)
    for _ in range(r.randint(1, 2)):
        lines = s.split('\n')
        at = r.randint(0, len(lines))
        lines.insert(at, r.choice(['read: a.md', 'read:', 'read: [x, "y"]', 'read:\n- p\n- q', 'read: |\n  t']))
        s = '\n'.join(lines)
    return s


# value fns: (kind, text, items); kind -1 undefined, 0 text, 1 list
V_TEXTS = ['', ' ', 'true', 'TRUE', ' True ', 'tRuE\n', 'trué', 'true' + NB, NB + 'true', 'truex', 'false', 'tru',
           'x\x00y\x01\x1fz\x7f', '\x80\x9f', '\t\n a \r\n', 'a' * 199, 'a' * 200, 'a' * 201, 'a' * 250, E * 199, E * 200,
           E * 201, 'é' * 199 + E * 5, '가' * 300, ' ' * 5 + 'a' * 200 + ' ' * 5, ('ab\x00\x01' * 70), '\x00' * 5,
           '\x00a\x00', 'x' + '\x00' * 3 + 'y', NB * 3, '\u3000x\u3000', 'a' * 198 + '\x00\x00\x00b', '\x7f', BOM + 'true']
V_ITEMS = [[], [''], ['', ''], ['a'], ['a', ''], ['a', 'b'], [' a ', 'b\n'], ['abc'] * 80, [E * 3] * 100, ['\x00'] * 3,
           [' ', ' '], ['true'], ['a' * 199, 'b'], ['a' * 198], [E * 198, 'x'], ['é'] * 101, ['\x1f', 'x', '\x7f']]


def v_case(kind, text, items):
    return {'p': 'V', 'kind': kind, 'text': one(text), 'items': [one(x) for x in items]}


C_TEXTS = [
    '', 'a', 'a,b', '"a,b",c', "'a,b',c", '"a\',b",c', 'a"b,c"', ',', ',,', ' "x" ', '"x', "'x'", '"a\\"b"', '"a" # c',
    'a #c', 'a#c', '#c', ' #c', '\t#c', NB + '#c', 'a' + NB + '#c', '"#"', 'x "#" # y', '["a", "b # c"] # d', '[a,"b"#c',
    ',"a#b"', '"a\\" # c"', 'a \\" #', "'a\\' # b", E + ' # x', 'a  #', '  ', '""', "''", '"\'"', '\'"\'', 'a, "b #c", d',
    ' "a" , \'b\' ', '"a"b', "'a'b # c", 'x\u3000#y', 'a\x0b#b', '[a, \'b', '"' + E + ',x"', 'a' + LS + '#b',
]
C_ALPHA = ['a', ' ', '\t', '"', "'", ',', '#', '\\', '[', ']', NB, E, 'é', 'x y', '\r', '\x0b', '\x0c']


# Fixed cases for inputs the random generators rarely make (GAPS LMAPWXWY-T1), counted apart.
F_YAML = [
    '', BOM, 'k:', 'k:\n\n# c\n  - a\n\n  # d\n  - b\n\n# e\nj: v',
    'k: a\nj: 1\nk: b', 'k:\n- a\nj: 1\nk:\n- b\n- c', 'k:\n- a\n- b\nj: 1\nk: t', 'k: t\nj: 1\nk:\n- a\n- b',
    'k: [ ]', 'k: [a,,b]', 'k: [a', 'k: |\n\n  a\n\n  b\n\nj: v', 'k: >-\n  a\n\n\n  b\n\n', 'k: a\r\nj:\r\n- b\r\n', 'k: a\rj:\r- b\r',
]
F_SPLIT = ['---\nk: v\n...\nbody', '---\nk: v\n---', '---\nk: v\n...', '---\nk: v\nbody', '---\nk: v\n']
F_AIDER = ['read: a.md', 'read:\n- a\n- b', "read: ''", 'model: x']


def fixed_cases():
    out = [{'p': 'Y', 'text': one(t)} for t in F_YAML]
    out += [{'p': 'S', 'text': one(t)} for t in F_SPLIT]
    out += [{'p': 'A', 'text': one(t)} for t in F_AIDER]
    out += [v_case(0, ch * n, []) for ch in ('a', 'é', E) for n in (199, 200, 201)]
    return out


def gen_cases():
    r = random.Random(args.seed)
    cases = [{'p': 'L'}]
    cases += [{'p': 'P', 'text': one(t)} for t in P_PATHS]
    cases += [{'p': 'Y', 'text': one(t)} for t in Y_PINS + Y_LINES]
    cases += [{'p': 'S', 'text': one(t)} for t in S_PINS]
    cases += [{'p': 'A', 'text': one(t)} for t in A_PINS]
    for kind in (-1, 0):
        cases += [v_case(kind, t, []) for t in V_TEXTS]
    cases += [v_case(1, '', items) for items in V_ITEMS]
    cases += [{'p': 'C', 'text': one(t)} for t in C_TEXTS]
    cases += fixed_cases()
    for _ in range(args.random):
        k = r.random()
        if k < 0.15:
            cases.append({'p': 'P', 'text': one(p_rand(r))})
        elif k < 0.45:
            cases.append({'p': 'Y', 'text': one(y_rand(r))})
        elif k < 0.65:
            cases.append({'p': 'S', 'text': one(s_rand(r))})
        elif k < 0.75:
            cases.append({'p': 'A', 'text': one(a_rand(r))})
        elif k < 0.88:
            kind = r.choice([-1, 0, 1])
            pool = V_TEXTS + C_TEXTS
            items = [r.choice(pool) for _ in range(r.choice([0, 1, 2, 3, 10, 70]))] if kind == 1 else []
            cases.append(v_case(kind, r.choice(pool) if kind == 0 else '', items))
        else:
            cases.append({'p': 'C', 'text': one(''.join(r.choice(C_ALPHA) for _ in range(r.randint(0, 12))))})
    return cases


def harness_line(cs):
    p = cs['p']
    t = [p]
    if p == 'V':
        t += [str(cs['kind']), cs['text'], str(len(cs['items']))] + cs['items']
    elif p != 'L':
        t += [cs['text']]
    return ' '.join(t)


def manifest(root):
    """pruvc wants the manifest's root to be the input file, so a copied root.pruv gets its own pruv.json."""
    root = Path(root)
    if root == ROOT:
        return MANIFEST
    m = root.parent / 'pruv.json'
    m.write_text(json.dumps({**json.loads(MANIFEST.read_text()), 'root': root.name}))
    return m


def build(backend, tag, root=None):
    """root: optional mutant root.pruv; backend 'hand' builds the hand as both lanes. Returns (exe, err)."""
    out = WORK / tag
    out.mkdir(exist_ok=True)
    if backend == 'hand':
        sol = {'rs': str(HAND), 'll': None}
    else:
        root = root or ROOT
        sol = g.compile_pruv('rs', str(root), str(out), backend, ['--manifest', str(manifest(root))])
        if sol['rc']:
            return None, sol['errors'] or sol['stderr']
    extra = []
    if sol['ll']:
        extra, err = g.build_llvm_objects(sol['ll'], 'flatyaml', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    text = (HERE / 'harness.rs').read_text()
    if backend == 'hand':
        # no Pruv module: the hand is both lanes
        for old, new in (('#[path = "@SOL@"] mod sol;\n', ''), ('case!(sol, line)', 'case!(hand, line)'),
                         ('lanes!(sol, ', 'lanes!(hand, ')):
            assert text.count(old) == 1, old
            text = text.replace(old, new)
    harness.write_text(text.replace('@SOL@', sol['rs']).replace('@HAND@', str(HAND)))
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-3000:])
    return exe, None


def judged_cases():
    cases = gen_cases()
    (WORK / 'cases.json').write_text(json.dumps(cases))
    lair = lair_copy()
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.json')], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    expect = p.stdout.split('\n')[:-1]
    assert len(expect) == len(cases), (len(expect), len(cases))
    (WORK / 'cases.txt').write_text('\n'.join(harness_line(cs) for cs in cases) + '\n')
    return cases, expect


def compare(exe, cases, expect, lanes=('hand', 'pruv')):
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=1200)
    if p.returncode:
        return None, p.stderr[-500:]
    got = p.stdout.split('\n')[:-1]
    assert len(got) == len(cases)
    diffs, kd = [], []
    for cs, e, line in zip(cases, expect, got):
        h, s = line.split('\t')
        ts, kd1, kd12, want = e.split('\t')
        for name, a, b in (('KD-1', ts, kd1), ('KD-2', kd1, kd12), ('KD-3', kd12, want)):
            if a != b:
                kd.append(f"{name}:{cs['p']}")
        res = {'hand': h, 'pruv': s}
        for lane in lanes:
            if res[lane] != want:
                diffs.append((lane, cs, want, res[lane]))
    return (diffs, kd), None


def show_text(cs):
    def dec(rc):
        if rc == '-':
            return ''
        return ''.join(bytes.fromhex(h).decode() * int(k) for h, k in (x.split('*') for x in rc.split(',')))
    d = dict(cs)
    for f in ('text',):
        if f in d:
            d[f] = dec(d[f])
    if 'items' in d:
        d['items'] = [dec(x) for x in d['items']]
    return json.dumps(d, ensure_ascii=False)[:300]


def run_cases(cases, expect, backends):
    failed = False
    for backend in backends:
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
        print(f'rs/{backend}: {len(cases)} cases ({len(fixed_cases())} fixed) {per}, {len(diffs)} unexplained differences {by}; '
              f'TS != spec cells judged by the KD rows: {kinds}')
        for lane, cs, want, got in diffs[:12]:
            print('  DIFF', lane, show_text(cs), '\n    want', want[:300], '\n    got ', got[:300])
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits of root.pruv)
# Each `old` must occur exactly once in root.pruv; run_mutants prints an entry whose `old` is not found exactly once as
# PENDING and fails the run.
MUTANTS = [
    ('space_set', 'return b == 32 || (b >= 9 && b <= 13);', 'return b == 32 || (b >= 9 && b <= 12);'),
    ('upper_set', 'return b >= 65 && b <= 90;', 'return b >= 66 && b <= 90;'),
    ('key_first', '|| (c >= 97 && c <= 122) || c == 95', '|| (c >= 97 && c <= 122)'),
    ('key_char_space', '|| c == 46 || c == 45 || c == 32', '|| c == 46 || c == 45'),
    ('value_tab', 'if line[v] != 32 && line[v] != 9 {', 'if line[v] != 32 {'),
    ('line_sep', 's[k + 2] == 168 || s[k + 2] == 169', 's[k + 2] == 168'),
    ('strip_hash_space', 'c == 35 && (k == 0 || is_space(raw[k - 1]))', 'c == 35'),
    ('strip_escape', 'if c == 92 && quote == 34 {', 'if c == 92 {'),
    ('strip_last', '(last == 0 || last == 91 || last == 44)', '(last == 0 || last == 91)'),
    ('scalar_cut', 'while k + 1 < len(value)', 'while k + 2 < len(value)'),
    ('block_digit', 'head[p] >= 48 && head[p] <= 57', 'head[p] >= 48 && head[p] <= 56'),
    ('block_indent', 'if a < len(line) && !is_space(u8(line[0])) {', 'if a < len(line) && !is_space(line[a]) {'),
    ('crlf_line', 'if k + 1 < len(t) && t[k + 1] == 10 {', 'if k + 1 < len(t) && t[k + 1] == 13 {'),
    ('bom_byte', 's[0] == 239', 's[0] == 238'),
    ('close_dots', '(c == 45 || c == 46) &&', '(c == 45) &&'),
    ('close_first', 'if p == rest {', 'if p != rest {'),
    ('detail_200', 'ensures result == 200\n{\n  return 200;', 'ensures result == 200\n{\n  return 199;'),
    ('inline_empty', 'if len(item) > 0 {', 'if len(item) >= 0 {'),
    ('roo_prefix', '".roorules-"', '".roorule-"'),
    # a repeated key keeps the first value
    ('dup_first', 'Some(slot) => { slot.value = move value; }', 'Some(slot) => {}'),
    # a repeated key is pushed as a new entry
    ('dup_push', '  match find_key(f.values, key) {\n', '  let none: Option<usize> = None;\n  match none {\n'),
    # list_of / aider_reads keep the '' items of a list
    ('list_empty_item', 'if text_len(vec_get::<String>(items, i64(q))) > 0 {', 'if text_len(vec_get::<String>(items, i64(q))) >= 0 {'),
    # aider_reads gives [''] for an empty text value
    ('aider_text_empty', 'ValueKind::Text => { return one_text(replace(inout slot.value.text, string_new())); }',
     "ValueKind::Text => {\n              let mut all: Vec<String> = vec_new::<String>();\n"
     "              all = vec_push::<String>(move all, replace(inout slot.value.text, string_new()));\n"
     "              return move all;\n            }"),
]


def run_mutants(cases, expect):
    mdir = WORK / 'mutants'
    mdir.mkdir(exist_ok=True)
    results = []
    src = ROOT.read_text()
    for name, old, new in MUTANTS:
        if src.count(old) != 1:
            print(f'mutant {name}: PENDING (`old` found {src.count(old)} times in root.pruv)', flush=True)
            results.append({'mutant': name, 'status': 'pending'})
            continue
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
    return any(r['status'] in ('SURVIVED', 'pending') for r in results)


# ---------------------------------------------------------------- perf
def memory(exe, cell, lane):
    """allocations and peak heap of one lane round, and the max RSS (KB) of that process"""
    p = subprocess.Popen([str(exe), 'mem', cell, lane], stdout=subprocess.PIPE, text=True)
    out = p.stdout.read()
    _, status, usage = os.wait4(p.pid, 0)
    p.returncode = os.waitstatus_to_exitcode(status)
    assert p.returncode == 0, (cell, lane, p.returncode)
    rss = usage.ru_maxrss // 1024 if sys.platform == 'darwin' else usage.ru_maxrss
    return {**json.loads(out), 'rss_kb': rss}


def run_perf(backends):
    for backend in backends:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); continue
        rows = {}
        for cell in args.cells.split(','):
            p = subprocess.run([str(exe), 'perf', str(args.rounds), cell], capture_output=True, text=True, timeout=3600)
            if p.returncode:
                print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); break
            for line in p.stdout.splitlines():
                j = json.loads(line)
                rows[(j['lane'], j['n'])] = j
        print(f'\nrs/{backend} perf (median ns per call over {args.rounds} alternating rounds; ratio = Pruv / hand; Pruv/hand '
              f'allocs per round, peak heap bytes, max RSS KB)')
        for (lane, n), j in rows.items():
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                mp, mh = memory(exe, n, lane), memory(exe, n, lane[:-5] + '_hand')
                print(f"  {lane[:-5]:<7} {n:<10} pruv {j['per_call_ns']:>14} hand {h['per_call_ns']:>14} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {mp['allocs']}/{mh['allocs']} "
                      f"heap {mp['peak_heap']}/{mh['peak_heap']} rss {mp['rss_kb']}/{mh['rss_kb']}"
                      f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}", flush=True)


def check_structure():
    """root.pruv against the hand: the same fns and the same types (structs / enums with their member names) in file
    order, and per fn the same count of loops, vector reservations and pushes (vector elements and single chars). One listed difference: the hand's
    `enum FrontValue { Text(String), List(Vec<String>) }` is `enum ValueKind` + `struct FrontValue` in root.pruv (a
    payload enum cannot hold `Vec<String>`, GAPS LMAPPLAN212-G1)."""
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
    listed_hand = [('enum', 'FrontValue', ('Text(String)', 'List(Vec<String>)'))]
    listed_root = [('enum', 'ValueKind', ('Text', 'List')), ('struct', 'FrontValue', ('kind', 'text', 'items'))]
    listed = all(t in ht for t in listed_hand) and all(t in rt for t in listed_root)
    if not listed or [t for t in ht if t not in listed_hand] != [t for t in rt if t not in listed_root]:
        diffs += 1
        print(f'types differ: hand {ht}\n  root {rt}')
    for name in hf:
        if name not in rf:
            continue
        h = tuple(len(re.findall(p, body(hand, name))) for p in (r'\b(?:while|for) ', r'Vec::with_capacity\(', r'\.push\('))
        r = tuple(len(re.findall(p, body(root, name))) for p in (r'\b(?:while|for) ', r'vec_reserve::', r'vec_push::|string_push_char\('))
        if h != r:
            diffs += 1
            print(f'  {name}: hand loops/reservations/pushes {h}, root {r}')
    print(f'structure diff vs hand: {diffs} ({len(hf)} fns, {len(rt)} types; listed: FrontValue / ValueKind, LMAPPLAN212-G1)')
    return bool(diffs)


BACKENDS = [b for _, b in c.PAIRS]
if args.only == 'hand':
    cases, expect = judged_cases()
    sys.exit(1 if run_cases(cases, expect, ['hand']) else 0)
failed = check_structure()
if args.only in (None, 'cases', 'mutants'):
    cases, expect = judged_cases()
    if args.only in (None, 'cases'):
        failed |= run_cases(cases, expect, BACKENDS)
    if args.only in (None, 'mutants'):
        failed |= run_mutants(cases, expect)
if args.only in (None, 'perf'):
    run_perf(BACKENDS)
sys.exit(1 if failed else 0)
