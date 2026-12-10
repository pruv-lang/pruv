"""LMAP-BH runner: generated cases (boundaries + random) judged by Node on the Lair source at dc75b4738, hand Rust and
Pruv compared on rs/rust and rs/llvm (every entry runs on both); mutants of root.pruv; perf cells (M/L) against hand.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--cells ...] [--lair-copy DIR]"""
import os
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, json, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = 'dc75b4738'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=4000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--cells', default='paths:10,paths:10000,npm:200,npm:65536,brew:200,brew:65536,grok:4096,grok:1048576',
                help='perf cells: paths:<count> (norm / inside / contains / same; M 10, L 10,000), npm:<bytes> and '
                     'brew:<bytes> (M 200, L 64 KB), grok:<bytes> (M 4 KB, L 1 MB)')
ap.add_argument('--lair-copy', help='a folder holding src/backend/engine-source.ts at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/enginesrc.rs'

# The judged lines are cut from src/backend/engine-source.ts at LAIR_COMMIT by number (RANGES, each asserted by its
# full sha256); the file holds no Lair text. Not ported: the host IO reads, pathWith (LG-16), guide, officialCommand,
# the Grok record readers and classify / resolve (README). Only parseGrokCli is exported by Lair, so lair.ts appends
# one export line (EXPORTS).
SRC = 'src/backend/engine-source.ts'
EXPORTS = 'export { norm, inside, contains, same, unsetOr, npmRoot, brewCask, quoteForCommand };'
# kd3.ts: README KD-3, `toLowerCase()` that leaves `İ` (U+0130, which JS lowers to two units `i̇`) as it is, so the
# npmRoot / brewCask offsets found in the lowered text name the same place in `real`. kd1.ts: kd3.ts and KD-1, `trim()`
# and `\s` of ASCII white space only. spec.ts: kd1.ts and KD-2, `toLowerCase()` of A-Z only.
LOWER = '.toLowerCase()'
KD3_LOWER = ".split('\\u0130').map(p => p.toLowerCase()).join('\\u0130')"
WS = r'[\t\n\v\f\r ]'
KD3_EDITS = [(LOWER, KD3_LOWER, 5)]
KD1_EDITS = [('.trim()', rf".replace(/^{WS}+|{WS}+$/g, '')", 3), (r'[^#\s]', r'[^#\t\n\v\f\r ]', 1), (r'\s', WS, 9)]
KD2_EDITS = [('p => p.toLowerCase()', 'p => p.replace(/[A-Z]+/g, c => c.toLowerCase())', 5)]

# (first line, last line, sha256 of those lines joined by '\n', no trailing newline)
RANGES = [
    (65, 76, 'c62d535b13d74185886da4f1d9e8fcee004ff5c0a2522a93d4a9a97ae8f90b89'),    # NPM_PACKAGES
    (84, 88, '20fc8531b0de1838fcb21d25167adecfcdbdeeeaddb0876f314d5c64454de92f'),    # norm
    (90, 92, 'd215702f6259ae81d3ae5b2d9e0186ae59caa2a12665d42d6c34719ca1b020b0'),    # inside
    (94, 96, '384fd09fd5bdc464ac86dac90bb1515c018e8c210164a8d5e2098905e8cedcb2'),    # contains
    (98, 100, '3cf596f8540b16488732bcd94b672f63afadaba2e61adee6bd4db442837895a8'),   # same
    (102, 106, '561ed59a1642275ecb6472653c987cd1922ccf075a7fdc295087f367bf03e734'),  # unsetOr
    (117, 134, 'b9e23f4205c183554fc6e286d84c86e1a227194030984a31b75c68a12a67fa42'),  # npmRoot
    (136, 145, '4c1852bece5f1626991d4f96e77d2fb983a454d6ebf1011c87ccb56852e0cc9c'),  # brewCask
    (147, 151, '47b5c17c0688fce49cc69fbd45b8532bf933d91b6c459afd779700d9594116a7'),  # quoteForCommand
    (180, 208, '835a647b02bcd7000cc889ee2a3b07981fea78b99096b1b766cb879e4b9d1f99'),  # parseGrokCli
]


def source_text(path):
    if args.lair_copy:
        return (Path(args.lair_copy) / path).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{path}'], capture_output=True, text=True,
                          check=True).stdout


def lair_copy():
    """lair.ts (the judged lines as of LAIR_COMMIT + EXPORTS), kd3.ts, kd1.ts, spec.ts (each the one before + edits)"""
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    lines = source_text(SRC).split('\n')
    pieces = []
    for first, last, want in RANGES:
        piece = '\n'.join(lines[first - 1:last])
        got = hashlib.sha256(piece.encode()).hexdigest()
        assert got == want, (SRC, first, last, got)
        pieces.append(piece)
    print(f'source: {LAIR_COMMIT} {SRC} {sum(l - f + 1 for f, l, _ in RANGES)} lines in {len(RANGES)} ranges')
    s = '\n\n'.join(pieces) + '\n\n' + EXPORTS + '\n'
    (dst / 'lair.ts').write_text(s)
    for name, edits in (('kd3.ts', KD3_EDITS), ('kd1.ts', KD1_EDITS), ('spec.ts', KD2_EDITS)):
        for old, new, k in edits:
            assert s.count(old) == k, (name, old, s.count(old))
            s = s.replace(old, new)
        (dst / name).write_text(s)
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


DOTI, KELVIN = '\u0130', '\u212a'
# paths: empty, lone and runs of `/`, trailing runs, `\` forms, case, non-ASCII (é, İ, Kelvin K, Greek), spaces
PATHS = ['', '/', '//', '///', 'a', 'a/', 'a//', '/a', '/a/', '/a//', '/Users/me/a', '/Users/me/a/', '/Users/Me/A',
         '/users/me/a', 'C:\\Users\\Me', 'c:/users/me', 'C:\\Users\\Me\\', 'C:/Users/me//', '\\', '\\\\', '\\/', '/\\',
         'é', 'é/', 'éé//', f'/{DOTI}/x', DOTI, f'{DOTI}/', f'/{KELVIN}', KELVIN, '/ΑΣ', '/ασ', '\\a\\', ' /a ', '/a/b/c',
         '/a/bc', '/ab', '/A/B', '/a/b', 'C:', 'c:\\', '/Users/me/a/b', '/Users/me/ab', 'C:\\Users\\Me\\X', '/x/node_modules/y']
PIECES_C = ['', '/', '//', 'a', '/a', 'a/', '/a/', 'A', 'node_modules', '/node_modules/', 'Users', 'me/a', 'Me/A',
            DOTI, 'b/c', 'K', 'k', KELVIN, 'é', 'users\\me', ' a']
VALUES_U = ['u', '', ' ', '\t\n', ' /a ', '/a', '/a/', '/A', '\u00a0/a', '\u3000', '\u2028', '\ufeff/a\ufeff', ' \r\n',
            'C:\\Users\\Me ', 'c:/users/me']
NPM_NAMES = ['/node_modules/@anthropic-ai/claude-code', '/node_modules/@openai/codex', '/node_modules/@xai-official/grok',
             '/node_modules/opencode-ai', '/node_modules/@qwen-code/qwen-code', '/node_modules/@google/gemini-cli',
             '/node_modules/@github/copilot']
NPM_PRE = ['', '/usr/lib', 'C:\\Users\\Me\\AppData\\Roaming\\npm', f'/{DOTI}', f'/x/{DOTI}{DOTI}', '/Ä', '/a/node_modules/b']
NPM_POST = ['', '/', '\\', '/bin/x.js', '\\bin\\x.js', 'x', '-old', '/node_modules/@openai/codex', '//', '/lib/node_modules/@openai/codex/bin']


def npm_variants(name):
    """the needle as is, upper-cased, with `\\` for `/`, Kelvin K for k (KD-2) and İ in it"""
    out = [name, name.upper(), name.replace('/', '\\'), name.replace('/', '\\').upper(), name[:-1]]
    if 'k' in name:
        out.append(name.replace('k', KELVIN))
    return out


BREW = ['/opt/homebrew/Caskroom/codex/1.0/codex', '/Caskroom/codex/x', 'x/caskroom/claude-code/1',
        'x/Caskroom/claude-code@latest/2', f'/{DOTI}/Caskroom/codex/x', f'/{DOTI}{DOTI}/caskroom/antigravity-cli/a',
        f'/a/Cas{KELVIN}room/codex/x', 'C:\\Homebrew\\Caskroom\\codex\\x', 'c:/homebrew/CASKROOM/CODEX/x',
        '/a/caskroom/codex', '/a/caskroom/codex/', '/a/caskroom/codex//', '/a/caskroom/antigravity-cli/x',
        '/a/caskroom/claude-code@latest/x/caskroom/claude-code/y', '/a/caskroom/codexx/y', 'a/caskroom/codex/b',
        '/caskroom/codex/', '//caskroom/codex/', '/a/caskroom/claude-code@latest', '/é/Caskroom/codex/é', '']
QUOTES = ['', 'a', 'a b', "it's", 'a"b', 'C:\\x', 'C:\\Program Files\\x', '@%+=:,./-_', 'Az09', '~', 'é', "''", '""',
          '$HOME', 'a\nb', '\\', "a'b'c", 'a"b"c', '-', ' ', '\t', '[x]', 'a;b', '가나', '😀', "\\'", '\\"']
# parseGrokCli lines: headers (bare, quoted, spaced, commented, broken), keys in each form, the brief's judge cases,
# values quoted / bare / commented / empty, line ends (\r, U+2028, U+2029) and the KD-1 spaces
G_LINES = ['[cli]', '["cli"]', "['cli']", '[ cli ]', '[cli] # c', '[cli]#c', '[cli] x', '[cli]]', '[[cli]]', '[cli.x]',
           '[ "cli" . x ]', '["cli".x]', '[cli', '[]', '[ ]', '[other]', '[clix]', '["cli]', '[cli] #\u2028x',
           '[cli]\u00a0', 'installer = "npm"', "installer = 'brew'", 'installer = npm', 'installer=npm', '"installer" = x',
           "'installer' = y", '"installer = x', 'installer = ', 'installer', 'installers = x', 'installer = # c',
           'channel = stable', 'channel = "beta"', "'channel'='dev'", 'channel =', 'channel = # c', 'channel = ""',
           "channel = ''", 'channel = a b  # c', 'channel = "x" # y', "channel = 'x'trail", 'channel = "x" y',
           'channel = "x', 'channel = x#y', 'channel = \u00a0x', 'channel = x\u00a0', 'channel =\u2028x',
           'channel = x\u2029', 'channel = x\ry', 'channel \t=\t x', 'channel = \tstable\t', 'channel = #',
           'cli.channel = x', 'cli . channel = x', '"cli".\'channel\' = x', 'cli.channels = x', 'cli.channel-x = x',
           'cli.channelé = x', 'cli = { channel = "x" }', 'cli={', 'cli = x', 'cli.installer = x', 'clix.channel = 1',
           '# channel = x', '', ' ', '\t', 'channel = x # \u2028', 'channel = 가나', 'installer = 😀']
G_TEXTS = ['', '\n', '\r\n', '[cli]\nchannel = stable', '[cli]\r\nchannel = stable\r\n', '[cli]\n\rchannel = x',
           '[cli]\nchannel = a\nchannel = b', '[cli]\nchannel =\nchannel = b', '[cli]\nchannel = b\nchannel =',
           '[cli]\ninstaller = "a"\n[x]\ninstaller = b', 'channel = x\n[cli]\nchannel = y', '[cli]\n[cli]\nchannel = z',
           '[x]\ncli.channel = y\n[cli]\nchannel = z', '[cli.extra]\n[cli]\nchannel = q', '[cli]\r\r\nchannel = r',
           '[cli]\u2028channel = s', '  [cli]  \n  channel = t  ', '[cli]\ninstaller = \u00a0x\nchannel = ""']


def case(p, a, b=None, e=None, win=None):
    out = {'p': p, 'a': a if a == 'u' else one(a)}
    if b is not None:
        out['b'] = one(b)
    if e is not None:
        out['e'] = e
    if win is not None:
        out['win'] = win
    return out


def pins():
    out = []
    for w in (0, 1):
        for a in PATHS:
            out.append(case('N', a, win=w))
            out.append(case('Q', a, win=w))
            for b in ('', '/', '/a', '/Users/me', 'C:\\Users\\Me', 'c:/users', a, a + '/', a.upper(), a + '/x'):
                out.append(case('I', a, b, win=w))
                out.append(case('S', a, b, win=w))
            for b in PIECES_C:
                out.append(case('C', a, b, win=w))
        for v in VALUES_U:
            for f in ('', '/a', '/A/', 'c:/users/me', '\u00a0/a'):
                out.append(case('U', v, f, win=w))
        for e in range(10):
            for name in NPM_NAMES:
                for v in npm_variants(name):
                    for pre in NPM_PRE:
                        for post in NPM_POST[:4] if pre != '' else NPM_POST:
                            out.append(case('R', pre + v + post, e=e, win=w))
            for b in BREW:
                out.append(case('B', b, e=e, win=w))
                out.append(case('B', b.upper(), e=e, win=w))
        for q in QUOTES:
            out.append(case('Q', q, win=w))
    for line in G_LINES:
        out.append(case('G', '[cli]\n' + line))
        out.append(case('G', line))
        out.append(case('G', '["cli"] # x\r\n' + line + '\r\n' + line))
    for t in G_TEXTS:
        out.append(case('G', t))
    out.append(case('G', '\n'.join(G_LINES)))
    out.append(case('G', '[cli]\n' + '\n'.join(G_LINES)))
    return out


def fixed_cases():
    """boundaries the generators rarely make, counted apart from the generated cases"""
    out = []
    for w in (0, 1):
        for a in ('', '/', 'C:\\'):
            out.append(case('N', a, win=w))
            out.append(case('Q', a, win=w))
        for a, b in (('/a/b', '/a/b'), ('/a/b/c', '/a/b/'), ('C:\\a\\b\\c', 'C:\\a\\b\\'), ('/A/B/C', '/a/b')):
            out.append(case('I', a, b, win=w))
            out.append(case('S', a, b, win=w))
        for v in ('u', '', ' \t\r\n'):
            out.append(case('U', v, '/a', win=w))
        for e in range(10):
            out.append(case('R', '/x/node_modules/@openai/codex/bin', e=e, win=w))
            out.append(case('R', '/x/node_modules/opencode-ai/bin', e=e, win=w))
            for cask in ('claude-code', 'claude-code@latest', 'codex', 'antigravity-cli'):
                out.append(case('B', f'/opt/homebrew/Caskroom/{cask}/1/x', e=e, win=w))
        out.append(case('R', '/usr/lib/codex/bin', e=1, win=w))
        out.append(case('R', '/a/node_modules/@openai/codex/node_modules/@openai/codex', e=1, win=w))
    for t in ('', '[cli]\ninstaller = "npm"\n', '[cli]\nchannel = "beta"\n', '[cli]\ninstaller = "npm"\nchannel = "beta"\n',
              '[cli]\nchannel = a\nchannel = b\n', '[cli]\nchannel = "beta\n'):
        out.append(case('G', t))
    # a config of exactly 1,048,576 bytes: one long comment line, then the keys
    tail = '\n[cli]\nchannel = z\n'
    out.append({'p': 'G', 'a': recipe([('#', 1), ('a', 1048576 - 1 - len(tail)), (tail, 1)])})
    return out


def r_mix(r, pool, k):
    return ''.join(r.choice(pool) for _ in range(r.randint(0, k)))


R_PATH = ['/', '\\', 'a', 'A', 'é', DOTI, KELVIN, ' ', 'node_modules', '/node_modules/', '@openai', 'codex', 'Caskroom',
          '/caskroom/', 'claude-code', '@latest', 'users', 'Me', '//']


def gen_cases():
    r = random.Random(args.seed)
    cases = pins()
    for _ in range(args.random):
        k = r.random()
        w = r.randint(0, 1)
        if k < 0.35:
            a, b = r_mix(r, R_PATH, 8), r_mix(r, R_PATH, 5)
            if r.random() < 0.4:
                b = a[:r.randint(0, len(a))]
            kind = r.choice('NISCQ')
            cases.append(case(kind, a, None if kind in 'NQ' else b, win=w))
        elif k < 0.45:
            cases.append(case('U', r.choice(VALUES_U + [r_mix(r, [' ', '\t', '/a', 'A', '\u00a0'], 4)]),
                              r_mix(r, R_PATH, 4), win=w))
        elif k < 0.65:
            a = r_mix(r, R_PATH, 4) + r.choice(npm_variants(r.choice(NPM_NAMES))) + r_mix(r, R_PATH + NPM_NAMES, 3)
            cases.append(case('R', a, e=r.randint(0, 9), win=w))
        elif k < 0.75:
            a = r_mix(r, R_PATH, 4) + r.choice(BREW) + r_mix(r, R_PATH, 3)
            cases.append(case('B', a, e=r.randint(0, 9), win=w))
        else:
            ends = ['\n', '\n', '\r\n', '\r\r\n', '\n\n', '\u2028']
            lines = [r.choice(G_LINES + ['[cli]'] * 8) for _ in range(r.choice([0, 1, 2, 3, 5, 8, 20]))]
            cases.append(case('G', ''.join(l + r.choice(ends) for l in lines)[:r.randint(0, 2000)]))
    return cases


def harness_line(cs):
    t = [cs['p'], cs['a']]
    if 'b' in cs:
        t.append(cs['b'])
    if 'e' in cs:
        t.append(str(cs['e']))
    if 'win' in cs:
        t.append(str(cs['win']))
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
    """root: optional mutant root.pruv. Returns (exe, err)."""
    root = root or ROOT
    out = WORK / tag
    out.mkdir(exist_ok=True)
    sol = g.compile_pruv('rs', str(root), str(out), backend, ['--manifest', str(manifest(root))])
    if sol['rc']:
        return None, sol['errors'] or sol['stderr']
    extra = []
    if sol['ll']:
        extra, err = g.build_llvm_objects(sol['ll'], 'enginesrc', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs']).replace('@BY@', 'impl By for sol::pruv_owned::PruvText { fn by(&self) -> &[u8] { self.as_slice() } }' if backend == 'llvm' else '').replace('@HAND@', str(HAND)))
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-3000:])
    return exe, None


def judged_cases():
    generated, fixed = gen_cases(), fixed_cases()
    print(f'cases: {len(generated)} generated + {len(fixed)} fixed')
    cases = generated + fixed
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
        ts, kd3, kd1, want = e.split('\t')
        if ts != kd3:
            kd.append(f"KD-3:{cs['p']}")
        if kd3 != kd1:
            kd.append(f"KD-1:{cs['p']}")
        if kd1 != want:
            kd.append(f"KD-2:{cs['p']}")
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
        print(f'rs/{backend}: {len(cases)} cases {per}, {len(diffs)} unexplained differences {by}; '
              f'TS != spec cells judged by the KD rows: {kinds}')
        for lane, cs, want, got in diffs[:10]:
            print('  DIFF', lane, json.dumps(cs)[:300], '\n    want', want[:200], '\n    got ', got[:200])
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits of root.pruv)
MUTANTS = [
    ('space_set', 'return b == 32 || (b >= 9 && b <= 13);', 'return b == 32 || (b >= 9 && b <= 12);'),
    ('lower_range', '  if b >= 65 && b <= 90 {\n    return b + 32;', '  if b >= 65 && b <= 89 {\n    return b + 32;'),
    ('key_slash', '  if slash && b == 92 {\n    return 47;', '  if slash && b == 92 {\n    return 92;'),
    ('word_dash', 'b == 95 || b == 45;\n}', 'b == 95;\n}'),
    ('trim_start', 'while k < hi && is_space(t[k])\n', 'while k < hi && t[k] == 32\n'),
    ('trim_end', 'while k > lo && is_space(t[k - 1])', 'while k > lo && t[k - 1] == 32'),
    ('find_from', '  let mut at: usize = from;', '  let mut at: usize = 0;'),
    ('norm_len', '  if len(text) > 1 {', '  if len(text) > 0 {'),
    ('norm_run', 'while e > 0 && string_byte(text, e - 1) == 47', 'while e > 1 && string_byte(text, e - 1) == 47'),
    ('inside_slash', 'string_byte(p, len(f)) != 47', 'string_byte(p, len(f)) == 92'),
    ('contains_lead', 'if len(piece) == 0 || piece[0] != 47 {', 'if piece[0] != 47 {'),
    ('contains_trail', 'string_byte(needle, len(needle) - 1) != 47 {', 'string_byte(needle, len(needle) - 1) == 0 {'),
    ('contains_fold', 'match find(hay, needle, 0, false, true) {', 'match find(hay, needle, 0, false, win) {'),
    ('unset_blank', '      if hi == lo {\n        return true;\n      }\n', ''),
    ('npm_scope', 'return "@xai-official";', 'return "@xai";'),
    ('npm_scope_empty', 'if len(scope) > 0 {', 'if len(scope) >= 0 {'),
    ('npm_slash', 'needle = string_push_char(move needle, 47);\n  }\n  needle = string_push_str(move needle, name);',
     'needle = string_push_char(move needle, 92);\n  }\n  needle = string_push_str(move needle, name);'),
    ('npm_end', 'if end == n || key(real[end], win, win) == 47 {', 'if end == n {'),
    # `at + len(needle)` would be an equivalent mutant: the needle starts with `/node_modules/` and has it nowhere else,
    # so two matches cannot overlap; staying on `at` must be refused (no progress)
    ('npm_next', '    from = at + 1;', '    from = at;'),
    ('npm_modules', 'subview(real, 0, i64(at) + 13)) });', 'subview(real, 0, i64(at) + 14)) });'),
    ('cask_latest', '    return "claude-code@latest";', '    return "claude-code";'),
    ('cask_count', '    EngineId::Agy => { return 1; }\n', ''),
    ('cask_at', 'if at > 0 && at < len(real)', 'if at >= 0 && at < len(real)'),
    ('cask_trail', 'marker = string_push_char(move marker, 47);', 'marker = string_push_char(move marker, 46);'),
    ('plain_colon', '(b >= 48 && b <= 58) || (b >= 64 && b <= 90) || (b >= 97 && b <= 122) || b == 95 || b == 37 || b == 43\n',
     '(b >= 48 && b <= 57) || (b >= 64 && b <= 90) || (b >= 97 && b <= 122) || b == 95 || b == 37 || b == 43\n'),
    ('plain_back', '|| b == 45 || (win && b == 92);\n}', '|| b == 45;\n}'),
    ('quote_empty', 'if k == n && k > 0 {', 'if k == n {'),
    ('quote_esc', '        out = string_push_char(move out, 92);\n        out = string_push_char(move out, 34);', '        out = string_push_char(move out, 34);'),
    ('no_term_cr', 'if t[k] == 13 || (t[k] == 226', 'if t[k] == 0 || (t[k] == 226'),
    ('no_term_ls', '(t[k + 2] == 168 || t[k + 2] == 169)', '(t[k + 2] == 169)'),
    ('word_quote', '  if s + m < hi && t[s + m] == q {', '  if s + m < hi {'),
    ('header_empty', '      if j == lo + 1 {\n        return None;\n      }\n', ''),
    ('header_hash', 'if k < hi && (t[k] != 35 || !no_term(t, k, hi)) {', 'if k < hi && t[k] != 35 {'),
    ('quoted_hash', '      if k == hi || t[k] == 35 {\n        return Some(Span', '      if k == hi {\n        return Some(Span'),
    ('value_first', 'if v < hi && t[v] != 35 && !is_space(t[v]) {', 'if v < hi && !is_space(t[v]) {'),
    ('value_trim', 'let end: usize = trim_end(t, v, stop);', 'let end: usize = stop;'),
    ('outside_word', 'Some(e) => { return e == hi || !is_word(t[e]); }', 'Some(e) => { return true; }'),
    ('outside_brace', 'return w < hi && t[w] == 123;', 'return w < hi;'),
    ('cli_amb', '      if channel {\n        r.ambiguous = true;\n      }', '      if !channel {\n        r.ambiguous = true;\n      }'),
    ('cli_first', '        } else if !is_set(r.installer) {', '        } else if true {'),
    ('cli_eq', '  if k == hi || t[k] != 61 {\n    return move r;', '  if k == hi {\n    return move r;'),
    ('cli_term', '  if !no_term(t, v, hi) {\n    return move r;', '  if false {\n    return move r;'),
    ('header_dot', '            if k < nhi && text[k] == 46 {', '            if k < nhi {'),
    ('header_cli', '            in_cli = c == nhi;', '            in_cli = true;'),
    ('split_next', '    start = end + 1;', '    start = end + 2;'),
    ('scope_swap', 'EngineId::Qwen => { return "@qwen-code"; }', 'EngineId::Qwen => { return "@google"; }'),
    ('chan_twice', '          if !is_set(r.channel) {', '          if true {'),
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


# ---------------------------------------------------------------- perf
def memory(exe, cell, lane):
    """allocations and peak heap of one lane run, and the max RSS (KB) of that process"""
    p = subprocess.Popen([str(exe), 'mem', cell, lane], stdout=subprocess.PIPE, text=True)
    out = p.stdout.read()
    _, status, usage = os.wait4(p.pid, 0)
    p.returncode = os.waitstatus_to_exitcode(status)
    assert p.returncode == 0, (cell, lane, p.returncode)
    rss = usage.ru_maxrss // 1024 if sys.platform == 'darwin' else usage.ru_maxrss
    return {**json.loads(out), 'rss_kb': rss}


def run_perf():
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); continue
        rows = {}
        mems = {}
        for cell in args.cells.split(','):
            p = subprocess.run([str(exe), 'perf', str(args.rounds), cell], capture_output=True, text=True, timeout=1800)
            if p.returncode:
                print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); break
            for line in p.stdout.splitlines():
                j = json.loads(line)
                rows[(j['lane'], j['n'])] = j
                mems[(j['lane'], j['n'])] = memory(exe, cell, j['lane'])
        print(f'\nrs/{backend} perf (median ns per call over {args.rounds} rounds; ratio = Pruv / hand; allocs per round; smoke: allocations / peak heap bytes / max RSS KB of one call round)')
        for (lane, n), j in rows.items():
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                print(f"  {lane[:-5]:<9} {n:<16} pruv {j['per_call_ns']:>12} hand {h['per_call_ns']:>12} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']}"
                      f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}", flush=True)
                pm, hm = mems[(lane, n)], mems[(h['lane'], n)]
                print(f"            mem allocs {pm['allocs']}/{hm['allocs']} peak {pm['peak_bytes']}/{hm['peak_bytes']} "
                      f"rss {pm['rss_kb']}/{hm['rss_kb']}", flush=True)


def check_structure():
    """root.pruv against the hand: the same fns and the same types (structs / enums with their member names) in file
    order, and per fn the same count of loops."""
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
        hb, rb = body(hand, name), body(root, name)
        h = len(re.findall(r'\bwhile |\bloop \{', hb))
        r = len(re.findall(r'\bwhile ', rb))
        if h != r:
            diffs += 1
            print(f'  {name}: hand loops {h}, root {r}')
    print(f'structure diff vs hand: {diffs} ({len(hf)} fns, {len(ht)} types)')
    return bool(diffs)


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
