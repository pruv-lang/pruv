"""LMAP-BM runner: generated cases (boundaries + random) judged by Node on the Lair source at a82308fe
(src/backend/grok-home.ts, and the redactProviderKeys lines of src/backend/provider-accounts.ts), hand Rust and Pruv
compared on rs/rust and rs/llvm; mutants of root.pruv; a structure check; the M / L perf cells against hand.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--cells M,L] [--lair-copy DIR]
          [--no-verify] [--mutants a:b]"""
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, json, math, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path('/Users/spica4345/Projects/lair')
LAIR_COMMIT = 'a82308fe'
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
# '\n', the first line's text). Each range is asserted by number, text and hash, so a different file cannot pass. The
# provider-accounts ranges are bench/l3/keyredact's (that file is the same at 5a1b2e62 and a82308fe).
RANGES = [
    (GROK, 52, 56, 'ab670221ef41443e', "const ASK_TOOLS = ['run_terminal_command', 'write', 'search_replace', 'use_tool', 'image_gen', 'image_edit', 'image_to_video',"),
    (GROK, 59, 59, '02ac3ea2194d6378', "export function grokAsks(tool: string): boolean { return ASK_SET.has(tool) || tool.includes('__'); }"),
    (GROK, 63, 94, '9ece0d36212665d1', 'const CONFIG = `# Lair가 관리하는 파일이다. 앱이 요청마다 이 내용으로 다시 쓴다(Lair docs/notes/grok-engine-2026-09-24.md).'),
    (GROK, 96, 114, '75caff462355a9d7', "function hookCommand(decision: 'ask' | 'deny', reason: string): string {"),
    (GROK, 246, 246, '129bb96b35cd59ab', "export const WORKER_SANDBOX = 'lair-worker-strict';"),
    (GROK, 251, 254, '7f0cf9618fd38966', 'const RG_START_FAILURE = /failed to launch rg|ripgrep could not start|ripgrep is not available on this worker|failed to spawn ripgrep|ensure ripgrep is installed/i;'),
    (GROK, 258, 284, '0d75f2c5254e7d2b', 'function stderrText(value: unknown): string {'),  # stderrText .. grepStartFailure
    (GROK, 292, 304, 'e912f93e1b05b1b3', 'export function toolOutputText(...values: unknown[]): string {'),
    (GROK, 319, 323, 'b33468b0d0738d17', 'function workerSandboxToml(vendor: string): string {'),
    (PROV, 15, 16, '401869718bf376a6', '/** 공통 가림 등록부에 넣을 수 있는 값 길이(OAuth 토큰·MCP 비밀). */'),
    (PROV, 27, 27, '4bca5ed072db02f7', "export const REDACTED = '<redacted>';"),
    (PROV, 171, 186, 'a47ce6df4592547d', '/** 이 프로세스가 한 번이라도 받은 키(8자 이상). 바뀌거나 지워져도 앱이 끝날 때까지 가린다. 디스크에 쓰지 않는다. */'),
    (PROV, 210, 216, 'f1ce1dc04bdb77a8', '/**'),
    (PROV, 238, 330, 'bf3c25a568c697c7', '/** 메모리에 든 연결 계정 키(8자 이상)를 글자 그대로 "<redacted>"로 바꾼다. 패턴 가림보다 앞에 건다(논쟁 1). */'),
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
    for src, a, b, h, first in RANGES:
        lines = files[src]
        w = '\n'.join(lines[a - 1:b])
        assert lines[a - 1] == first, (src, a, lines[a - 1][:60])
        assert hashlib.sha256((w + '\n').encode()).hexdigest()[:16] == h, (src, a, b)
        parts.append(w)
        count += b - a + 1
    print(f'source: {count} lines in {len(RANGES)} ranges of {GROK} and {PROV} match {LAIR_COMMIT} (number, first line, hash)')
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
    for d in ['ask', 'deny', '', 'a"b']:
        for rs in reasons:
            for pl in (0, 1, 2, 3):
                if d in ('ask', 'deny') or pl == 2:
                    cases.append(f'H {hx(d)} {hx(rs)} {pl}')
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
    return cases


GLUE_LLVM = 'impl Text for sol::pruv_owned::PruvOwned<u8> { fn text(&self) -> &[u8] { self.as_slice() } }'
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
        extra, err = g.build_llvm_objects(sol['ll'], 'grokhome', str(out))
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


# ---------------------------------------------------------------- mutants (string edits of root.pruv)
MUTANTS = [
    ('ask_name', '    return "image_edit";', '    return "image_edits";'),
    ('deny_name', '    return "send_feedback";', '    return "send_feedbac";'),
    ('asks_count', '  while i < 9\n    invariant 0 <= i && i <= 9\n    decreases 9 - i', '  while i < 8\n    invariant 0 <= i && i <= 9\n    decreases 9 - i'),
    ('pair_byte', '    if tool[i] == 95 && tool[i + 1] == 95 {', '    if tool[i] == 95 {'),
    ('config_text', 'permission_mode = \\"ask\\"\\n";', 'permission_mode = \\"ask\\" \\n";'),
    ('win32_code', '  if platform == 2 {', '  if platform == 1 {'),
    ('printf_text', '"printf \'%s\' \'"', '"printf \'%s\'\'"'),
    ('exact_sep', '      out = string_push_char(move out, 124);', '      out = string_push_char(move out, 44);'),
    ('deny_n', '    n = 4;', '    n = 3;'),
    ('ask_pair', '    out = string_push_str(move out, "|__");', '    out = string_push_str(move out, "|_");'),
    ('timeout', '\\"timeout\\": 10\\n', '\\"timeout\\": 1\\n'),
    ('fold_range', '  if b >= 65 && b <= 90 {\n    return b + 32;', '  if b >= 65 && b <= 89 {\n    return b + 32;'),
    ('phrase_text', '    return "failed to spawn ripgrep";', '    return "failed to spawn rg";'),
    ('phrases_count', '  while i < 5\n', '  while i < 4\n'),
    ('grep_len', '  if hi - lo != 4 {', '  if hi - lo < 4 {'),
    ('grep_p', '&& lower_ascii(name[lo + 3]) == 112;', '&& lower_ascii(name[lo + 3]) >= 112;'),
    ('collapse_one', '      while i < len(text) && is_ws(text[i])\n', '      while false && is_ws(text[i])\n'),
    ('cut_astral', '    if c >= 240 {\n      w = 2;', '    if c >= 240 {\n      w = 1;'),
    ('cut_300', '  let end: i64 = cut_units(string_to_str(short), 300);', '  let end: i64 = cut_units(string_to_str(short), 299);'),
    ('code_ok', '  if has_code && (code == 0 || code == 1) {\n    return 0;', '  if has_code && code == 0 {\n    return 0;'),
    ('code_neg', '  if has_code && code < 0 {\n    return 1;', '  if has_code && code < -1 {\n    return 1;'),
    ('nocode_body', '    if rg_start_failure(err) || rg_start_failure(body) {', '    if rg_start_failure(err) {'),
    ('nocode_err', '    if len(err) > 0 {\n      return 2;', '    if len(err) > 1 {\n      return 2;'),
    ('err_first', '  if len(err) > 0 {\n    flat = collapse_ws(err);', '  if len(body) == 0 {\n    flat = collapse_ws(err);'),
    ('toml_del', '    if b == 34 || b == 92 || b < 32 || b == 127 {', '    if b == 34 || b == 92 || b < 32 {'),
    ('toml_tab', '      } else if b == 9 {\n        out = string_push_char(move out, 116);\n      } else if b == 13 {', '      } else if b == 8 {\n        out = string_push_char(move out, 116);\n      } else if b == 13 {'),
    ('toml_cr', '        out = string_push_char(move out, 116);\n      } else if b == 13 {\n        out = string_push_char(move out, 114);', '        out = string_push_char(move out, 116);\n      } else if b == 13 {\n        out = string_push_char(move out, 82);'),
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
