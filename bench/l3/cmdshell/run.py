"""LMAP-EX runner: generated cases (boundaries + random) judged by Node on the Lair source at 5ee126a9
(src/backend/shell-delegation-guard.ts l13-75 and src/backend/command-run.ts l11-218 with a stub for imports, fs, fork,
process, console and timers), hand Rust and Pruv compared on rs/rust and rs/llvm (chooseShell through shell_pick /
lc_arg / ps_command, commandEnvironment through env_keep_mask, commandResultFile, runCommand outcomes through the host
loop of harness.rs over outcome_phase / outcome_reaped / outcome_stopped, scriptText, guardFileName, isGuardFile,
writeIfChanged, prepareShellDelegationGuard through the host loop over guard_plan / guard_file_state / write_step /
guard_active); mutants of root.pruv; a structure check; perf smoke cells against hand (env_keep on 100,000 keys (L);
guard_name on 100,000 names (L); guard_plan 1,000 calls over 200 files (M)).
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--cells M,L] [--lair-copy DIR]
          [--no-verify] [--mutants a:b]"""
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, itertools, json, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path('/Users/spica4345/Projects/lair')
LAIR_COMMIT = '5ee126a9'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=3000)
ap.add_argument('--rounds', type=int, default=11)
ap.add_argument('--cells', default='M,L', help='perf cells')
ap.add_argument('--lair-copy', help='a folder holding the SOURCES files at LAIR_COMMIT (lanes without the Lair repo)')
ap.add_argument('--mutants', help='a slice a:b of MUTANTS')
ap.add_argument('--no-verify', action='store_true', help='pass --no-verify to pruvc')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/cmdshell.rs'

# The judged lines at LAIR_COMMIT per file: (line count, [(first line, last line, sha256 prefix of the lines joined by
# '\n' plus a final '\n', the first line's start)]). Each range is asserted by number, text and hash.
SOURCES = {
    'src/backend/shell-delegation-guard.ts': (76, [
        (13, 75, '42ab5942db85a31e', 'const EXIT_CODE = 64;'),
    ]),
    'src/backend/command-run.ts': (219, [
        (11, 218, '24f051bc4cac69b0', '/** 출력 파일 상한'),
    ]),
}

# The imports (guard l1-12, command-run l1-10) are not copied: this stub (not Lair lines) gives the real posix join,
# the types, a `process` whose platform the case sets (env is the real one), a `console` and timers that record into
# globals, fs calls over a fake folder (`__fs`: base name -> {kind, content}; kind 0 none, 1 file, 2 folder, 3 the read
# throws) that record writes (`w:<hex name>:<mode>`), chmods (`c:..`), removals (`r:<hex name>`), mkdir (`m`) and logs
# (`l`), a fake fork child (`emit` runs the handlers, `once` ones once; a send throws per `__sendfail`), and constant
# stand-ins for systemPowerShellPath / shellScripts / claudeEnvironment / wire. harness.rs uses the same codes.
STUB = r'''import { join } from 'node:path';
type ChildProcess = any;
type WireText = any;
const G = globalThis as any;
const __dirname = '/fake';
const process = { get platform() { return G.__platform ?? 'darwin'; }, env: globalThis.process.env };
const console = { error: (..._a: unknown[]) => { G.__ops.push('l'); } };
const setTimeout = (fn: () => void, _ms: number) => { const t = { fn, cleared: false, unref() {} }; G.__timers.push(t); return t; };
const clearTimeout = (t: any) => { if (t) t.cleared = true; };
const base = (p: string) => p.split('/').pop() as string;
const hx = (p: string) => Buffer.from(base(p), 'utf8').toString('hex');
const lstatSync = (p: string) => {
  const e = G.__fs.get(base(p));
  if (!e || e.kind === 0) throw new Error('ENOENT');
  return { isFile: () => e.kind !== 2 };
};
const readFileSync = (p: string, _e: string) => {
  const e = G.__fs.get(base(p));
  if (e.kind === 3) throw new Error('EIO');
  return e.content;
};
const writeFileSync = (p: string, _t: string, o: { mode: number }) => { G.__ops.push(`w:${hx(p)}:${o.mode}`); };
const chmodSync = (p: string, mode: number) => { G.__ops.push(`c:${hx(p)}:${mode}`); };
const rmSync = (p: string, _o: unknown) => { G.__ops.push(`r:${hx(p)}`); };
const mkdirSync = (_p: string, _o: unknown) => { if (G.__mkfail) throw new Error('EACCES'); G.__ops.push('m'); };
const readdirSync = (_p: string) => { if (G.__rdfail) throw new Error('ENOENT'); return [...G.__fs.keys()]; };
const realpathSync = (_p: string) => { if (G.__real === undefined) throw new Error('ENOENT'); return G.__real; };
const statSync = (_p: string) => { if (G.__isfile === 2) throw new Error('ENOENT'); return { isFile: () => G.__isfile === 1 }; };
const existsSync = (p: string) => (G.__exists ?? {})[p] === true;
const systemPowerShellPath = (_e: unknown) => 'C:\\PS\\powershell.exe';
const shellScripts = () => G.__names;
const claudeEnvironment = () => G.__env;
const wire = (..._a: unknown[]) => ({});
const isWireText = (_v: unknown) => false;
const wireLocal = (_w: unknown, s: unknown, _l: string) => s;
const fork = (_s: string, _a: unknown, _o: unknown) => {
  if (G.__forkThrows) throw new Error('fork failed');
  const handlers: Record<string, { h: (a: unknown) => void; once: boolean }[]> = {};
  const child = {
    pid: 1,
    on(ev: string, h: (a: any) => void) { (handlers[ev] ??= []).push({ h, once: false }); return child; },
    once(ev: string, h: (a: any) => void) { (handlers[ev] ??= []).push({ h, once: true }); return child; },
    emit(ev: string, arg: unknown) {
      const list = handlers[ev] ?? [];
      handlers[ev] = list.filter(x => !x.once);
      for (const x of list) x.h(arg);
    },
    send(msg: { type: string }) {
      if ((G.__sendfail === 1 && msg.type === 'run') || (G.__sendfail === 2 && msg.type === 'stop')) throw new Error('send failed');
    },
    kill() {},
    disconnect() {},
  };
  G.__child = child;
  return child;
};
'''
TAIL = '''export { scriptText, isGuardFile, writeIfChanged, guardFileName };
export function __setPrepared(v: string | undefined) { preparedFolder = v; }
'''


def source_text(f):
    if args.lair_copy:
        return (Path(args.lair_copy) / f).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{f}'], capture_output=True, text=True,
                          check=True).stdout


def lair_copy():
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    parts, count = [], 0
    for f, (n, ranges) in SOURCES.items():
        lines = source_text(f).split('\n')
        assert len(lines) == n, (f, len(lines))
        for a, b, h, first in ranges:
            w = '\n'.join(lines[a - 1:b])
            assert lines[a - 1].startswith(first), (f, a, lines[a - 1][:60])
            assert hashlib.sha256((w + '\n').encode()).hexdigest()[:16] == h, (f, a, b)
            parts.append(w)
            count += b - a + 1
    print(f'source: {count} lines in {sum(len(r) for _, r in SOURCES.values())} ranges of {len(SOURCES)} files match '
          f'{LAIR_COMMIT} (number, first line, hash)')
    (dst / 'lair.ts').write_text(STUB + '\n' + '\n\n'.join(parts) + '\n\n' + TAIL)
    return dst


# ---------------------------------------------------------------- cases
def fx(s):
    """a text: `-` '', else the hex of its UTF-8 bytes"""
    return s.encode('utf-8').hex() or '-'


def ox(s):
    return 'U' if s is None else fx(s)


SHELLS = [None, '', '/bin/zsh', '/bin/bash', 'bin/zsh', '/usr/bin/fish', '/usr/local/bin/x', '/opt/homebrew/bin/fish',
          '/opt/homebrew/binx', '/Users/u/bin/zsh', '/bin', '/usr/bin', '/bin/', '/BIN/zsh', ' /bin/zsh', '/usr/local/bi',
          '/usr/bin/../../tmp/x', '/bin/장면', '/opt/homebrew/bin/']
REALS = [None, '', '/bin/zsh', '/usr/bin/zsh', '/Users/u/zsh', '/opt/homebrew/Cellar/fish/bin/fish',
         '/opt/homebrew/bin/fish', '/bin', '/usr/local/bin/']
GUARDS = [None, '', '/d/shell-guard/bin', "/it's/bin", "''", "a'b'c", '장면 폴더', "'", '\n', '/x/"q"/$PATH']
COMMANDS = ['', 'echo hi', "a'b", 'x\ny', '😀', '$global:x', "''''", 'exit 3\r\n']
KEYS = ['CLAUDE_CODE_OAUTH_TOKEN', 'CLAUDE_CODE_USE_BEDROCK', 'CLAUDE_CODE_USE_VERTEX', 'CLAUDE_CONFIG_DIR', 'CODEX_HOME',
        'CODEX_API_KEY', 'CODEX_ACCESS_TOKEN', 'OPENAI_API_KEY', 'OPENAI_BASE_URL', 'OPENAI_API_BASE', 'OPENAI_ORG_ID',
        'OPENAI_ORGANIZATION', 'OPENAI_PROJECT', 'OPENAI_FEDERATION_RULE_ID', 'OPENAI_IDENTITY_TOKEN_FILE',
        'OPENAI_WORKLOAD_IDENTITY_CONTEXT', 'GEMINI_API_KEY', 'KIRO_HOME']
HEADS = ['ANTHROPIC_', 'GROK_', 'XAI_']
SPECIAL = ['', 'K', 'PATH', 'HOME', 'GIT_DIR', 'SSH_AUTH_SOCK', '__proto__', 'constructor', 'LAIR_NEXT_', 'lair_next_x',
           'LAIR_NEXT', 'LAIR_NEXTX', 'Lair_Remote_TOKEN', 'LAIR_REMOTE_', 'LAIR_REMOTE', 'LAIR_REMOTEX', 'LAIR_SESSION_ID',
           'ELECTRON_RUN_AS_NODE', 'electron_run_as_node', 'ELECTRON_RUN_AS_NODEX', 'NODE_OPTIONS', 'node_options',
           'NODE_OPTIONS ', 'ANTHROPIC', 'ANTHROPIC_', 'anthropic_api_key', 'Anthropic_\n', 'ANTHROPIC_A\nB', 'ANTHROPIC_\r',
           'ANTHROPIC_x\u2028', 'ANTHROPIC_\u2029', 'ANTHROPIC_\u2027', 'ANTHROPIC_é', 'ANTHROPIC_\u212a', 'GROK', 'grok_',
           'XAI', 'xai_', 'Xai_KEY', 'XAI_\t', 'XA\u0130_', '\u017fAI_', 'ＡNTHROPIC_', 'XAI_\u00e2\u0080\u00a8',
           'GEMINI_API_KEY\n', 'GEMINI_API_KEYS', 'GEMINI_API_KE', 'KIRO_HOMe', 'kiro_home', 'KIRO_HOME\r',
           'OPENAI_ORG', 'OPENAI_API', 'CODEX_HOMEX', 'CLAUDE_CODE_USE_BEDROCKX', 'CLAUDE_CODE_USE_', 'xCODEX_HOME',
           ' CODEX_HOME', 'CLAUDE_CONFIG_DIR\u2028', 'CODEX_\u212aEY', 'codex_api_\u212aey']
NAMES = ['claude', 'codex.sh', 'x.SH', 'a.cmd', 'b.Bat', 'c.ps1', 'd.EXE', 'e.exe.sh', '.sh', 'sh', '.SH', 'a.sh.',
         'a.shx', 'a.s', 'a.ps', 'a.PS1', 'ab.cMd', '', '.', '..sh', 'a..sh', '장면.sh', 'x.\u017fh', 'x.sh\n', 'x.sh ',
         'tool.Sh', '.cmd', 'cmd', 'a.bat.bat', 'a.Ps1', 'a.ps2', 'x.ex', 'x.exe\r', 'gemini', 'grok-cli', 'a.\u212aSH',
         'ı.sh', 'a.zsh', 'a.csh', 'a.SHE', 'q.cmd.cmd']
PATHS = ['', '/tmp/o.txt', '/a b/장면.log', 'rel', 'x.result.json', '\n']
EVENTS = ['R', 'M', 'S', 'ER', 'EX', 'E0', 'E1', 'E2'] + [f'X{r}{s}' for r in range(4) for s in range(3)]


def gen_cases():
    r = random.Random(args.seed)
    cases = []

    def S(plat, given, real, isfile, zsh, sh, guard, cmd):
        cases.append(' '.join(['S', str(plat), ox(given), 'T' if real is None else fx(real), str(isfile), str(zsh), str(sh),
                               ox(guard), fx(cmd)]))

    def V(keys):
        keys = list(dict.fromkeys(keys))
        cases.append(' '.join(['V', str(len(keys))] + [fx(k) for k in keys]))

    def P(win32, rdfail, mkfail, names, existing):
        cases.append(' '.join(['P', str(win32), str(rdfail), str(mkfail), str(len(names))] + [fx(n) for n in names]
                              + [str(len(existing))] + [x for e in existing for x in (fx(e[0]), str(e[1]), str(e[2]))]))

    # chooseShell: every given / real / is-file / zsh / sh, every guard x command, the platforms
    for given, real, isfile, zsh, sh in itertools.product(SHELLS, REALS, range(3), range(2), range(2)):
        S(0, given, real, isfile, zsh, sh, None, 'echo hi')
    for plat in range(4):
        for given in SHELLS:
            S(plat, given, given, 1, 0, 1, '/g', 'ls')
    for plat, guard, cmd in itertools.product(range(4), GUARDS, COMMANDS):
        S(plat, '/bin/zsh', '/bin/zsh', 1, 1, 1, guard, cmd)
    for _ in range(args.random):
        S(r.randrange(4), r.choice(SHELLS), r.choice(REALS), r.randrange(3), r.randrange(2), r.randrange(2),
          r.choice(GUARDS), r.choice(COMMANDS))

    # commandEnvironment: every name, its case variants, cut / longer / prefixed, the heads with every tail
    keys = KEYS + SPECIAL
    for k in KEYS:
        keys += [k.lower(), k.title(), k[:-1], k + 'X', k + '_', 'X' + k, k + '\n', k.replace('_', '-')]
    for h in HEADS:
        for tail in ['', 'X', 'api_key', '\n', 'a\nb', '\r', '\u2028', '\u2029', 'x\u2028y', '\u2027', '장면', '\x00', '\t']:
            keys += [h + tail, h.lower() + tail, h[:-1] + tail]
    V(keys)
    for k in keys:
        V([k])
    for _ in range(args.random):
        V(r.sample(keys, r.randint(0, 12)))
    V([])

    for p in PATHS:
        cases.append(f'F {fx(p)}')
    cases += ['T 0', 'T 1']
    for w in range(2):
        for n in NAMES:
            cases.append(f'N {w} {fx(n)}')
    for _ in range(args.random // 3):
        n = r.choice(['', 'a', '.', 'x.y', '장면']) + r.choice(['', '.', '..']) + r.choice(['sh', 'SH', 'cmd', 'Bat', 'ps1',
                                                                                        'exe', 'EXe', 'ps', 'cm', 'x'])
        cases.append(f'N {r.randrange(2)} {fx(n + r.choice(["", "", "", ".sh", "x", "."]))}')
    for kind, match in itertools.product(range(4), range(4)):
        cases.append(f'I {kind} {match}')
        for mode in (420, 493, 0, 438, 511):
            cases.append(f'W {kind} {match} {mode}')

    # prepareShellDelegationGuard: no names, read / mkdir failures, duplicates, old files of every kind and content
    pool = ['claude', 'codex', 'codex.sh', 'codex.cmd', 'gemini.BAT', 'grok', 'x.ps1', 'claude.exe', 'Claude', '장면']
    old = pool + ['claude.cmd', 'codex.cmd', 'old', 'old.cmd', 'grok.cmd', 'x.cmd', 'sub']
    for win32, rdfail, mkfail in itertools.product(range(2), range(2), range(2)):
        P(win32, rdfail, mkfail, [], [])
        P(win32, rdfail, mkfail, ['claude'], [])
        P(win32, rdfail, mkfail, [], [('old', k, m) for k in range(4) for m in range(3)][:1])
        P(win32, rdfail, mkfail, ['claude', 'codex.sh', 'codex.cmd', 'codex'], [('claude', 1, 1), ('old', 1, 1)])
        for k, m in itertools.product(range(4), range(4)):
            P(win32, rdfail, mkfail, ['claude'], [('claude', k, m), ('claude.cmd', k, m), ('old', k, m)])
            P(win32, rdfail, mkfail, [], [('old', k, m)])
    for _ in range(args.random):
        names = [r.choice(pool) for _ in range(r.randint(0, 6))]
        ex = r.sample(old, r.randint(0, 6))
        P(r.randrange(2), int(r.random() < 0.15), int(r.random() < 0.1), names,
          [(e, r.randrange(4), r.randrange(4)) for e in ex])

    # runCommand: every sequence of up to two events per send failure, the fork failure, random longer ones
    for sf in range(3):
        cases.append(f'C {sf}')
        cases.append(f'C {sf} T S R X10')
        for n in (1, 2):
            for seq in itertools.product(EVENTS, repeat=n):
                cases.append(f'C {sf} ' + ' '.join(seq))
    for _ in range(args.random):
        seq = [r.choice(EVENTS + ['R', 'S', 'M']) for _ in range(r.randint(1, 7))]
        cases.append(f'C {r.randrange(3)} ' + ' '.join(seq))
    return cases


OUT_LLVM = ('impl Bytes for sol::pruv_owned::PruvOwned<u8> { fn bytes(&self) -> &[u8] { self.as_slice() } }\n'
            'impl Codes for sol::pruv_owned::PruvOwned<i64> { fn codes(&self) -> &[i64] { self.as_slice() } }')
OUT_RUST = ''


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
        extra, err = g.build_llvm_objects(sol['ll'], 'cmdshell', str(out))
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
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.txt')], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    lines = p.stdout.split('\n')[:-1]
    assert len(lines) == len(cases), (len(lines), len(cases))
    ts = [x.split('|')[0] for x in lines]
    expect = [x.split('|')[1] for x in lines]
    kd = [cs for cs, t, e in zip(cases, ts, expect) if t != e]
    print(f'judge: {len(cases)} cases, {len(kd)} where the spec column differs from the TS')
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
    diffs = []
    for cs, want, line in zip(cases, expect, got):
        h, s = line.split('\t')
        res = {'hand': h, 'pruv': s}
        for lane in lanes:
            if res[lane] != want:
                diffs.append((lane, cs[:200], want, res[lane]))
    return diffs, None


def run_cases(cases, expect):
    failed = False
    per = {}
    for cs in cases:
        k = cs.split(' ')[0]
        per[k] = per.get(k, 0) + 1
    print('judge results:', len(set(expect)), 'distinct texts')
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        diffs, err = compare(exe, cases, expect)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        by = {}
        for lane, cs, _, _ in diffs:
            by[lane] = by.get(lane, 0) + 1
        print(f'rs/{backend}: {len(cases)} cases {per}, {len(diffs)} unexplained differences {by}')
        for d in diffs[:8]:
            print('  DIFF', d)
        failed |= bool(diffs)
    return failed


# (name, old text in root.pruv, new text): each must be rejected by the verifier or change some judged case.
MUTANTS = [
    ('auth_table_entry', '"OPENAI_API_BASE", ', '"OPENAI_API_BAS", '),
    ('fold_off', 'if upper(t[at + k]) != lit[k] {', 'if t[at + k] != lit[k] {'),
    ('terminator_2029', '(t[i + 2] == 168 || t[i + 2] == 169)', 't[i + 2] == 168'),
    ('lair_next_cut', 'fold_at(key, 0, "LAIR_NEXT_")', 'fold_at(key, 0, "LAIR_NEXT")'),
    ('node_options', 'string_eq(key, "NODE_OPTIONS")', 'string_eq(key, "NODE_OPTION")'),
    ('trusted_folder', '"/usr/local/bin/"', '"/usr/local/bi/"'),
    ('shell_real_unchecked', 'is_file && under_trusted(real)', 'is_file'),
    ('zsh_flip', 'if zsh {', 'if !zsh {'),
    ('quote_escape', '"\'\\\\\'\'"', '"\'\'"'),
    ('ps_text', '{ exit 0 } else { exit 1 }', '{ exit 0 } else { exit 2 }'),
    ('lc_no_command', '  o = string_push_str(move o, command);\n  return move o;\n}\n\n// The win32',
     '  return move o;\n}\n\n// The win32'),
    ('phase_sent', 'if run_delivered {', 'if run_sent {'),
    ('reaped_phase', 'return phase != 2;', 'return phase != 1;'),
    ('stopped_field', 'return stop_sent || stopped_field;', 'return stopped_field;'),
    ('message_en', '"Model delegation is not run', '"Model delegation is not ran'),
    ('write_mode', 'if state == -1 {\n    if mode != 420 {', 'if state == -1 {\n    if mode != 493 {'),
    ('chmod_only', '  if mode != 420 {\n    return 3;', '  if mode == 420 {\n    return 3;'),
    ('ext_gt', 'if len(name) > n && name[', 'if len(name) >= n && name['),
    ('ext_no_break', '      cut = len(name) - n - 1;\n      break;', '      cut = len(name) - n - 1;'),
    ('plan_dup_write', 'if set_insert::<String>(inout seen, move w) {', 'if set_insert::<String>(inout seen, move w) || true {'),
    ('plan_keep_old', 'if set_contains::<String>(seen, e) {', 'if set_contains::<String>(seen, e) || true {'),
    ('plan_empty', '  let mut seen: HashSet<String> = set_new::<String>();\n  let mut out: Vec<i64> = vec_new::<i64>();\n  let mut i: i64 = 0;\n  while i < len(wanted)',
     '  let mut seen: HashSet<String> = set_new::<String>();\n  let mut out: Vec<i64> = vec_new::<i64>();\n  return move out;\n  let mut i: i64 = 0;\n  while i < len(wanted)'),
    ('content_len', 'if string_eq(content, text) {', 'if len(content) == len(text) {'),
    ('guard_active_ge', 'return count > 0;', 'return count >= 0;'),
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
            status = 'detected (runner failed)' if rerr else f'detected ({len(res)} cases)' if res else 'SURVIVED'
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
        for n in args.cells.split(','):
            p = subprocess.run([str(exe), 'perf', str(args.rounds), n], capture_output=True, text=True, timeout=1800)
            if p.returncode:
                print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); break
            for line in p.stdout.splitlines():
                j = json.loads(line)
                rows[(j['lane'], j['n'])] = j
        print(f'\nrs/{backend} perf, smoke, loaded (median ns over {args.rounds} rounds; ratio = Pruv / hand; allocs per round)')
        for (lane, n), j in sorted(rows.items(), key=lambda kv: (kv[0][1], kv[0][0])):
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                print(f"  {lane[:-5]:<10} cell={n:<2} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} "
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
