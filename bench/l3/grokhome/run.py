"""LMAP-BM / LMAP-ZW runner: generated cases (boundaries + random + fixed) judged by Node on the Lair source at dc75b4738
(src/backend/grok-home.ts, and the redactProviderKeys lines of src/backend/provider-accounts.ts), hand Rust and Pruv
compared on rs/rust and rs/llvm; mutants of root.pruv; a structure check; the M / L perf cells against hand.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--cells M,L] [--lair-copy DIR]
          [--no-verify] [--mutants a:b]"""
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, json, math, os, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / 'tests'))
import llvm_lto  # noqa: E402
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = 'dc75b4738'
GROK = 'src/backend/grok-home.ts'
PROV = 'src/backend/provider-accounts.ts'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=3000)
ap.add_argument('--rounds', type=int, default=11)
ap.add_argument('--cells', default='M,L', help='perf cells (README "Perf")')
ap.add_argument('--lair-copy', help=f'a folder holding {GROK} and {PROV} at LAIR_COMMIT (lanes without the Lair repo)')
ap.add_argument('--mutants', help='a slice a:b of MUTANTS')
ap.add_argument('--no-verify', action='store_true', help='pass --no-verify to pruvc')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/grokhome.rs'

# The judged lines at LAIR_COMMIT: (file, first line, last line, sha256 prefix of the lines joined by '\n' plus a final
# '\n'). Each range is asserted by number and hash, so a different file cannot pass. The provider-accounts ranges are
# bench/l3/keyredact's at the same pin.
RANGES = [
    (GROK, 52, 56, 'ab670221ef41443e'),    # ASK_TOOLS, DENY_TOOLS
    (GROK, 59, 59, '02ac3ea2194d6378'),    # grokAsks
    (GROK, 63, 94, '9ece0d36212665d1'),    # CONFIG
    (GROK, 96, 114, '75caff462355a9d7'),   # hookCommand, hookFile
    (GROK, 246, 246, '129bb96b35cd59ab'),  # WORKER_SANDBOX
    (GROK, 251, 254, '7f0cf9618fd38966'),  # RG_START_FAILURE .. isGrepTool
    (GROK, 258, 284, '0d75f2c5254e7d2b'),  # stderrText .. grepStartFailure
    (GROK, 292, 304, 'e912f93e1b05b1b3'),  # toolOutputText
    (GROK, 319, 323, 'b33468b0d0738d17'),  # workerSandboxToml
    (PROV, 15, 16, '401869718bf376a6'),    # redactable value lengths
    (PROV, 27, 27, '4bca5ed072db02f7'),    # REDACTED
    (PROV, 171, 186, 'a47ce6df4592547d'),  # everKeys .. addRedacted
    (PROV, 212, 218, 'f1ce1dc04bdb77a8'),  # redactableValue
    (PROV, 248, 340, 'bf3c25a568c697c7'),  # redactProviderKeys .. failureTable
]
# Glue after the judged lines. hookFile reads engineText(ENGINE_TEXT.grokHook, 'en').ask / .deny (shared/engine-text):
# here engineText returns the pair `setHook` set. tablesOf and setKeys are bench/l3/keyredact's (the Lair tablesOf
# caches the same failure table per form). The module-private names are exported.
GLUE = '''const tablesOf = (form: string) => ({ fail: failureTable(form) });
export function setKeys(keys: string[], escaped: string[]): void {
  everKeys.clear(); everKeysEscaped.clear();
  for (const k of keys) everKeys.add(k);
  for (const e of escaped) everKeysEscaped.add(e);
}
const ENGINE_TEXT = { grokHook: null };
let HOOK = { ask: '', deny: '' };
function engineText(_text: unknown, _lang: string) { return HOOK; }
export function setHook(ask: string, deny: string): void { HOOK = { ask, deny }; }
export { ASK_TOOLS, DENY_TOOLS, CONFIG, hookCommand, hookFile, RG_START_FAILURE, workerSandboxToml };'''
# spec.ts: the port's rules. KD-1: `trim()` and `\s` are ASCII 9..13 and 32. KD-S: a 300-unit cut through a surrogate
# pair leaves the lead surrogate out (the port cuts at a char boundary).
ASCII_TRIM = ".replace(/^[\\t\\n\\v\\f\\r ]+|[\\t\\n\\v\\f\\r ]+$/g, '')"
SPEC_EDITS = [
    ("return name?.trim().toLowerCase() === 'grep';", f"return name?{ASCII_TRIM}.toLowerCase() === 'grep';"),
    ('const err = stderrText(raw?.stderr).trim();', f'const err = stderrText(raw?.stderr){ASCII_TRIM};'),
    ('const body = toolOutputText(update.content, rest).trim();', f'const body = toolOutputText(update.content, rest){ASCII_TRIM};'),
    (".replace(/\\s+/g, ' ')).slice(0, 300);", ".replace(/[\\t\\n\\v\\f\\r ]+/g, ' ')).slice(0, 300).replace(/[\\uD800-\\uDBFF]$/, '');"),
]


def source_text(src):
    if args.lair_copy:
        return (Path(args.lair_copy) / src).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{src}'], capture_output=True, text=True,
                          check=True).stdout


def lair_copy():
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    files = {src: source_text(src).split('\n') for src in (GROK, PROV)}
    parts, count = [], 0
    for src, a, b, h in RANGES:
        lines = files[src]
        w = '\n'.join(lines[a - 1:b])
        assert hashlib.sha256((w + '\n').encode()).hexdigest()[:16] == h, (src, a, b)
        parts.append(w)
        count += b - a + 1
    print(f'source: {count} lines in {len(RANGES)} ranges of {GROK} and {PROV} match {LAIR_COMMIT} (number, hash)')
    s = '\n'.join(parts) + '\n' + GLUE + '\n'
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


def esc(s):
    return json.dumps(s, ensure_ascii=False)[1:-1]


def code_i64(t):
    """The port's i64 for a JS exit_code number: integers as they are; NaN and non-integers by class (README "Codes")."""
    x = float(t)
    if x != x:
        return 2
    if math.isfinite(x) and x == int(x):
        return int(x)
    return -1 if x < 0 else 2


ASK = ['run_terminal_command', 'write', 'search_replace', 'use_tool', 'image_gen', 'image_edit', 'image_to_video',
       'reference_to_video', 'workflow']
DENY = ['scheduler_create', 'scheduler_delete', 'send_feedback', 'ask_user_question']
PHRASES = ['failed to launch rg', 'ripgrep could not start', 'ripgrep is not available on this worker',
           'failed to spawn ripgrep', 'ensure ripgrep is installed']
CTRL = [chr(i) for i in range(32)] + ['\x7f']
# JS \s beyond ASCII (KD-1) and look-alikes that are not \s (U+0085, U+200B)
UWS = ['\u00a0', '\u1680', '\u2000', '\u2003', '\u200a', '\u2028', '\u2029', '\u202f', '\u205f', '\u3000', '\ufeff']
NOT_WS = ['\u0085', '\u200b', '\u180e']


def gen_cases():
    r = random.Random(args.seed)
    cases = ['C']
    # grokAsks: every name, near misses, case, padding, '__' at every place, multi-byte
    tools = (ASK + DENY + ['', '_', '__', '___', 'a__', '__a', 'a__b', 'a_b', 'a_ _b', 'x_', 'Write', 'WRITE', 'write ',
             ' write', 'writ', 'writes', 'workflow\0', 'grep', 'read_file', '한__글', '😀__', '_😀_', 'mcp__srv__t'])
    for t in tools:
        cases.append(f'K {hx(t)}')
    # hookCommand: every control char, quotes, backslash, U+2028 / U+2029 (JSON.stringify leaves them), astral, platforms
    reasons = ['', 'plain', "it's", '"q"', '\\', 'a\\"b', '\u2028\u2029', 'é😀한', '</script>', '\x7f', '\ud7ff\ue000'] + CTRL
    # `decision` is an enum now: the two slots that held other words ('' and 'a"b', win32 only) run ask / deny
    for d in ['ask', 'deny', '', 'a"b']:
        for rs in reasons:
            for pl in (0, 1, 2, 3):
                if d in ('ask', 'deny') or pl == 2:
                    word = d if d in ('ask', 'deny') else ('ask' if d == '' else 'deny')
                    cases.append(f'H {hx(word)} {hx(rs)} {pl}')
    for a, d in [('', ''), ('ask me', 'no'), ('a"b\\c\nd', 'x\ty\x01z'), ('é😀', '\u2028'), (''.join(CTRL), "'q'")]:
        for pl in (0, 1, 2, 3):
            cases.append(f'J {hx(a)} {hx(d)} {pl}')
    # RG_START_FAILURE: each phrase, ASCII case, inside text, near misses, non-ASCII letters whose upper case is ASCII
    # (ſ -> S, ı -> I, K (Kelvin) -> k folds to k) which /i without u does not fold
    ptexts = []
    for p in PHRASES:
        ptexts += [p, p.upper(), p.title(), 'x' + p + 'y', 'error: ' + p.upper() + '\n', p[:-1], p[1:], p.replace(' ', '  '),
                   p.replace(' ', '\n')]
    ptexts += ['', 'rg', 'ripgrep', 'enſure ripgrep is installed', 'rıpgrep could not start', 'ripgrep is not available on this worKer',
               'RIPGREP IS NOT AVAILABLE ON THIS WORKER', 'failed to launch rgx', 'Failed to Spawn RipGrep!', '한글 failed to launch rg 한글',
               'failed to launch \u0072g', 'failed to launch ｒg', 'failed to launch r' + 'g' * 3]
    for t in ptexts:
        cases.append(f'P {hx(t)}')
    # isGrepTool: undefined, ASCII trims, Unicode \s (KD-1), case, near misses, non-ASCII look-alikes
    for t in ['grep', 'GREP', 'Grep', ' grep ', '\tgrep\n', '\x0bgrep\x0c', '\rgrep', 'gre', 'grepp', 'greq', 'GREZ', 'gres', 'g rep', '', ' ', 'ǵrep',
              'grеp', 'GRİP', 'grep\0', '\x1cgrep', '\u0085grep'] + [u + 'grep' for u in UWS] + ['grep' + u for u in UWS]:
        cases.append(f'I 1 {hx(t)}')
    cases.append(f'I 0 {hx("grep")}')
    cases.append('I 0 -')
    # grepStartFailure: codes (JS text and the i64), err / body empty or blank, phrases, rg errors, whitespace runs
    # (ASCII and Unicode), 300-unit cuts (ASCII, 2-byte, 3-byte, astral at 299 / 300), keys
    codes = ['0', '1', '2', '3', '-1', '-2', '127', '255', '0.5', '-0.5', '1.5', 'NaN', 'Infinity', '-Infinity', '-0']
    texts = ['', ' ', '\n\t ', 'failed to launch rg', '  Failed To Spawn Ripgrep  ', 'rg: regex parse error:\n  (?<x)\n   ^',
             'a\n\n b\t\tc', 'x\u00a0y', '\u3000', '\u3000rg error\u3000', '\ufeffx', 'tok secretkey1 tok', 'k=se"cret',
             'a' * 299 + '😀', 'a' * 298 + '😀', 'a' * 300 + '😀', 'é' * 299 + '😀', '한' * 301, '😀' * 151, 'a' * 299 + '😀b',
             'secretkey1' * 40, 'x \u2028 y', 'p\u0085q']
    keysets = [([], []), (['secretkey1'], []), (['se"cret'], ['se\\"cret'])]
    for has in ('0', '1'):
        for cd in (codes if has == '1' else ['0']):
            for e in texts:
                for bd in ['', 'failed to launch rg', 'plain body', 'b\u00a0\u00a0c']:
                    k, x = keysets[(len(e) + len(bd)) % 3]
                    cases.append(f'V {has} {cd} {code_i64(cd)} {hx(e)} {hx(bd)} {lst(k)} {lst(x)}')
            for bd in texts:
                k, x = keysets[len(bd) % 3]
                cases.append(f'V {has} {cd} {code_i64(cd)} - {hx(bd)} {lst(k)} {lst(x)}')
    # workerSandboxToml: every control char alone and inside a path, quotes, backslash, astral, U+2028
    vendors = ['', '/a/b c/vendor', 'C:\\Users\\x\\vendor', 'a"b', '\\\\', 'é😀한', '\u2028', '\x7fz'] + CTRL + \
              ['p' + ch + 'q' for ch in CTRL] + [''.join(CTRL)]
    for v in vendors:
        cases.append(f'T {hx(v)}')
    # random
    alpha = ['a', 'b', 'R', 'g', ' ', ' ', '\n', '\t', '\r', '\x0b', '\x0c', '\x01', '"', '\\', "'", '_', 'é', '한', '😀'] + UWS[:4] + NOT_WS[:1]
    words = PHRASES + ['FAILED TO LAUNCH RG', 'rg: error', 'secretkey1', '__']
    keys = ['secretkey1', 'abcdefgh', 'tok😀en1']

    def rtext(n):
        t = ''
        while len(t) < n:
            t += r.choice(words) if r.random() < 0.08 else r.choice(alpha)
        return t
    for i in range(args.random):
        k = i % 6
        if k == 0:
            cases.append(f'K {hx(rtext(r.randint(0, 12)))}')
        elif k == 1:
            cases.append(f'P {hx(rtext(r.randint(0, 80)))}')
        elif k == 2:
            t = (r.choice(['', ' ', '\t', r.choice(UWS)]) + r.choice(['grep', 'GREP', 'grEp', 'gr', rtext(4)])
                 + r.choice(['', ' ', '\n', UWS[0]]))
            cases.append(f'I 1 {hx(t)}')
        elif k == 3:
            cases.append(f'T {hx(rtext(r.randint(0, 40)))}')
        elif k == 4:
            cases.append(f'H {hx(r.choice(["ask", "deny"]))} {hx(rtext(r.randint(0, 40)))} {r.randint(0, 3)}')
        else:
            has = r.choice('01')
            cd = r.choice(codes) if has == '1' else '0'
            e = rtext(r.choice([0, 0, r.randint(1, 60), r.randint(280, 420)]))
            bd = rtext(r.choice([0, r.randint(1, 60), r.randint(280, 420)]))
            ks = r.sample(keys, r.randint(0, 3))
            xs = [esc(x) for x in ks if esc(x) != x]
            cases.append(f'V {has} {cd} {code_i64(cd)} {hx(e)} {hx(bd)} {lst(ks)} {lst(xs)}')
    fixed_cases(cases)
    return cases


# GAPS LMAPWXWY-T1: inputs random generators rarely make: every C0 control character and the JSON / Unicode edge
# characters in every text input, empty texts and lists, a key next to a control character. A lone surrogate cannot
# reach a `str` entry (host side).
FIXED_COUNT = 0


def fixed_cases(cases):
    global FIXED_COUNT
    start = len(cases)

    def verdict(has, cd, e, bd, k=(), x=()):
        cases.append(f'V {has} {cd} {code_i64(cd)} {hx(e)} {hx(bd)} {lst(list(k))} {lst(list(x))}')
    forms = [('0', '0'), ('1', '2'), ('1', '-1')]
    key = 'secretkey1'
    for ch in [chr(k) for k in range(32)] + ['"', '\\', '\u2028', '\u2029', '\ufeff']:
        for t in [ch + 'write', 'write' + ch, ch, 'a' + ch + '__']:
            cases.append(f'K {hx(t)}')
        for pl in (0, 2):
            for d in ('ask', 'deny'):
                cases.append(f'H {hx(d)} {hx(ch + "x" + ch)} {pl}')
            cases.append(f'J {hx(ch + "a")} {hx("d" + ch)} {pl}')
        for t in [ch + 'failed to launch rg', 'failed to launch rg' + ch, 'failed to launch' + ch + 'rg']:
            cases.append(f'P {hx(t)}')
        for t in [ch + 'grep', 'grep' + ch, ch + 'grep' + ch, ch]:
            cases.append(f'I 1 {hx(t)}')
        for t in [ch, '/v' + ch, ch + '/v']:
            cases.append(f'T {hx(t)}')
        for has, cd in forms:
            verdict(has, cd, ch + 'x' + ch, '')
            verdict(has, cd, '', ch + 'failed to launch rg' + ch)
            verdict(has, cd, ch + key + ch, 'b' + ch, [key])
            verdict(has, cd, 'a' + ch, '', [key + ch], [esc(key + ch)])
    for has, cd in [('0', '0')] + [('1', x) for x in ['0', '1', '2', '-1', '0.5', '-0.5', 'NaN', 'Infinity', '-Infinity', '-0']]:
        verdict(has, cd, '', '')
        verdict(has, cd, '', '', [key], [key])
        verdict(has, cd, key, '')
    cases += ['K -', 'P -', 'I 1 -', 'I 0 -', 'T -', 'J - - 0', 'J - - 2', f'H {hx("ask")} - 0', f'H {hx("deny")} - 2']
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


# ---------------------------------------------------------------- mutants (string edits of root.pruv)
MUTANTS = [
    ('ask_name', '    return "image_edit";', '    return "image_edits";'),
    ('deny_name', '    return "send_feedback";', '    return "send_feedbac";'),
    ('asks_count', '  while i < 9\n    invariant i <= 9\n    decreases 9 - i', '  while i < 8\n    invariant i <= 9\n    decreases 9 - i'),
    ('pair_byte', '    if t[i] == 95 && t[i + 1] == 95 {', '    if t[i] == 95 {'),
    ('config_text', 'permission_mode = \\"ask\\"\\n";', 'permission_mode = \\"ask\\" \\n";'),
    ('win32_code', '  if platform == Platform::Win32 {', '  if platform == Platform::Darwin {'),
    ('printf_text', '"printf \'%s\' \'"', '"printf \'%s\'\'"'),
    ('exact_sep', '      out = string_push_char(move out, 124);', '      out = string_push_char(move out, 44);'),
    ('deny_n', '    n = 4;', '    n = 3;'),
    ('ask_pair', '    out = string_push_str(move out, "|__");', '    out = string_push_str(move out, "|_");'),
    ('timeout', '\\"timeout\\": 10\\n', '\\"timeout\\": 1\\n'),
    ('fold_range', '  if c >= 65 && c <= 90 {\n    return c + 32;', '  if c >= 65 && c <= 89 {\n    return c + 32;'),
    ('phrase_text', '    return "failed to spawn ripgrep";', '    return "failed to spawn rg";'),
    ('phrases_count', '  while i < 5\n', '  while i < 4\n'),
    ('grep_len', '  if hi - lo != 4 {', '  if hi - lo < 4 {'),
    ('grep_p', '&& lower_ascii(p) == 112;', '&& lower_ascii(p) >= 112;'),
    ('collapse_one', '        if !is_ws(d) {\n          break;\n        }\n        i = i + 1;\n      }\n      from = i;', '        if true {\n          break;\n        }\n        i = i + 1;\n      }\n      from = i;'),
    ('cut_astral', '    if c >= 240 {\n      w = 2;', '    if c >= 240 {\n      w = 1;'),
    ('cut_300', '  let end: usize = cut_units(string_to_str(short), 300);', '  let end: usize = cut_units(string_to_str(short), 299);'),
    ('code_ok', '      if c == 0 || c == 1 {\n        return None;', '      if c == 0 {\n        return None;'),
    ('code_neg', '      if c < 0 {\n        return Some(IssueKind::Start);', '      if c < -1 {\n        return Some(IssueKind::Start);'),
    ('nocode_body', '      if rg_start_failure(err) || rg_start_failure(body) {', '      if rg_start_failure(err) {'),
    ('nocode_err', '      if len(err) > 0 {\n        return Some(IssueKind::Error);', '      if len(err) > 1 {\n        return Some(IssueKind::Error);'),
    ('err_first', '  if len(err) > 0 {\n    flat = collapse_ws(err);', '  if len(body) == 0 {\n    flat = collapse_ws(err);'),
    ('toml_del', '    if b == 34 || b == 92 || b < 32 || b == 127 {', '    if b == 34 || b == 92 || b < 32 {'),
    ('toml_tab', '      } else if b == 9 {\n        out = string_push_char(move out, 116);\n      } else if b == 13 {', '      } else if b == 8 {\n        out = string_push_char(move out, 116);\n      } else if b == 13 {'),
    ('toml_cr', '        out = string_push_char(move out, 116);\n      } else if b == 13 {\n        out = string_push_char(move out, 114);', '        out = string_push_char(move out, 116);\n      } else if b == 13 {\n        out = string_push_char(move out, 82);'),
    ('error_start', '      return Some(IssueKind::Error);\n    }\n    None => {', '      return Some(IssueKind::Start);\n    }\n    None => {'),
    ('decision_swap', '  if decision == Decision::Deny {\n    word = "deny";', '  if decision == Decision::Ask {\n    word = "deny";'),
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
        for cell in args.cells.split(','):
            p = subprocess.run([str(exe), 'perf', str(args.rounds), cell], capture_output=True, text=True, timeout=1800)
            if p.returncode:
                print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); break
            for line in p.stdout.splitlines():
                j = json.loads(line)
                rows[(j['lane'], j['n'])] = j
        print(f'\nrs/{backend} perf (median ns over {args.rounds} rounds; ratio = Pruv / hand; allocs per round)')
        for (lane, n), j in sorted(rows.items(), key=lambda kv: (kv[0][1], kv[0][0])):
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                print(f"  {lane[:-5]:<8} cell={n} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} "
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
