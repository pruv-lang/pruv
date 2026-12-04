"""LMAP-AJ runner: generated cases (boundaries + random) judged by Node on the Lair source at 657ef63e, hand Rust and
Pruv compared on rs/rust and rs/llvm; mutants of root.pruv; a structure check; a small perf cell (M/L) against hand.
On rs/llvm the target / mark entries take (str, bool, Vec<String>), which the backend refuses (LMAPAJ-G1): the full
root must fail with exactly that codegen/unsupported_type error, and the lane then builds the same root with those three
entries made private (`fn`, not `pub fn`) and runs the key / shellScripts cases; T / M print `wait`.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import sys
sys.dont_write_bytecode = True
import argparse, importlib.util, json, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path('/Users/spica4345/Projects/lair')
LAIR_COMMIT = '657ef63e'
SRC = 'src/backend/shell-delegation-check.ts'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=3000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--sizes', default='2000,20000', help='perf n for the M and L cells')
ap.add_argument('--lair-copy', help=f'a folder holding {SRC} at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/shelldeleg.rs'
ENTRIES = ('shell_delegation_target_name', 'shell_delegation_target_kind', 'shell_delegation_mark')
LLVM_WAIT = {'stage': 'codegen', 'code': 'unsupported_type',
             'message': 'host entry crate::{} has owned collections in its signature, which have no C ABI'}

# The judged lines: the whole file at 657ef63e is 427 lines; lines 1..29 are the header comment, lines 30..427 (from
# `export type ShellDelegationHit` to the end of shellDelegationMark) are loaded. The line count, the first and the last
# line are asserted, so a different file cannot pass for this one.
FIRST = "export type ShellDelegationHit = { name: string; kind: 'script' | 'engine' };"
LAST = '  return rest === undefined ? undefined : scan(rest, windows, 0)?.name;'
# spec.ts: the port's rules. KD-1: `\s` and `trim()` are ASCII 9..13 and 32. KD-2: `toLowerCase()` is ASCII.
WS = '\\t\\n\\v\\f\\r '
SPEC_PRELUDE = ("const T = (s: string) => s.replace(/^[\\t\\n\\v\\f\\r ]+|[\\t\\n\\v\\f\\r ]+$/g, '');\n"
                "const L = (s: string) => s.replace(/[A-Z]/g, c => String.fromCharCode(c.charCodeAt(0) + 32));\n")


def spec_line(line):
    line = line.replace('[\\s\\S]', '\u0001').replace('[^\\s', '[^' + WS).replace('\\s', '[' + WS + ']').replace('\u0001', '[\\s\\S]')
    line = line.replace('raw.trim()', 'T(raw)')
    line = re.sub(r'(\w+)\.toLowerCase\(\)', r'L(\1)', line)
    line = line.replace("name.replace(SCRIPT_EXTENSION, '').toLowerCase()", "L(name.replace(SCRIPT_EXTENSION, ''))")
    return line


def source_text():
    if args.lair_copy:
        return (Path(args.lair_copy) / SRC).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{SRC}'], capture_output=True, text=True,
                          check=True).stdout


def lair_copy():
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    lines = source_text().split('\n')
    assert len(lines) == 428 and lines[427] == '' and lines[29] == FIRST and lines[425] == LAST, 'not the 657ef63e file'
    body = lines[29:427]
    s = '\n'.join(body) + '\n'
    (dst / 'shelldeleg.ts').write_text(s)
    t = '\n'.join(spec_line(x) for x in body) + '\n'
    assert t.count('\\s') == t.count('[\\s\\S]') == 2 and '.trim()' not in t and '.toLowerCase()' not in t, 'KD edits'
    assert s.count('\\s') == 20 and s.count('.trim()') == 1 and s.count('.toLowerCase()') == 3, 'every KD site is edited'
    (dst / 'spec.ts').write_text(SPEC_PRELUDE + t)
    return dst


# ---------------------------------------------------------------- cases
def hx(s):
    return s.encode('utf-8').hex()


KEYS = [[], ['my-delegate'], ['my-delegate.sh', 'Run.CMD'], [' x.ps1 ', 'X', '', '  '], ['A.SH', 'a', 'a.exe'],
        ['\u00c4b.sh'], ['\u00a0name\u00a0'], ['tool.Bat', 'deep/path.sh', 'w\\in.ps1'], ['.sh', 'x.sh.sh', 'é.EXE']]
ENGINE_FORMS = [
    'claude -p hi', 'claude --print x', 'claude --print=x', 'claude mcp -p', 'claude -p mcp', 'claude --model mcp -p hi',
    'claude --system-prompt mcp -p hi', 'claude --version -p', 'claude -- -p', 'claude -h -p', 'claude', 'claude "hi"',
    'claude --allowedTools a b -p', 'claude -r x -p', 'claude doctor', 'claude -dp x',
    'codex exec x', 'codex e x', 'codex -m o3 exec x', 'codex --model exec x', 'codex app-server', 'codex exec --help',
    'codex -- exec', 'codex -c k=v e', 'codex login', 'codex',
    'grok -p q', 'grok -p=q', 'grok agent stdio', 'grok -m x -p', 'grok --model -p', 'grok login -p',
    'agy -p=x', 'agy -p x', 'agy models', 'agy --mode x -p', 'opencode run x', 'opencode --port 1 run', 'opencode acp',
    'opencode -m run x', 'opencode run --help', 'gemini -p x', 'gemini --prompt=x', 'gemini --prompt x', 'gemini -m -p x',
    'gemini mcp -p', 'qwen -p x', 'qwen --acp', 'qwen -o json -p', 'kiro-cli chat', 'Claude -p x', 'CLAUDE.EXE -p x',
    'claude.cmd -p x', 'codex.ps1 exec', '/usr/bin/claude -p x', 'C:\\bin\\claude.exe -p x', './claude -p',
]
WRAP_FORMS = [
    'env claude -p x', 'env -u X claude -p', 'env -C d claude -p', 'env A=1 claude -p', 'env -S "claude -p x"',
    'env -S\'claude -p\'', 'env --split-string="claude -p"', 'env --split-string \'codex exec\'', 'env -S', 'env -S $X',
    "env -S 'claude \\\"-p\\\"'", "env -S 'my\\_delegate'", "env -S '\"a\\cb\" claude -p'", "env -S '#c claude -p'",
    "env -S 'x\\c' claude -p", "env -S '\"un'", "env -S 'a b' -p", "env -S 'claude' -p", 'env -S"claude\\t-p"',
    'exec -a n claude -p', 'sudo -u root claude -p x', 'sudo -E claude -p', 'nice -n 5 claude -p', 'nice 5 claude -p',
    'timeout 10 claude -p', 'timeout 1.5s claude -p', 'timeout -s KILL 5 claude -p', 'timeout -k 1 2 claude -p',
    'xargs -I {} claude -p {}', 'xargs -n1 claude -p', 'nohup claude -p &', 'time claude -p', 'stdbuf -o0 claude -p',
    'setsid claude -p', 'command claude -p', 'command -v claude -p', 'command -V claude', 'command -pv claude',
    'builtin claude -p', '! claude -p', '{ claude -p; }', 'if claude -p; then x; fi', 'while codex exec; do :; done',
    'then claude -p', 'else claude -p', 'elif claude -p', 'until claude -p', 'do claude -p', 'X=1 Y=2 claude -p',
    '2>/dev/null claude -p', '>out claude -p', 'X=$Y claude -p', '$X claude -p', 'env - claude -p', 'env -- claude -p',
    'env', 'sudo', 'xargs', 'env -i claude -p', 'sudo -- claude -p', 'toString claude -p', 'constructor claude -p',
    '__proto__ claude -p', 'hasOwnProperty -p',
]
SHELL_FORMS = [
    "sh -c 'claude -p x'", "bash -c \"codex exec\"", "zsh -lc 'grok -p'", 'dash -c', 'ksh -c $X', 'bash -x -c "claude -p"',
    'bash my-delegate.sh', 'bash -x ./my-delegate', 'sh x.sh', 'bash', 'sh -e', "eval 'claude -p'", 'eval claude -p',
    'eval "$(claude -p)"', 'echo $(claude -p x)', 'echo `claude -p`', 'echo "$(codex exec x)"', 'echo "`grok -p`"',
    'echo $(echo $(echo $(claude -p)))', 'echo $(echo $(echo $(echo $(claude -p))))',
    "sh -c \"sh -c 'sh -c \\\"claude -p\\\"'\"", "sh -c \"sh -c 'sh -c \\\"sh -c x; claude -p\\\"'\"",
    'echo $(', 'echo `x', 'echo "x', "echo 'x", 'echo \\', 'a\\\nb', 'echo "a\\"b" claude', "echo 'claude -p'",
    'echo claude -p', 'my-delegate', './my-delegate.sh', '/opt/my-delegate.sh arg', 'MY-DELEGATE.SH', 'my-delegate.sh.bak',
    'x/my-delegate', 'my-delegate # claude', '# claude -p\nls', 'ls # x\nclaude -p', 'echo a#b; claude -p', 'ls;claude -p',
    'ls&&claude -p', 'ls||codex exec', 'ls|grok -p', 'ls\nclaude -p', '(claude -p)', '$(claude -p)', 'a=$(claude -p)',
    'x() { claude -p; }', 'x () { claude -p; }', 'function x { claude -p; }', 'function x() { claude -p; }',
    'claude() { :; }', 'claude ()', 'function claude', 'function', 'f() ( claude -p )', 'my-delegate() { :; }; ls',
    'echo ( )', 'a b() { claude -p; }', 'cat <<EOF\nclaude -p\nEOF', "cat <<'EOF'\n$(claude -p)\nEOF",
    'cat <<EOF\n$(claude -p)\nEOF', 'cat <<EOF\n`codex exec`\nEOF', 'cat <<-EOF\n\tclaude -p\n\tEOF\nls',
    'cat <<"E1" ; claude -p\nbody\nE1', 'cat <<EOF\nnever closed', 'cat <<<claude -p', 'cat << EOF\nx\n EOF \nclaude -p',
    'cat <<A <<B\nx\nA\ny\nB\nclaude -p', 'cat <<EOF\n\\$(claude -p)\nEOF', 'cat <<EOF\n$(echo\nEOF\nclaude -p',
    'cat <<EOF | claude -p\nx\nEOF', 'cat <<E_1 rest\nx\nE_1', 'cat <<EOF\r\nx\r\nEOF\r\nclaude -p',
    'cat <<EOF\u2028x\u2028EOF\u2028claude -p', 'x\u2028claude -p',
]
WIN_FORMS = [
    '& "C:\\tools\\my-delegate.cmd"', '& claude -p', '. ./my-delegate.ps1', 'call my-delegate.bat', 'start claude -p',
    'Start-Process -FilePath x', 'start /b claude -p', 'start /wait /B my-delegate', 'Start-Process -Verb runAs claude -p',
    'saps -WindowStyle Hidden claude -p', 'start -argumentlist', 'start', "iex 'claude -p'", 'Invoke-Expression "codex exec"',
    'cmd /c claude -p', 'cmd /C "claude -p"', 'cmd /k x', 'cmd /r grok -p', 'cmd /d x', 'cmd', 'powershell -Command claude -p',
    'pwsh -c "claude -p"', 'pwsh -co x', 'powershell -comm claude -p', 'pwsh -File my-delegate.ps1', 'pwsh -f x.ps1',
    'pwsh -fil C:\\x\\my-delegate.ps1', 'powershell -NoProfile -Command "& claude -p"', 'pwsh -File', 'pwsh $x -c y',
    'PowerShell.EXE -c claude -p', 'CMD.exe /c claude -p', 'echo `"x`" claude', 'claude `\n-p', 'claude `\r\n-p', 'x `',
    "echo 'it''s' ; claude -p", 'echo "a""b"; codex exec', "@'\nclaude -p\n'@\nls", '@"\nclaude -p\n"@', "@' \r\nx\r\n'@ ; grok -p",
    "@'\nx", 'function f { claude -p }', 'function F($a) { claude -p }', 'FUNCTION f{ x }; claude -p', 'function f($a', 'C:\\my-delegate.cmd',
    'a\\b\\my-delegate', '.\\my-delegate.ps1 -x', 'my-delegate.EXE',
]
PIECES = ['claude', '-p', '--print', 'codex', 'exec', 'e', 'grok', 'agy', '-p=x', 'opencode', 'run', 'gemini', 'qwen',
          '--prompt', 'mcp', '--model', 'm', '--', '-h', '--version', 'env', '-S', 'sudo', '-u', 'timeout', '5', 'nice',
          'xargs', 'command', '-v', 'sh', 'bash', '-c', 'eval', 'my-delegate', 'x.sh', 'Run.cmd', 'X=1', '2>e', '$X',
          'function', 'f', '()', '{', '}', '(', ')', ';', '&', '|', '&&', '\n', '#', "'", '"', '`', '$(', '\\', '<<EOF',
          'EOF', "<<'Q'", 'Q', 'start', 'call', '.', 'iex', 'cmd', '/c', 'pwsh', '-File', '-Command', 'Claude.EXE',
          'C:\\a\\claude', 'a/b/claude', '\u00a0', '\u3000', '\t', 'ä', '한', '😀', 'İ', '\u2028', '\r\n', "''", '""',
          'then', '!', 'exec', '-a', '--split-string=', '\\_', '\\c', '\\t', '-x', 'k=v']


def rand_text(r):
    k = r.random()
    if k < 0.5:
        pool = r.choice([ENGINE_FORMS, WRAP_FORMS, SHELL_FORMS, WIN_FORMS])
        parts = [r.choice(pool)]
        for _ in range(r.randint(0, 2)):
            parts.append(r.choice(['; ', ' && ', ' | ', '\n', ' ']) + r.choice(ENGINE_FORMS + SHELL_FORMS + WRAP_FORMS))
        t = ''.join(parts)
        if r.random() < 0.3:
            t = r.choice(['echo $(', 'sh -c "', "bash -c '", 'eval ', 'env -S "', '`', 'x() { ', 'cmd /c ']) + t + r.choice([')', '"', "'", '', '`', '; }'])
        return t
    out = []
    for _ in range(r.randint(1, 14)):
        out.append(r.choice(PIECES))
        out.append(r.choice([' ', ' ', ' ', '', '\t', ';', '\n']))
    return ''.join(out)


def gen_cases():
    r = random.Random(args.seed)
    texts = [''] + ENGINE_FORMS + WRAP_FORMS + SHELL_FORMS + WIN_FORMS
    texts += [rand_text(r) for _ in range(args.random)]
    # pinned (text, keys): a key with an inner tab meets env -S's \\t escape; -V is a help word
    pinned = [("env -S 'a\\tb'", ['a\tb']), ('env -S "a\\tb" x', ['a\tb']), ("env -S 'a\\nb'", ['a\nb']),
              ("env -S 'a\\vb\\fc\\rd'", ['a\vb\fc\rd']), ('claude -V -p x', []), ('grok -V -p', []),
              ('codex -V exec', []), ('env -u X claude -p', []), ('env -C d claude -p', [])]
    cases = []
    for t, ks in pinned:
        for w in (0, 1):
            for op in 'TM':
                cases.append({'p': op, 'w': w, 'k': ['k' + hx(k) for k in ks], 't': hx(t)})
    keyhex = [['k' + hx(k) for k in ks] for ks in KEYS]
    for i, t in enumerate(texts):
        ks = keyhex[1 + i % (len(KEYS) - 1)] if i % 7 else keyhex[0]
        for w in (0, 1):
            cases.append({'p': 'T', 'w': w, 'k': ks, 't': hx(t)})
            cases.append({'p': 'M', 'w': w, 'k': ks, 't': hx(t)})
    for name in ['', 'a', 'x.sh', 'X.SH', 'x.Sh', '.sh', 'sh', 'a.cmd', 'a.bat', 'a.ps1', 'a.exe', 'a.EXE.exe', 'a.sh ',
                 'a.shx', 'Ä.sh', 'İ.cmd', 'ß', 'a.txt', 'deep/Dir.SH', 'w\\in.Bat', '😀.ps1', 'é', '.EXE']:
        cases.append({'p': 'K', 'w': 0, 'k': [], 't': hx(name)})
    for ks in keyhex:
        cases.append({'p': 'C', 'w': 0, 'k': ks, 't': ''})
        cases.append({'p': 'D', 'w': 0, 'k': ks, 't': ''})
    for _ in range(200):
        ks = ['k' + hx(r.choice(['a', 'A.sh', ' b ', 'B', 'c.EXE', 'Ä', '\u3000x', '', 'x/y.sh', '😀', 'İ.bat']))
              for _ in range(r.randint(0, 5))]
        cases.append({'p': r.choice('CD'), 'w': 0, 'k': ks, 't': ''})
    return cases


def harness_line(cs):
    return f"{cs['p']} {cs['w']} {','.join(cs['k']) or '-'} {cs['t'] or '-'}"


def manifest(root):
    root = Path(root)
    if root == ROOT:
        return MANIFEST
    m = root.parent / 'pruv.json'
    m.write_text(json.dumps({**json.loads(MANIFEST.read_text()), 'root': root.name}))
    return m


def private_entries(root, tag):
    """the same root with the target / mark entries private (the rs/llvm lane, LMAPAJ-G1)"""
    d = WORK / f'{tag}_root'
    d.mkdir(exist_ok=True)
    src = Path(root).read_text()
    for e in ENTRIES:
        assert src.count(f'pub fn {e}(') == 1, e
        src = src.replace(f'pub fn {e}(', f'fn {e}(')
    (d / 'root.pruv').write_text(src)
    return d / 'root.pruv'


def is_llvm_wait(err):
    """the exact refusal of the full root on rs/llvm: codegen/unsupported_type for one of the three entries"""
    if not isinstance(err, list) or len(err) != 1:
        return False
    e = err[0]
    return (e.get('stage'), e.get('code')) == (LLVM_WAIT['stage'], LLVM_WAIT['code']) and \
        e.get('message') in [LLVM_WAIT['message'].format(n) for n in ENTRIES]


def build(backend, tag, root=None):
    """root: optional mutant root.pruv. Returns (exe, err, tm): tm is whether the target / mark entries are in."""
    root = root or ROOT
    tm = True
    if backend == 'llvm':
        out = WORK / f'{tag}_full'
        out.mkdir(exist_ok=True)
        sol = g.compile_pruv('rs', str(root), str(out), backend, ['--manifest', str(manifest(root))])
        if not sol['rc']:
            return None, 'rs/llvm accepted the full root: LMAPAJ-G1 is gone, wire the T / M lanes', True
        if not is_llvm_wait(sol['errors']):
            return None, sol['errors'] or sol['stderr'], True
        root, tm = private_entries(root, tag), False
    out = WORK / tag
    out.mkdir(exist_ok=True)
    sol = g.compile_pruv('rs', str(root), str(out), backend, ['--manifest', str(manifest(root))])
    if sol['rc']:
        return None, sol['errors'] or sol['stderr'], tm
    extra = []
    if sol['ll']:
        extra, err = g.build_llvm_objects(sol['ll'], 'shelldeleg', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs']).replace('@HAND@', str(HAND))
                       .replace('@SB@', '.as_slice()' if backend == 'llvm' else '.as_bytes()'))
    exe = out / 'runner'
    cfg = ['--cfg', 'tm'] if tm else []
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', *cfg, str(harness), '-o', str(exe), *extra], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-3000:])
    return exe, None, tm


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
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=900)
    if p.returncode:
        return None, p.stderr[-500:]
    got = p.stdout.split('\n')[:-1]
    assert len(got) == len(cases)
    diffs, kd, waits = [], [], 0
    for cs, e, line in zip(cases, expect, got):
        h, s = line.split('\t')
        ts, want = e.split('\t')
        if s == 'wait':
            assert h == 'wait' and cs['p'] in 'TM'
            waits += 1
            continue
        if ts != want:                    # only KD-1 / KD-2 make the spec column differ (judge.mjs)
            kd.append(cs['p'])
        res = {'hand': h, 'pruv': s}
        for lane in lanes:
            if res[lane] != want:
                diffs.append((lane, cs, want, res[lane]))
    return (diffs, kd, waits), None


def run_cases(cases, expect):
    failed = False
    for _, backend in c.PAIRS:
        exe, err, tm = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        res, err = compare(exe, cases, expect)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        diffs, kd, waits = res
        by, kinds = {}, {}
        for _, cs, _, _ in diffs:
            by[cs['p']] = by.get(cs['p'], 0) + 1
        for k in kd:
            kinds[k] = kinds.get(k, 0) + 1
        note = '' if tm else f'; wait (LMAPAJ-G1, exact codegen/unsupported_type checked): {waits} T/M cases'
        print(f'rs/{backend}: {len(cases)} cases, {len(diffs)} unexplained differences {by}; KD-1/KD-2 judged by spec: '
              f'{len(kd)} {kinds}{note}')
        for d in diffs[:12]:
            print('  DIFF', str(d)[:500])
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (string edits of root.pruv)
MUTANTS = [
    ('ws_no_cr', 'return b == 32 || (b >= 9 && b <= 13);', 'return b == 32 || (b >= 9 && b <= 12);'),
    ('lower_off', '    return b + 32;\n', '    return b + 31;\n'),
    ('ext_sh', 'fold_at(w, n - 3, ".sh")', 'fold_at(w, n - 3, ".sx")'),
    ('ext_exe_key', '    || fold_at(w, n - 4, ".exe")) {', '    || fold_at(w, n - 4, ".exx")) {'),
    ('win_exe', 'if n >= 4 && (fold_at(w, n - 4, ".exe") ||', 'if n >= 4 && (fold_at(w, n - 4, ".exx") ||'),
    ('key_never', 'if string_eq(vec_get::<String>(keys, i), key) {', 'if string_eq(vec_get::<String>(keys, i), "") {'),
    ('help_V', ' || string_eq(w, "-V");', ';'),
    ('engine_qwen', 'string_eq(key, "qwen")', 'string_eq(key, "qwem")'),
    ('env_tab', '} else if b == 116 {', '} else if b == 117 {'),
    ('depth_cap', '  if depth > 3 {\n    return no_hit();', '  if depth > 2 {\n    return no_hit();'),
    ('eval_name', 'if string_eq(name, "eval") {', 'if string_eq(name, "evil") {'),
    ('codex_e', ' || string_eq(vec_get::<String>(words, sub), "e");', ';'),
    ('fn_count', 'return count == 1 || (count == 2', 'return count == 0 || (count == 2'),
    ('iex', 'key_is(name, true, "iex")', 'key_is(name, true, "iexx")'),
    ('paren_close', 'if j < len(t) && t[j] == 41 {', 'if j < len(t) && t[j] == 40 {'),
    # `-S` in the env value list is dead in the source too (env -S is taken before the option skip), so its mutant is
    # equivalent; `-u` is the live one.
    ('env_u', 'let env: [str; 3] = ["-u", "-C", "-S"];', 'let env: [str; 3] = ["-x", "-C", "-S"];'),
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
        exe, err, _ = build('rust', f'mut_{name}', d / 'root.pruv')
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
        exe, err, tm = build(backend, f'rs_{backend}')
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
        print(f'\nrs/{backend} perf (median ns over {args.rounds} rounds; ratio = Pruv / hand; allocs per round)'
              + ('' if tm else ' — target / mark wait (LMAPAJ-G1)'))
        for (lane, n), j in sorted(rows.items(), key=lambda kv: (kv[0][1], kv[0][0])):
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                print(f"  {lane[:-5]:<9} n={n:<7} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']}"
                      f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}")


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
