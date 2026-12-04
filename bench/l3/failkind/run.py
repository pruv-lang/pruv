"""LMAP-BK runner: generated cases (pins + random) judged by Node on the Lair source at a82308fe, hand Rust and Pruv
compared on rs/rust and rs/llvm (every entry runs on both); mutants of root.pruv; perf cells (M/L) against hand.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, json, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path('/Users/spica4345/Projects/lair')
LAIR_COMMIT = 'a82308fe'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=6000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--cells', default='200:2048:10,1048576:1048576:10000',
                help='perf cells <classifier bytes>:<models bytes>:<models lines> (M, L)')
ap.add_argument('--lair-copy', help='a folder holding the three src/backend files at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/failkind.rs'

# The judged source lines (LMAP-O form): per module, (file, first line, last line, first line text, sha256[:16] of the
# lines joined by \n). Each range is copied from the file at LAIR_COMMIT and asserted by number, first line and hash.
GROK, AGY, CLAUDE = 'src/backend/grok-acp.ts', 'src/backend/agy-engine.ts', 'src/backend/claude-cli.ts'
PIECES = {
    'grok': [
        (GROK, 59, 61, 'function clip(value: string, limit: number): {', 'db9902b7472a4ea2'),
        (GROK, 65, 66, '/** 글의 줄 수. 끝의 줄바꿈 하나는 줄로 세지 않는다. */', '9ba30af00d97c36f'),
        (GROK, 68, 71, '/** grok이 권한 질문 제목 끝에 붙이는 훅 설명', '9d2dd5451429e6d0'),
        (GROK, 82, 88, 'export function failureOf(reason: string): FailureKind {', '93eb785ea1732368'),
        (GROK, 90, 93, '/** 과부하 원인인가(글의 overloaded·529·capacity', '18098c04449b430a'),
        (GROK, 118, 130, 'function activityKind(name: string | undefined, acpKind: string | undefined', '3ad6f2edc4b845aa'),
    ],
    'agy': [
        (AGY, 25, 25, 'const MODEL = ', 'e89bc436a594dd72'),
        (AGY, 27, 27, 'const NOT_SIGNED_IN = ', 'fcd03e2954af136c'),
        (AGY, 29, 29, 'const LOST_CONVERSATION = ', '28d84dde17a20e38'),
        (AGY, 34, 43, 'function failureOf(reason: string): FailureKind {', '06993a264801c685'),
        (AGY, 55, 64, 'function parseVersion(output: string): number[] | null {', '289689d4ae5a0fed'),
        (AGY, 66, 76, '/** `agy models` 줄 "id<TAB>이름". 같은 id 는 한 번만. */', 'c77b0690b029d9b4'),
        (AGY, 78, 83, '/** `agy models` 결과의 판정.', '3f08bc0f0e43ff82'),
    ],
    'claude': [
        (CLAUDE, 194, 204, '/** Claude가 알린 오류 종류와 문장을 결과 카드의 다음 행동 분류로 묶는다', 'bc8e75a1866b0fa6'),
        (CLAUDE, 206, 209, '/** 과부하 원인인가(오류 종류·글의 overloaded·529).', '7c8825ef9fc35fce'),
    ],
}
EXPORTS = {
    'grok': 'export { clip, lines, plainTitle, activityKind };',
    'agy': 'export { MODEL, NOT_SIGNED_IN, LOST_CONVERSATION, failureOf, causeOf, parseVersion, older, parseModels, agyModelsVerdict };',
    'claude': '',
}
# *.spec.ts: the port's rules (README KD rows). ASCII = [\t\n\v\f\r ] (the port's is_space).
ASCII_TRIM = ".replace(/^[\\t\\n\\v\\f\\r ]+|[\\t\\n\\v\\f\\r ]+$/g, '')"
SPEC_EDITS = {
    'grok': [
        ('KD-1', "value?.replace(/\\s+—\\s+hook '[^']*' asks:.*$/s, '').trim()",
         "value?.replace(/[\\t\\n\\v\\f\\r ]+—[\\t\\n\\v\\f\\r ]+hook '[^']*' asks:.*$/s, '')" + ASCII_TRIM, 1),
        ('KD-2', '`${value.slice(0, limit)}…`',
         '`${value.slice(0, limit - (/[\\uD800-\\uDBFF]/.test(value[limit - 1] ?? "") ? 1 : 0))}…`', 1),
    ],
    'agy': [
        ('KD-1', '.trim()', ASCII_TRIM, 5),
        ('KD-3', 'match.slice(1, 4).map(Number)',
         'match.slice(1, 4).map(d => Number(BigInt(d) < 9007199254740991n ? BigInt(d) : 9007199254740991n))', 1),
    ],
    'claude': [],
}


def source_text(path):
    if args.lair_copy:
        return (Path(args.lair_copy) / path).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{path}'], capture_output=True, text=True,
                          check=True).stdout


def lair_copy():
    """<module>.ts (the judged lines as of LAIR_COMMIT + export line), <module>.spec.ts (+ SPEC_EDITS)"""
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    texts, n = {}, 0
    for mod, pieces in PIECES.items():
        parts = []
        for path, a, b, first, sha in pieces:
            if path not in texts:
                texts[path] = source_text(path).split('\n')
            lines = texts[path][a - 1:b]
            t = '\n'.join(lines)
            assert lines[0].startswith(first), (path, a, lines[0][:80])
            assert hashlib.sha256(t.encode()).hexdigest()[:16] == sha, (path, a, b)
            parts.append(t)
            n += b - a + 1
        s = '\n\n'.join(parts + [EXPORTS[mod]]) + '\n'
        (dst / f'{mod}.mts').write_text(s)
        for _, old, new, k in SPEC_EDITS[mod]:
            assert s.count(old) == k, (mod, old)
            s = s.replace(old, new)
        (dst / f'{mod}.spec.mts').write_text(s)
    print(f'source: {n} lines in {sum(map(len, PIECES.values()))} pieces match {LAIR_COMMIT} by number, first line and hash')
    return dst


# ---------------------------------------------------------------- cases
def hx(s):
    return s.encode('utf-8').hex()


def recipe(runs):
    """a text as (piece, count) runs -> `<hex>*<count>` joined by `+` (harness.rs text_of), `-` if empty"""
    runs = [(p, k) for p, k in runs if p and k]
    return '+'.join(f'{hx(p)}*{k}' for p, k in runs) or '-'


def tx(s):
    return recipe([(s, 1)])


E, KELVIN, LONG_S = '😀', 'K', 'ſ'
FILL = [' ', 'a', '_', '0', '9', 'x1', '\n', '\r', '\t', '\v', LONG_S, KELVIN, 'İ', E, '가', '—', ' ', ' ',
        '﻿', '.', ':', '-', "'", '/', 'é']
GROK_W = ['not authenticated', 'not signed in', 'unauthorized', 'unauthorised', 'unauthorizzed', '401', '4011', 'x401',
          'login required', 'log in required', 'loginrequired', 'sign in', 'rate limit', 'rate-limit', 'ratelimit',
          'rate  limit', 'usage limit', 'quota', 'credits', '429', 'too many requests', 'limit reached',
          'context window', 'context length', 'context  window', 'too long', 'maximum context', 'token limit',
          'overloaded', 'capacity', 'temporar', 'try again', '500', '529', '599', '5xx', '50', '5000', 'timed out',
          'timeout', 'time out', 'timedout', 'timed  out', 'unavailable', 'available']
AGY_W = ['please log in', 'please sign in', 'please login', 'permission denied', 'resource exhausted',
         'resource_exhausted', 'resourceexhausted', 'resource  exhausted', 'network', 'ECONN', 'econnreset',
         'ENOTFOUND', 'permission', 'conversation', 'not found', 'does not exist', 'unknown', 'no such', 'invalid']
CLAUDE_W = ['prompt is too long', 'too many tokens', 'hit your limit', 'hit your weekly limit', 'hit your  limit',
            'hit your x_1 limit', 'hit your -limit', 'out of extra usage', 'out of credits', 'out of usage',
            'not logged in', 'please run /login', 'invalid api key', 'authentication', 'oauth token', 'api error: 401',
            '401 unauthorized', 'api error: 529', 'api error: 5000', 'api error: 50', 'internal server error',
            'connection error', 'connection']
KINDS = ['rate_limit', 'billing_error', 'authentication_failed', 'server_error', 'overloaded', 'other', '',
         'Overloaded', 'rate_limit ']
WORDS = GROK_W + AGY_W + CLAUDE_W
PT_W = ['hook', ' — hook ', "' asks:", "'", '—', ' ', '\n', 'x', 'HOOK', '\u00a0']


def fold(r, w):
    """random ASCII case changes; sometimes a non-folding look-alike (ſ for s, Kelvin sign for k)"""
    out = []
    for ch in w:
        x = r.random()
        if ch == 's' and x < 0.05:
            out.append(LONG_S)
        elif ch == 'k' and x < 0.05:
            out.append(KELVIN)
        elif x < 0.25:
            out.append(ch.swapcase())
        else:
            out.append(ch)
    return ''.join(out)


def r_text(r, words=WORDS, n=None):
    parts = []
    for _ in range(n if n is not None else r.choice([0, 1, 1, 2, 3, 5, 8])):
        if r.random() < 0.55:
            parts.append(fold(r, r.choice(words)))
        else:
            parts.append(''.join(r.choice(FILL) for _ in range(r.choice([1, 1, 2, 4, 9]))))
    return ''.join(parts)


def lost_pins():
    out = []
    for gap in ([('x', 79)], [('x', 80)], [('x', 81)], [(E, 39), ('x', 2)], [(E, 40)], [(E, 39), ('x', 1)],
                [(E, 40), ('x', 1)], [('x', 40), ('\n', 1)], [('가', 80)], [('가', 81)], [(LONG_S, 80)]):
        for w in ('not found', 'does not exist', 'unknown', 'no such', 'invalid', 'Invalid', 'NOT FOUND'):
            out.append(recipe([('conversation', 1)] + gap + [(w, 1)]))
    for gap in ([('x', 39)], [('x', 40)], [('x', 41)], [(E, 20)], [(E, 19), ('x', 2)], [(E, 20), ('x', 1)],
                [('\n', 1)], [('가', 40)], [('가', 41)]):
        for w in ('not found', 'no such', 'unknown', 'invalid'):
            out.append(recipe([(w, 1)] + gap + [('Conversation', 1)]))
    out += [tx(s) for s in ['conversationunknown', 'unknownconversation', 'conversation not foun', 'conversatio unknown',
                            'unknown conversatio', 'not  found conversation', 'conversation\r\nunknown',
                            'conversation unknown', 'convers' + LONG_S + 'ation unknown', 'CONVERSATION INVALID',
                            'unknown conversationinvalid', '']]
    return out


def gen_cases():
    r = random.Random(args.seed)
    L = []
    # clip
    for s in ['', 'a', 'abc', E, 'a' + E, E + 'a', E * 3, '가나다', 'aé' + E + 'b', '﻿' + E]:
        for n in range(0, 9):
            L.append(f'CL {tx(s)} {n}')
    L += [f'CL {recipe([("a", 99999), (E, 1)])} {n}' for n in (99999, 100000, 100001, 100002)]
    L += [f'CL {recipe([(E, 50000)])} {n}' for n in (99999, 100000, 100001)]
    # lines
    for s in ['', '\n', '\n\n', 'a', 'a\n', 'a\n\n', '\r\n', 'a\nb', 'a\r', ' ', 'a\nb\n']:
        L.append(f'LN {tx(s)}')
    L.append('LN ' + recipe([('ab\n', 300000)]))
    # plainTitle
    PT = ["Title — hook 'x' asks: y", "Title  —  hook '' asks:", "Title — HOOK 'x' asks: y", "Title — hook 'x' ASKS: y",
          "T —hook 'x' asks:", "T— hook 'x' asks:", "T — hook 'x' asks: z", "T — hook 'x' asks: z",
          " — hook 'a' asks:", "a — hook 'b'c' asks: d — hook 'e' asks: f", "a\n—\nhook 'x\ny' asks:\nz",
          "a — hook 'x' asks", "a — hook 'x' asks:", "\t a \t", '', ' ', '﻿a﻿', 'a — b — hook \'c\' asks:',
          "  x  — hook 'q' asks: — hook 'r' asks:", "a — hook 'x' asks:", "a —  hook ' asks:' asks:",
          "a —— hook 'x' asks:", 'a　', '　']
    for s in PT:
        L += [f'PT 1 {tx(s)}', f'PT 0 {tx(s)}']
    # failure / cause classifiers
    pins = list(dict.fromkeys(WORDS + [w.upper() for w in WORDS] + [w.replace('s', LONG_S) for w in WORDS if 's' in w]
                              + [w.replace('k', KELVIN) for w in WORDS if 'k' in w]
                              + [f'x{w}x' for w in ('401', '429', '529', '500')] + [f'_{w}' for w in ('401', '429', '529')]
                              + [f'{w}{d}' for w in ('401', '429', '529') for d in ('0', 'a', '_', '.', ' ', '١')]
                              + ['', 'rate' + 'x' * 30 + 'limit', 'rate\nlimit', 'rate😀limit', 'time\tout', 'timeOut',
                                 'timedout', 'timed\nout', 'api error: 5xx', 'api error:500', 'API ERROR: 503 ',
                                 'hit your\nlimit', 'hit your 😀 limit', 'hit your ab_c9 limit', 'HIT YOUR LIMIT']))
    for s in pins:
        t = tx(s)
        L += [f'GF {t}', f'GC {t}', f'AF {t}', f'AC {t}', f'NS {t}', f'LC {t}', f'CK 0 - {t} 0', f'CC 0 - {t}']
    for k in KINDS:
        for s in ['', 'overloaded', 'please run /login', 'x']:
            for lim in '01':
                L.append(f'CK 1 {tx(k)} {tx(s)} {lim}')
            L.append(f'CC 1 {tx(k)} {tx(s)}')
    L += [f'LC {t}' for t in lost_pins()] + [f'AF {t}' for t in lost_pins()[:20]]
    # activityKind
    names = ['run_terminal_command', 'write', 'search_replace', 'read_file', 'grep', 'list_dir', 'spawn_subagent',
             'todo_write', 'image_gen', 'image_', 'image', 'Image_x', 'reference_to_video', 'other', '']
    acps = ['execute', 'edit', 'delete', 'move', 'read', 'search', 'think', 'fetch', 'Execute', '']
    for n in names:
        for a in acps:
            for hn, ha in (('1', '1'), ('1', '0'), ('0', '1')):
                L.append(f'AK {hn} {tx(n)} {ha} {tx(a)} 0')
    L += [f'AK 0 - 0 - {w}' for w in '01'] + ['AK 1 ' + tx('write') + ' 1 ' + tx('think') + ' 1']
    # MODEL
    MO = ['a', 'A', '0', '_', '-a', 'a-b', 'a.b_c:d/e[f]-g', 'a b', 'a\n', 'a\t', 'é', 'a' + KELVIN, LONG_S, 'a' * 128,
          'a' * 129, 'gemini-3.1-pro', 'x[', '', ' a', 'a ']
    L += [f'MO {tx(s)}' for s in MO]
    # parseVersion
    PV = ['1.2.16', 'v1.2', '1.2.3.4', 'a1.2.3', '01.002.0003', '9007199254740991.0.0', '9007199254740992.1.2',
          '0.9007199254740993.0', '1.2.99999999999999999999999', '1..2.3', '1.2.', '١.٢.٣', '12.3.4x', 'x 1.2 3.4.5',
          '1.2.3' + E, '', '.1.2.3', '1.2.3.', 'agy 1.2.16 (build 9)', '18446744073709551616.1.1', '1.2\n.3 4.5.6']
    L += [f'PV {tx(s)}' for s in PV]
    # older
    MINS = [[1, 2, 16], [], [0], [1], [0, 0, 0], [5, -1]]
    VERS = [[], [1], [1, 2], [1, 2, 15], [1, 2, 16], [1, 2, 17], [1, 3], [0, 9, 99], [2], [1, 2, 16, 1], [0], [0, 0],
            [-1], [9007199254740991, 0, 0]]
    li = lambda v: ','.join(map(str, v)) or '-'
    L += [f'OL {li(v)} {li(m)}' for v in VERS for m in MINS]
    # parseModels / agyModelsVerdict
    PM = ['a', 'a\tA', ' a \t B \r\n', 'a\tA\na\tB', 'a\tA\n a \tB', 'bad id\tX', 'a' * 128 + '\tL', 'a' * 129 + '\tL',
          '[x]\t', 'é\tx', '﻿a\tA', 'a\t\t b', '\r', 'a\r\r', '\n\n', 'a \tA', 'a\tA ', 'a\tA\r\nb\tB\r\n',
          'a\tA\tB', '\ta', 'a\t　', 'x\nx\ny\nx', 'a\r\tb', '-a\tA\nb\tB', '']
    L += [f'PM {tx(s)}' for s in PM]
    OUT = ['', 'a\tA', 'please log in', 'Please Sign In\nmodel\tM', 'bad id', 'not authenticated', 'a', 'x\ty\nz']
    for hc, code in (('0', 0), ('1', 0), ('1', 1), ('1', -1)):
        for o in OUT:
            for e in ('', 'not signed in', 'warning'):
                L.append(f'MS {hc} {code} {tx(o)} {tx(e)}')
    # random
    for _ in range(args.random):
        k = r.random()
        if k < 0.35:
            t = tx(r_text(r))
            L += [f'GF {t}', f'GC {t}', f'AF {t}', f'AC {t}', f'LC {t}']
        elif k < 0.5:
            hk = r.random() < 0.5
            L.append(f'CK {int(hk)} {tx(r.choice(KINDS)) if hk else "-"} {tx(r_text(r, CLAUDE_W + GROK_W))} {r.choice("0001")}')
            L.append(f'CC {int(hk)} {tx(r.choice(KINDS)) if hk else "-"} {tx(r_text(r, CLAUDE_W + GROK_W))}')
        elif k < 0.6:
            L.append('PT ' + r.choice('1111110') + ' ' + tx(r_text(r, PT_W)))
            L.append('LN ' + tx(r_text(r, ['\n', 'a', '\r\n'])))
        elif k < 0.7:
            s = r_text(r, ['a', E, '가', 'é', 'xyz'])
            L.append(f'CL {tx(s)} {r.randint(0, len(s) * 2 + 1)}')
        elif k < 0.8:
            L.append(f'PV {tx(r_text(r, ["1", "2.", ".", "9", "16", "007", "v", " ", "١"]))}')
            v = [r.choice([0, 1, 2, 3, 16, -1]) for _ in range(r.randint(0, 4))]
            m = [r.choice([0, 1, 2, 16]) for _ in range(r.randint(0, 4))]
            L.append(f'OL {li(v)} {li(m)}')
        elif k < 0.95:
            lines = []
            for _ in range(r.randint(0, 8)):
                idp = r.choice(['a', 'b', 'gemini-3', 'x y', '', ' a', 'é', 'a' * 128, 'A', '[z]', 'model '])
                lab = r.choice(['', 'A', ' A ', 'B\tC', '　', '\r'])
                lines.append(idp + (('\t' + lab) if r.random() < 0.8 else '') + r.choice(['', '\r']))
            out = '\n'.join(lines) + r.choice(['', '\n'])
            L.append(f'PM {tx(out)}')
            L.append(f'MS {r.choice("01")} {r.choice([0, 0, 1, -3])} {tx(out)} {tx(r_text(r, AGY_W[:4] + ["x"]))}')
        else:
            L.append(f'MO {tx(r_text(r, ["a", "Z", "9", "-", ".", "_", ":", "/", "[", "]", " ", "é", KELVIN], r.randint(0, 6)))}')
            L.append(f'NS {tx(r_text(r, AGY_W[:4] + ["not signed in", "not authenticated"]))}')
    # big texts (no hit; hit at the far end)
    for tail in ('', 'unknown conversation', 'please log in', 'api error: 529'):
        t = recipe([('conversat rate-lim 4290 5x9 😀 ', 30000), (tail, 1)])
        L += [f'GF {t}', f'AF {t}', f'LC {t}', f'NS {t}', f'CK 0 - {t} 0', f'CC 0 - {t}']
    L.append('PM ' + recipe([('model-a\tModel A\n', 20000), ('model-b\tB', 1)]))
    return L


def manifest(root):
    """pruvc wants the manifest's root to be the input file, so a copied root.pruv gets its own pruv.json."""
    root = Path(root)
    if root == ROOT:
        return MANIFEST
    m = root.parent / 'pruv.json'
    m.write_text(json.dumps({**json.loads(MANIFEST.read_text()), 'root': root.name}))
    return m


OUT_LLVM = '''impl Bytes for sol::pruv_owned::PruvOwned<u8> { fn bytes(&self) -> &[u8] { self.as_slice() } }
type SolInts = sol::pruv_owned::PruvOwned<i64>;
fn sol_ints(v: &[i64]) -> SolInts { SolInts::from_slice(v) }'''
OUT_RUST = '''type SolInts = Vec<i64>;
fn sol_ints(v: &[i64]) -> SolInts { v.to_vec() }'''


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
        extra, err = g.build_llvm_objects(sol['ll'], 'failkind', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs']).replace('@HAND@', str(HAND))
                       .replace('@OUTIMPL@', OUT_LLVM if sol['ll'] else OUT_RUST))
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-3000:])
    return exe, None


def judged_cases():
    cases = gen_cases()
    (WORK / 'cases.txt').write_text('\n'.join(cases) + '\n')
    lair = lair_copy()
    p = subprocess.run(['node', '--max-old-space-size=8192', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.txt')],
                       capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    expect = p.stdout.split('\n')[:-1]
    assert len(expect) == len(cases), (len(expect), len(cases))
    return cases, expect


def kd_kind(cs, ts, want):
    """the KD row a case belongs to when the Lair copy and its spec differ"""
    p = cs.split(' ')[0]
    if p == 'CL':
        return 'KD-2'
    if p == 'PV':
        return 'KD-3'
    return 'KD-1'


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


def run_cases(cases, expect):
    failed = False
    per = {}
    for cs in cases:
        per[cs[:2]] = per.get(cs[:2], 0) + 1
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
            by[f'{lane}:{cs[:2]}'] = by.get(f'{lane}:{cs[:2]}', 0) + 1
        for k in kd:
            kinds[k] = kinds.get(k, 0) + 1
        print(f'rs/{backend}: {len(cases)} cases {per}, {len(diffs)} unexplained differences {by}; '
              f'KD judged by spec: {len(kd)} {kinds}', flush=True)
        for lane, cs, want, got in diffs[:12]:
            print('  DIFF', lane, cs[:300], '\n    want', want[:200], '\n    got ', got[:200])
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (string edits of root.pruv)
MUTANTS = [
    ('space_set', 'return b == 32 || (b >= 9 && b <= 13);', 'return b == 32 || (b >= 9 && b <= 12);'),
    ('clip_units', 'if units_ + n > limit || at + w > len(value) {', 'if units_ + n > limit + 1 || at + w > len(value) {'),
    ('utf16_cont', '} else if b < 128 || b >= 192 {', '} else {'),
    ('hook_case', 'at_eq(t, k, "hook \'")', 'at_ci(t, k, "hook \'")'),
    ('hook_space', 'if k > p + 3 && at_eq', 'if k >= p + 3 && at_eq'),
    ('ctx_token', '|| has_ci(t, "token limit");', '|| has_ci(t, "token");'),
    ('retry_unavail', '|| has_ci(t, "unavailable");', '|| has_ci(t, "available");'),
    ('cause_cap', 'word_ci(t, "529") || has_ci(t, "capacity");', 'word_ci(t, "529");'),
    ('kind_think', 'if has_acp && string_eq(acp, "think") {', 'if has_name && string_eq(acp, "think") {'),
    ('image_prefix', 'starts(name, "image_")', 'starts(name, "image")'),
    ('model_128', '|| len(id) > 128 ||', '|| len(id) > 129 ||'),
    ('agy_perm', '|| has_ci(reason, "permission denied")', '|| has_ci(reason, "permission")'),
    ('agy_exhausted', 'gap_ci(reason, "resource", "exhausted")', 'has_ci(reason, "resource exhausted")'),
    ('lost_80', 'lost_within(t, i + 12, 80, false)', 'lost_within(t, i + 12, 79, false)'),
    ('lost_40', 'lost_within(t, i + k, 40, true)', 'lost_within(t, i + k, 41, true)'),
    ('lost_words', '|| at_ci(t, i, "unknown") || at_ci(t, i, "invalid") {', '|| at_ci(t, i, "invalid") {'),
    ('sat', 'if v > SAFE_INT {\n      return SAFE_INT;', 'if v > SAFE_INT + 1 {\n      return SAFE_INT;'),
    # `v <= m` under `v != m` and a dropped `\r$` strip (every piece is trimmed after it) are equivalent; these are not
    ('older_cmp', 'let mut v: i64 = 0;\n    if index < len(version) {', 'let mut v: i64 = 1;\n    if index < len(version) {'),
    ('tab_split', 'while tab < b && output[tab] != 9', 'while tab < b && output[tab] != 32'),
    ('dedupe', '       && !listed(ids, subview(output, lo, hi)) {', '       && true {'),
    ('label_trim', '        nhi = trim_hi(output, nlo, b);', '        nhi = b;'),
    ('state_code', 'if !has_code || code != 0 {', 'if !has_code {'),
    ('claude_billing', 'string_eq(kind, "billing_error")', 'string_eq(kind, "billing")'),
    ('claude_conn', '|| has_ci(message, "connection error")', '|| has_ci(message, "connection")'),
    ('claude_529', 'has_ci(message, "overloaded") || word_ci(message, "529") {', 'has_ci(message, "overloaded") || has_ci(message, "529") {'),
]


def run_mutants(cases, expect):
    mdir = WORK / 'mutants'
    mdir.mkdir(exist_ok=True)
    results = []
    src = ROOT.read_text()
    for name, old, new in MUTANTS:
        assert src.count(old) == 1, (name, src.count(old))
        d = mdir / name
        d.mkdir(exist_ok=True)
        (d / 'root.pruv').write_text(src.replace(old, new))
        exe, err = build('rust', f'mut_{name}', d / 'root.pruv')
        if err:
            code = err[0].get('code') if isinstance(err, list) and err and isinstance(err[0], dict) else str(err)[:60]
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
        for cell in args.cells.split(','):
            ncls, nmod, nlines = cell.split(':')
            p = subprocess.run([str(exe), 'perf', str(args.rounds), ncls, nmod, nlines], capture_output=True, text=True,
                               timeout=3600)
            if p.returncode:
                print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); break
            for line in p.stdout.splitlines():
                j = json.loads(line)
                rows[(j['lane'], j['n'])] = j
        print(f'\nrs/{backend} perf (Mac only, PC re-measure pending; hand and Pruv rounds alternate; median ns over {args.rounds} rounds; ratio = Pruv / hand; allocs per round)')
        for (lane, n), j in rows.items():
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                print(f"  {lane[:-5]:<9} {n:<16} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']}"
                      f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}", flush=True)


def check_structure():
    """the fn names of root.pruv and the hand, in file order (same pieces, same order)"""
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
