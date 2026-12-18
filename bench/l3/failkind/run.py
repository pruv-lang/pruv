"""LMAP-BK / LMAP-AAW runner: generated cases (fixed + pins + random) judged by Node on the Lair source lines, hand Rust
and Pruv compared on rs/rust and rs/llvm (every entry runs on both); mutants of root.pruv; the structure check against
hand; smoke perf cells (M/L) against hand.
usage: run.py [--only cases|mutants|structure|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, json, os, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path(os.environ.get('LAIR_REPO', Path.home() / 'Projects/lair'))
LAIR_COMMIT = 'dc75b4738'
# Judged names: clip, lines, plainTitle, failureOf, causeOf, activityKind (src/backend/grok-acp.ts); MODEL, NOT_SIGNED_IN,
# LOST_CONVERSATION, failureOf, causeOf, parseVersion, older, parseModels, agyModelsVerdict (src/backend/agy-engine.ts);
# failureKind, failureCause (src/backend/claude-cli.ts). Their result types: FailureKind, FailureCause
# (src/shared/turn-parts.ts), Activity (src/shared/session-run.ts), EngineModel (src/shared/engine-model.ts).
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'structure', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=6000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--cells', default='200:2048:10,1048576:1048576:10000',
                help='perf cells <classifier bytes>:<models bytes>:<models lines> (M, L)')
ap.add_argument('--lair-copy', help='a folder holding the three src/backend files at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/failkind.rs'

# The judged source lines: (file, first line, last line, sha256 of those lines joined by \n)
GROK, AGY, CLAUDE = 'src/backend/grok-acp.ts', 'src/backend/agy-engine.ts', 'src/backend/claude-cli.ts'
RANGES = {
    'grok': [
        (GROK, 65, 67, 'db9902b7472a4ea249dad7463b1517dcf656d4cfdc0b0eb33892a6b27168a847'),
        (GROK, 71, 72, '9ba30af00d97c36f0473f4e8065ecacea138ece812b3f23b341c93a4f516830f'),
        (GROK, 74, 77, '9d2dd5451429e6d01a4568930a0476b7a3ba07daa9f2dafebe310f29626fffb3'),
        (GROK, 88, 94, '93eb785ea1732368f08077556ebddc51bca06f685e2924f2c5843807bff91c70'),
        (GROK, 96, 99, '18098c04449b430acb076bcc3a074a2d346ca440fb64751eb1d0b75567f347db'),
        (GROK, 124, 136, '3ad6f2edc4b845aa84cde385ae5bf9ed88ab0f37c24475fc0e61fc81ae51aa5d'),
    ],
    'agy': [
        (AGY, 25, 25, 'e89bc436a594dd724d22be1698ba581d3c7436d1579400b3ef2034b5eadbd644'),
        (AGY, 27, 27, 'fcd03e2954af136c3615c5513e67e5a1396b8c34d91ef372161fe20c3f94797c'),
        (AGY, 29, 29, '28d84dde17a20e382e81b91e76fd367de7116f0531754252d0806074b332a7b0'),
        (AGY, 34, 43, '06993a264801c68575204f7745cb1b26a7d061924df8f71cee1c11b97fbec825'),
        (AGY, 55, 64, '289689d4ae5a0fed9c04df6c640f81c143c48285401452eb446aa2a158cabb0f'),
        (AGY, 66, 76, 'c77b0690b029d9b41b4a2f65549ffff0e32907d371d136b6dfb16f892a529141'),
        (AGY, 78, 83, '3f08bc0f0e43ff82ca63139f1cdaf4213e6cd39fbbad5a04051450d45cd4e1c0'),
    ],
    'claude': [
        (CLAUDE, 194, 204, 'bc8e75a1866b0fa64da5add1cd0033c7fd39eda2b451a4334612d63fa502fab4'),
        (CLAUDE, 206, 209, '7c8825ef9fc35fce969a97203f1593c3d68426da8d46b3c42538379b6d9bb039'),
    ],
}
# not Lair text: the export line of each module copy
EXPORTS = {
    'grok': 'export { clip, lines, plainTitle, activityKind };',
    'agy': 'export { MODEL, NOT_SIGNED_IN, LOST_CONVERSATION, failureOf, causeOf, parseVersion, older, parseModels, agyModelsVerdict };',
    'claude': '',
}
# *.spec.mts: the port's rules (README KD rows). ASCII = [\t\n\v\f\r ] (the port's is_space).
SPACE = '[\\t\\n\\v\\f\\r ]'
ASCII_TRIM = f".replace(/^{SPACE}+|{SPACE}+$/g, '')"
# The known differences, by place: (file, line, column, length, sha256 of that fragment, rule). The replacement is built
# from the fragment by spec_form.
KD = [
    (GROK, 76, 15, 52, 'daea831b8eddde769d966ce016e1029884ea2870a40742aa2dc7ddd1e4082de1', 'hook'),
    (GROK, 66, 44, 21, 'cb2aac192da1e3d9be7fba62e8e7eed54107de32edafd5e8b0a648b87817a9c9', 'cut'),
    (AGY, 71, 32, 7, '0cde4248705a2ca1c54dce326a156dd5571f37731fbe1e94805cbf1f2d992fa1', 'trim'),
    (AGY, 72, 29, 7, '0cde4248705a2ca1c54dce326a156dd5571f37731fbe1e94805cbf1f2d992fa1', 'trim'),
    (AGY, 72, 77, 7, '0cde4248705a2ca1c54dce326a156dd5571f37731fbe1e94805cbf1f2d992fa1', 'trim'),
    (AGY, 73, 24, 7, '0cde4248705a2ca1c54dce326a156dd5571f37731fbe1e94805cbf1f2d992fa1', 'trim'),
    (AGY, 73, 50, 7, '0cde4248705a2ca1c54dce326a156dd5571f37731fbe1e94805cbf1f2d992fa1', 'trim'),
    (AGY, 57, 17, 29, '930d03861d7d46b4a00f59be48e2ed6a6266860bfd4c27481dfe70f21d045a2b', 'number'),
]


def spec_form(frag, rule):
    """KD-1 'hook' / 'trim': ASCII \\s and trim. KD-2 'cut': never half a surrogate pair. KD-3 'number': saturate."""
    if rule == 'trim':
        return ASCII_TRIM
    if rule == 'hook':
        assert frag.count('\\s+') == 2 and frag.endswith('.trim()')
        return frag[:-len('.trim()')].replace('\\s+', SPACE + '+') + ASCII_TRIM
    if rule == 'cut':
        out, n = re.subn(r'^(\w+)\.slice\(0, (\w+)\)$',
                         r'\1.slice(0, \2 - (/[\\uD800-\\uDBFF]/.test(\1[\2 - 1] ?? "") ? 1 : 0))', frag)
    else:
        out, n = re.subn(r'map\(Number\)$',
                         'map(d => Number(BigInt(d) < 9007199254740991n ? BigInt(d) : 9007199254740991n))', frag)
    assert n == 1, (rule, n)
    return out


def source_text(path):
    if args.lair_copy:
        return (Path(args.lair_copy) / path).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{path}'], capture_output=True, text=True,
                          check=True).stdout


def lair_copy():
    """<module>.mts (the judged lines as of LAIR_COMMIT + export line), <module>.spec.mts (+ KD)"""
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    n, used = 0, 0
    for mod, ranges in RANGES.items():
        parts, spec_parts = [], []
        for path, a, b, sha in ranges:
            lines = source_text(path).split('\n')
            t = '\n'.join(lines[a - 1:b])
            assert hashlib.sha256(t.encode()).hexdigest() == sha, (path, a, b, 'block changed')
            parts.append(t)
            # right to left, so an earlier column stays valid after a replacement on the same line
            for kf, line, col, size, kh, rule in sorted(KD, key=lambda k: (k[1], -k[2])):
                if kf == path and a <= line <= b:
                    old = lines[line - 1]
                    frag = old[col:col + size]
                    assert hashlib.sha256(frag.encode()).hexdigest() == kh, (kf, line, 'fragment changed')
                    lines[line - 1] = old[:col] + spec_form(frag, rule) + old[col + size:]
                    used += 1
            spec_parts.append('\n'.join(lines[a - 1:b]))
            n += b - a + 1
        (dst / f'{mod}.mts').write_text('\n\n'.join(parts + [EXPORTS[mod]]) + '\n')
        (dst / f'{mod}.spec.mts').write_text('\n\n'.join(spec_parts + [EXPORTS[mod]]) + '\n')
    assert used == len(KD), used
    print(f'source: {n} lines in {sum(map(len, RANGES.values()))} ranges match {LAIR_COMMIT} by number and sha256; '
          f'{used} KD places')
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


def fixed():
    """inputs the random generators rarely make (GAPS LMAPWXWY-T1)"""
    F = []
    # each of U+0000-U+001F in the reasons, claude messages and kinds, titles, activity names and model output
    for n in range(32):
        ch = chr(n)
        for s in (ch, '401' + ch, ch + 'overloaded' + ch, 'rate' + ch + 'limit', 'timed' + ch + 'out',
                  'conversation' + ch + 'unknown', 'please' + ch + 'log in'):
            t = tx(s)
            F += [f'GF {t}', f'GC {t}', f'AF {t}', f'AC {t}', f'NS {t}', f'LC {t}', f'CK 0 - {t} 0', f'CC 0 - {t}']
        F += [f'CK 1 {tx("overloaded" + ch)} {tx(ch)} 0', f'CC 1 {tx("overloaded" + ch)} {tx(ch)}']
        for s in (ch, ch + 'Title' + ch, 'T' + ch + '— hook \'x\' asks:', 'T —' + ch + 'hook \'x\' asks:'):
            F += [f'PT 1 {tx(s)}', f'LN {tx(s)}', f'CL {tx(s)} 1']
        F += [f'AK 1 {tx("grep" + ch)} 1 {tx("read" + ch)} 0', f'AK 1 {tx("image_" + ch)} 0 - 0']
        for s in (ch, 'a' + ch + '\tA', 'a\t' + ch + 'A' + ch, ch + 'a' + ch + '\tA' + ch + 'B'):
            F += [f'PM {tx(s)}', f'MS 1 0 {tx(s)} -', f'MO {tx(s)}']
    # empty reason / title / output; plain_title absent and present-but-empty
    F += ['GF -', 'GC -', 'AF -', 'AC -', 'NS -', 'LC -', 'CK 0 - - 0', 'CC 0 - -', 'CK 1 - - 0', 'CC 1 - -',
          'PT 0 -', 'PT 1 -', 'PM -', 'MO -', 'PV -', 'MS 1 0 - -', 'MS 0 0 - -']
    # clip: limit 0, 1, the length, and a cut inside a surrogate pair
    for s in ('', 'a', 'abcdef', E, 'ab' + E + 'cd'):
        units = len(s.encode('utf-16-le')) // 2
        F += [f'CL {tx(s)} {k}' for k in sorted({0, 1, units, 3, max(units - 1, 0), units + 1})]
    F += [f'LN {tx(s)}' for s in ('', '\n', 'a\n\n')]
    # one model line, a duplicate id, a \r\n line, a tab-only name; exit code absent, 0, 1, -1
    for s in ('m\tM', 'm\tM\nm\tN', 'm\tM\r\n', 'm\t\t', 'm\t'):
        F.append(f'PM {tx(s)}')
        F += [f'MS 0 0 {tx(s)} -', f'MS 1 0 {tx(s)} -', f'MS 1 1 {tx(s)} -', f'MS 1 -1 {tx(s)} -']
    # a version part past 2^53
    F += [f'PV {tx(s)}' for s in ('9007199254740993.2.3', '1.9007199254740992.3', '1.2.340282366920938463463374607431768211456')]
    # every FailureKind and FailureCause the classifiers can give (policy, sandbox, local-input: none of them can)
    for s in ('quota', 'too long', 'try again', 'overloaded', '401 unauthorized', 'nothing', 'api error: 529',
              'prompt is too long', 'usage limit'):
        t = tx(s)
        F += [f'GF {t}', f'GC {t}', f'AF {t}', f'AC {t}', f'CK 0 - {t} 0', f'CC 0 - {t}']
    # every ActivityKind the classifier can give (note, notice: it cannot), and name / acpKind absent against ""
    F += [f'AK 1 {tx(n)} 0 - 0' for n in ('run_terminal_command', 'write', 'read_file', 'grep', 'list_dir',
                                         'spawn_subagent', 'todo_write', 'image_x', 'x')]
    F += [f'AK 0 - 1 {tx("think")} 0', 'AK 0 - 0 - 1', 'AK 0 - 0 - 0', 'AK 1 - 0 - 0', 'AK 0 - 1 - 0', 'AK 1 - 1 - 0']
    return F


def gen_cases():
    r = random.Random(args.seed)
    L = fixed()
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
    MINS = [[1, 2, 16], [], [0], [1], [0, 0, 0], [5, 4]]
    VERS = [[], [1], [1, 2], [1, 2, 15], [1, 2, 16], [1, 2, 17], [1, 3], [0, 9, 99], [2], [1, 2, 16, 1], [0], [0, 0],
            [4], [9007199254740991, 0, 0]]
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
            v = [r.choice([0, 1, 2, 3, 16, 4]) for _ in range(r.randint(0, 4))]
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


def build(backend, tag, root=None, flags=()):
    """root: optional mutant root.pruv. Returns (exe, err)."""
    root = root or ROOT
    out = WORK / tag
    out.mkdir(exist_ok=True)
    sol = g.compile_pruv('rs', str(root), str(out), backend, ['--manifest', str(manifest(root)), *flags])
    if sol['rc']:
        return None, sol['errors'] or sol['stderr']
    extra = []
    if sol['ll']:
        extra, err = g.build_llvm_objects(sol['ll'], 'failkind', str(out))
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
    (WORK / 'cases.txt').write_text('\n'.join(cases) + '\n')
    lair = lair_copy()
    p = subprocess.run(['node', '--max-old-space-size=8192', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.txt')],
                       capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    expect = p.stdout.split('\n')[:-1]
    assert len(expect) == len(cases), (len(expect), len(cases))
    print(f'judged: {len(cases)} cases ({len(fixed())} fixed)')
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
    ('kind_think', 'if is_text(acp_kind, "think") {', 'if is_text(name, "think") {'),
    ('image_prefix', 'text_starts(name, "image_")', 'text_starts(name, "image")'),
    ('model_128', '|| len(id) > 128 ||', '|| len(id) > 129 ||'),
    ('agy_perm', '|| has_ci(reason, "permission denied")', '|| has_ci(reason, "permission")'),
    ('agy_exhausted', 'gap_ci(reason, "resource", "exhausted")', 'has_ci(reason, "resource exhausted")'),
    ('lost_80', 'lost_within(t, i + 12, 80, false)', 'lost_within(t, i + 12, 79, false)'),
    ('lost_40', 'lost_within(t, i + k, 40, true)', 'lost_within(t, i + k, 41, true)'),
    ('lost_words', '|| at_ci(t, i, "unknown") || at_ci(t, i, "invalid") {', '|| at_ci(t, i, "invalid") {'),
    ('sat', 'if v > SAFE_INT {\n      return SAFE_INT;', 'if v > SAFE_INT + 1 {\n      return SAFE_INT;'),
    # `v <= m` under `v != m` and a dropped `\r$` strip (every piece is trimmed after it) are equivalent; these are not
    ('older_cmp', 'let mut v: u64 = 0;\n    if index < len(version) {', 'let mut v: u64 = 1;\n    if index < len(version) {'),
    ('tab_split', 'while tab < b && output[tab] != 9', 'while tab < b && output[tab] != 32'),
    ('dedupe', 'if model_ok(id) && !listed(models, id) {', 'if model_ok(id) {'),
    ('label_trim', '          nhi = trim_hi(output, nlo, b);', '          nhi = b;'),
    ('state_code', 'if c != 0 {', 'if c < 0 {'),
    ('claude_billing', 'is_text(kind, "billing_error")', 'is_text(kind, "billing")'),
    ('claude_conn', '|| has_ci(message, "connection error")', '|| has_ci(message, "connection")'),
    ('claude_529', 'has_ci(message, "overloaded") || word_ci(message, "529") {', 'has_ci(message, "overloaded") || has_ci(message, "529") {'),
    # one per new enum mapping
    ('kind_arm_swap', '|| has_ci(message, "too many tokens") {\n    return FailureKind::ContextWindow;',
     '|| has_ci(message, "too many tokens") {\n    return FailureKind::UsageLimit;'),
    ('action_swap', 'action: Some(ToolAction::Search)', 'action: Some(ToolAction::List)'),
    ('ready_empty', '      if len(models) == 0 {\n        return ModelsVerdict::Unknown;\n      }\n', ''),
]


def run_mutants(cases, expect):
    mdir = WORK / 'mutants'
    mdir.mkdir(exist_ok=True)
    src = ROOT.read_text()

    def one(m):
        name, old, new = m
        assert src.count(old) == 1, (name, src.count(old))
        d = mdir / name
        d.mkdir(exist_ok=True)
        (d / 'root.pruv').write_text(src.replace(old, new))
        exe, err = build('rust', f'mut_{name}', d / 'root.pruv')
        if err:
            code = err[0].get('code') if isinstance(err, list) and err and isinstance(err[0], dict) else None
            status = f'rejected ({code})' if code else f'BROKEN ({str(err)[:80]})'
            if code in ('verify_unknown', 'verify_resource_limit', 'verify_timeout'):
                # an unknown is not a refutation: run the unverified build on the cases as well
                exe2, err2 = build('rust', f'mut_{name}_nv', d / 'root.pruv', ['--no-verify'])
                res, rerr = (None, err2) if err2 else compare(exe2, cases, expect, lanes=('pruv',))
                status += '; unverified build ' + ('failed' if rerr else f'detected ({len(res[0])} cases)' if res[0] else 'SURVIVED')
        else:
            res, rerr = compare(exe, cases, expect, lanes=('pruv',))
            status = 'detected (runner failed)' if rerr else f'detected ({len(res[0])} cases)' if res[0] else 'SURVIVED'
        print(f'mutant {name}: {status}', flush=True)
        return {'mutant': name, 'status': status}
    # mutants verify in parallel (one compiler process each); each has its own folder
    from concurrent.futures import ThreadPoolExecutor
    with ThreadPoolExecutor(6) as ex:
        results = list(ex.map(one, MUTANTS))
    (WORK / 'mutants.json').write_text(json.dumps(results, indent=1))
    return any(r['status'].endswith('SURVIVED') or r['status'].startswith('BROKEN') for r in results)


# ---------------------------------------------------------------- structure (types, fns, per-fn branch spots)
def types_of(src):
    """[(kind, name, variants or field names)] in order"""
    out = []
    # a variant's payload: Pruv names it (`Ready(models: T)`), Rust does not (`Ready(T)`)
    src = re.sub(r'\((\w+): ', '(', re.sub(r'//.*', '', src))
    for kind, name, body in re.findall(r'^(?:pub )?(struct|enum) (\w+) \{(.*?)\}', src, re.M | re.S):
        items = [x.strip() for x in body.split(',') if x.strip()]
        names = [re.sub(r'^pub ', '', x).split(':')[0].strip() + ':' + x.split(':', 1)[1].strip() if ':' in x else x
                 for x in items]
        out.append((kind, name, names))
    return out


def fn_body(src, name):
    """the body of a top-level fn, without comments, Pruv contracts and assert lines"""
    one = re.search(r'^(?:pub )?fn ' + name + r'\b[^\n]*\{[^\n]*\}$', src, re.M)
    if one:
        text = one.group(0)
    else:
        text = re.search(r'^(?:pub )?fn ' + name + r'\b.*?^}', src, re.M | re.S).group(0)
    text = re.sub(r'//.*', '', text)
    contract = re.search(r'^\{$', text, re.M)
    body = text[contract.start():] if contract else text[text.index('{'):]
    return '\n'.join(x for x in body.split('\n') if not x.strip().startswith(('assert ', 'invariant ', 'decreases ')))


def run_structure():
    hand = HAND.read_text()
    root = ROOT.read_text()
    ht, rt = types_of(hand), types_of(root)
    hf = re.findall(r'^(?:pub )?fn (\w+)', hand, re.M)
    rf = re.findall(r'^(?:pub )?fn (\w+)', root, re.M)
    diffs = (ht != rt) + (hf != rf)
    print(f'types ({len(ht)} / {len(rt)}) {[t[1] for t in ht]} equal {ht == rt}\nfns hand {hf}\nfns root {rf}')

    def shape(name, body):
        """loops, ifs, matches, calls of this file's fns in order"""
        # Pruv guards each `subview` with `is_char_boundary` (a proof the hand slice does by panicking): not a branch
        # of the source, so the guard and a fallback arm it alone needs are left out of the count
        guards = len(re.findall(r'\bif is_char_boundary', body))
        return (len(re.findall(r'\b(?:while|for|loop) ', body)), len(re.findall(r'\bif ', body)) - guards,
                len(re.findall(r'\bmatch ', body)),
                [x for x in re.findall(r'\b(\w+)\(', body) if x in hf and x != name])
    for f in hf:
        h, r = shape(f, fn_body(hand, f)), shape(f, fn_body(root, f))
        print(f'  {f}: loops/ifs/matches {h[:3]} / {r[:3]}, calls {h[3]}{"" if h == r else f"  DIFF root calls {r[3]}"}')
        diffs += h != r
    print(f'structure diff vs hand: {diffs} (over {len(ht)} types and {len(hf)} fns)')
    return bool(diffs)


# ---------------------------------------------------------------- perf (smoke)
def memory(exe, cell, lane):
    """allocations and peak heap of one lane run, and the max RSS (KB) of that process"""
    p = subprocess.Popen([str(exe), 'mem', *cell, lane], stdout=subprocess.PIPE, text=True)
    out = p.stdout.read()
    _, status, usage = os.wait4(p.pid, 0)
    p.returncode = os.waitstatus_to_exitcode(status)
    assert p.returncode == 0, (lane, p.returncode)
    rss = usage.ru_maxrss // 1024 if sys.platform == 'darwin' else usage.ru_maxrss
    return {**json.loads(out), 'rss_kb': rss}


def run_perf():
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); continue
        print(f'\nrs/{backend} perf, smoke (hand and Pruv rounds alternate; median ns over {args.rounds} rounds; '
              f'ratio = Pruv / hand; Pruv/hand allocs, peak heap bytes, max RSS KB)', flush=True)
        for cell in args.cells.split(','):
            cell = cell.split(':')
            p = subprocess.run([str(exe), 'perf', str(args.rounds), *cell], capture_output=True, text=True, timeout=3600)
            if p.returncode:
                print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); break
            rows = {j['lane']: j for j in map(json.loads, p.stdout.splitlines())}
            for lane, j in rows.items():
                if lane.endswith('_pruv'):
                    name = lane[:-5]
                    h = rows[name + '_hand']
                    mp, mh = memory(exe, cell, lane), memory(exe, cell, name + '_hand')
                    print(f"  {name:<9} {j['n']:<16} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} "
                          f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {mp['allocs']}/{mh['allocs']} "
                          f"heap {mp['peak_heap']}/{mh['peak_heap']} rss {mp['rss_kb']}/{mh['rss_kb']}"
                          f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}", flush=True)


failed = False
if args.only == 'structure':
    sys.exit(1 if run_structure() else 0)
g, run = c.configure(WORK)
if args.only in (None, 'cases', 'mutants'):
    cases, expect = judged_cases()
    if args.only in (None, 'cases'):
        failed |= run_cases(cases, expect)
    if args.only in (None, 'mutants'):
        failed |= run_mutants(cases, expect)
if args.only is None:
    failed |= run_structure()
if args.only in (None, 'perf'):
    run_perf()
sys.exit(1 if failed else 0)
