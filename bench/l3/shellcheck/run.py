import os, tempfile
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, json, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = 'ff223ee4f'
SRC = 'src/backend/shell-delegation-check.ts'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=3000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--sizes', default='2000', help='perf n for the M and L cells')
ap.add_argument('--lair-copy', help=f'a folder holding {SRC} at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/shelldeleg.rs'

# The judged lines, by number and by the sha256 of the lines joined with '\n' (no trailing newline); the lines before
# them are the file's header comment and are not loaded.
RANGES = [(30, 427, 'b5c013467f62cfe073a89cb775842b49fd2b05c175b12d485dbea6a4057c5b1d')]

def oracle(cases):
    def judge(folder):
        source = Path(folder) / SRC
        code = source.read_text().split('\n')
        for a, b, expected in RANGES:
            assert hashlib.sha256('\n'.join(code[a-1:b]).encode()).hexdigest() == expected
        return subprocess.check_output(['node', HERE / 'oracle.mjs', source, WORK / 'cases.json'], text=True).splitlines()
    (WORK / 'cases.json').write_text(json.dumps(cases))
    if args.lair_copy:
        return judge(args.lair_copy)
    with tempfile.TemporaryDirectory(dir='/tmp', prefix='shadowact1_', suffix='_lair') as folder:
        print(folder, flush=True)
        with subprocess.Popen(['git', '-C', LAIR, 'archive', LAIR_COMMIT, SRC], stdout=subprocess.PIPE) as arc:
            subprocess.run(['tar','-x','-C',folder],stdin=arc.stdout,check=True)
            if arc.wait():
                raise RuntimeError('archive failed')
        return judge(folder)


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


def sh_wrap(t, levels):
    """t inside `levels` nested `sh -c "..."`"""
    for _ in range(levels):
        t = 'sh -c "' + t.replace('\\', '\\\\').replace('"', '\\"').replace('$', '\\$') + '"'
    return t


# Fixed cases (LMAPWXWY-T1): inputs the random generator rarely makes, each as target and mark on both platforms with an
# empty, a one-element and a blanks-only key list; the key lists are also judged on their own.
FIXED_TEXTS = [
    '', ' ', ' \t\r\n\v\f ', '\u00a0\u3000',
    sh_wrap('claude -p x', 3), sh_wrap('claude -p x', 4), sh_wrap('my-delegate', 3), sh_wrap('my-delegate', 4),
    'echo $(claude -p x', 'echo `claude -p x', 'claude -p "x', "claude -p 'x", 'claude -p x; echo "$(', 'sh -c "claude -p x',
    "cat <<'EOF'\n$(claude -p x)\nEOF", 'cat <<"EOF"\n$(claude -p x)\nEOF', 'cat <<EOF\n$(claude -p x)\nEOF',
    'cat <<<claude -p x', 'cat <<< "$(claude -p x)"', 'cat <<< claude; claude -p x',
    'function f { claude -p x; }', 'f() { claude -p x; }', "env -S 'claude -p x'",
    '& "C:\\tools\\my-delegate.cmd"', 'cmd /c claude -p x', 'pwsh -Command claude -p x', 'cla`ude -p x', 'claude `-p x',
]
FIXED_KEYS = [[], ['my-delegate'], [' ', '\u00a0', '  \t']]


def fixed_cases():
    keyhex = [['k' + hx(k) for k in ks] for ks in FIXED_KEYS]
    cases = [{'p': op, 'w': w, 'k': ks, 't': hx(t)} for t in FIXED_TEXTS for ks in keyhex for w in (0, 1) for op in 'TM']
    cases += [{'p': op, 'w': 0, 'k': ks, 't': ''} for ks in keyhex for op in 'CD']
    cases += [{'p': 'K', 'w': 0, 'k': [], 't': hx(t)} for t in [' ', '\u00a0', 'a', '.cmd']]
    return cases


def gen_cases():
    r = random.Random(args.seed)
    texts = [''] + ENGINE_FORMS + WRAP_FORMS + SHELL_FORMS + WIN_FORMS
    texts += [rand_text(r) for _ in range(args.random)]
    # pinned (text, keys): a key with an inner tab meets env -S's \\t escape; -V is a help word
    pinned = [("env -S 'a\\tb'", ['a\tb']), ('env -S "a\\tb" x', ['a\tb']), ("env -S 'a\\nb'", ['a\nb']),
              ("env -S 'a\\vb\\fc\\rd'", ['a\vb\fc\rd']), ('claude -V -p x', []), ('grok -V -p', []),
              ('codex -V exec', []), ('env -u X claude -p', []), ('env -C d claude -p', [])]
    pinned.extend([("한글.cmd 안녕", [" 한글.sh "]), ("echo " + "한글😀"*4096 + "; codex e", []),
                   ("claude\u3000-p", []), ("ÄB.CMD", ["äb"]), ("invoKe-expression \"codex exec hi\"", []), ("claude\u0085-p", []), ("İΣ.CMD", ["\ufeffİΣ.CMD\u3000"]), ("한글() { codex e; }", [])])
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
    return cases + fixed_cases()


def harness_line(cs):
    return f"{cs['p']} {cs['w']} {','.join(cs['k']) or '-'} {cs['t'] or '-'}"


def build(backend, tag, root=None):
    """root: optional mutant root.pruv. Returns (exe, err)."""
    root = root or ROOT
    out = WORK / tag
    out.mkdir(exist_ok=True)
    sol = g.compile_pruv('rs', str(root), str(out), backend, ['--manifest', str(MANIFEST)])
    if sol['rc']:
        return None, sol['errors'] or sol['stderr']
    extra = []
    if sol['ll']:
        extra, err = g.build_llvm_objects(sol['ll'], 'shelldeleg', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE.parent / 'shelldeleg/harness.rs').read_text().replace('@SOL@', sol['rs']).replace('@HAND@', str(HAND))
                       .replace('@SB@', '.as_slice()' if backend == 'llvm' else '.as_bytes()'))
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-3000:])
    return exe, None


import re
def shapes(src, alloc):
    rows={}
    for f,b in re.findall(r'^(?:pub )?fn (\w+)(.*?)(?=^(?:pub )?(?:fn|struct|enum) |\Z)',src,re.M|re.S):
        rows[f]=(len(re.findall(r'^\s*(?:while|for|loop)\b',b,re.M)),len(re.findall(alloc,b)))
    return rows

def check_structure():
    """root.pruv against the hand: the same fns and the same types (structs / enums with their member names) in file
    order."""
    def fns(src):
        return re.findall(r'^(?:pub )?fn (\w+)', src, re.M)

    def types(src):
        out = []
        for kind, name, body in re.findall(r'^(?:pub )?(struct|enum) (\w+)(?:<[^>]*>)? \{(.*?)\}', src, re.M | re.S):
            members = [re.sub(r'^pub ', '', m.strip()).split(':')[0] for m in body.split(',') if m.strip()]
            out.append((kind, name, tuple(members)))
        return out

    hand, root = (re.sub(r'(?m)//[^\n"]*$', '', p.read_text()) for p in (HAND, ROOT))
    # Empty String/Vec initialization and mem::take allocate no storage.
    hs = shapes(hand, r'String::with_capacity|\.to_lowercase|Vec::new')
    ps = shapes(root, r'string_with_capacity\(|vec_new::|\.to_lowercase')
    diffs = 0
    for name in hs:
        if ps.get(name) != hs[name]:
            print(name, hs[name], ps.get(name))
            diffs += 1
    for what, f in (('fns', fns), ('types', types)):
        if f(hand) != f(root):
            diffs += 1
            print(f'{what} differ: hand {f(hand)}\n  root {f(root)}')
    print(f'structure diff vs hand: {diffs} ({len(fns(root))} fns, {len(types(root))} types in root.pruv; '
          f'{len(fns(hand))} fns, {len(types(hand))} types in hand)')
    return bool(diffs)



if check_structure():
    raise SystemExit('structure mismatch')
cases = gen_cases()
expected = oracle(cases)
assert len(expected) == len(cases)
(WORK / 'cases.txt').write_text('\n'.join(map(harness_line, cases)) + '\n')
def digest(value):
    return hashlib.sha256(value.encode()).hexdigest()
rows = [dict(ts=digest(e)) for e in expected]
for _, backend in c.PAIRS:
    exe, err = build(backend, 'rs_' + backend)
    if err:
        raise SystemExit(str(err)[:2000])
    lines = subprocess.check_output([exe,'cases',WORK / 'cases.txt'],text=True).splitlines()
    assert len(lines) == len(rows)
    bad = []
    for i, line in enumerate(lines):
        h, got = line.split('\t')
        row = rows[i]
        row.update(hand=digest(h))
        row[backend] = digest(got)
        if len(set(row.values())) != 1:
            bad.append((i,cases[i],expected[i],h,got))
    print(backend, len(rows), 'differences', len(bad))
    if bad:
        raise SystemExit(str(bad[:5])[:1800])
    if args.only != 'cases':
        for n in args.sizes.split(','):
            print(subprocess.check_output([exe,'perf',str(args.rounds),n],text=True))
(WORK / 'hashes.json').write_text(json.dumps(rows))
