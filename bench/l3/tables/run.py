"""LMAP-D runner: generated cases (boundaries + random) judged by Node on the Lair sources at dc75b4738, hand Rust and
Pruv compared on rs/rust and rs/llvm; mutants of root.pruv; a small perf cell (M/L) against hand.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import sys
sys.dont_write_bytecode = True
import argparse, importlib.util, json, math, os, random, re, shutil, statistics, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
sys.path.insert(0, str(HERE.parents[2] / 'tests'))
import llvm_lto  # noqa: E402
LAIR_COMMIT = 'dc75b4738'
LAIR_FILES = ['src/backend/delegation/capabilities.ts', 'src/backend/settings-compare/keys.ts',
              'src/desktop/update/asset-keys.ts', 'src/desktop/update/verify.ts', 'src/desktop/remote-routes/tunnels.ts',
              'src/shared/contracts.ts', 'src/shared/engine-text.ts', 'src/shared/requests/answer-detail.ts',
              'src/shared/requests/view-options.ts', 'src/shared/request-budget.ts', 'src/shared/schedule-lists.ts',
              'src/shared/sub-session-types.ts',
              'src/shared/context-limits.ts', 'src/remote/ssh-route.ts', 'src/remote/shared.ts']
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=3000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--repeats', type=int, default=5, help='alternating hand / Pruv processes per perf size')
ap.add_argument('--sizes', default='10000,1000000', help='perf n for the M and L cells')
ap.add_argument('--lair-copy', help='a dir that already holds LAIR_FILES at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
FLAGS = ['--manifest', str(HERE / 'pruv.json')]
I64 = 2 ** 63

# The port's tables, checked against the TS lists the judge reads (lists.json).
ENGINES = ['codex', 'claude', 'agy', 'grok', 'opencode', 'kiro', 'qwen', 'gemini', 'copilot', 'cursor']
SETTING_KEYS = ['osNotifications', 'answerLanguage', 'answerDetail', 'changeMarks', 'emptyPaneOpen', 'subSessionRunning',
                'autoCompactTokens', 'outputFolderOff', 'requestBudget', 'recovery.autoResume',
                'recovery.onLimit', 'recovery.overloadFallback', 'releaseNotes.showAfterUpdate', 'commonMemoryAutoSave',
                'appActionsEnabled', 'newChat.engine', 'newChat.models', 'newChat.efforts']
ASSETS = ['darwin-arm64', 'win32-x64', 'linux-x64', 'linux-arm64', 'linux-x64-deb', 'linux-arm64-deb']
CODES = ['auth', 'hostkey', 'refused', 'timeout', 'forward', 'negotiate', 'other', 'missing-binary',
         'unsupported-platform', 'download-failed', 'digest-mismatch', 'binary-broken', 'login-running', 'login-timeout',
         'login-cancelled', 'login-failed', 'login-needed', 'cert-invalid', 'no-zone', 'zone-unknown', 'name-invalid',
         'name-taken', 'dns-conflict', 'permission', 'network', 'api-failed', 'create-failed', 'route-failed',
         'token-invalid', 'token-storage-unavailable', 'token-locked', 'edge-down', 'door-off', 'public-unreachable',
         'public-protected', 'delete-busy', 'delete-failed', 'dns-cleanup-failed', 'target-changed', 'busy', 'guest-mode', 'failed', 'spawn', 'not-ready',
         'exited']
MODES = ['research', 'generate', 'write', 'check']
PLATFORMS = ['darwin', 'win32', 'linux']
# Maps with entries are not ported (LMAPD-G2): the two map keys get non-object values and `{}` only.
MAPS = ('newChat.models', 'newChat.efforts')
BUDGET = ['timeMinutes', 'delegations', 'commands', 'reviews', 'checks']

# Known differences (README.md): none of the generated cases needs the spec judge. Negative retry counts (TS reads
# BACKOFF_MS[-1] -> undefined -> 30000) have no value of the port's `u64` count and are not generated (KD-1).
KNOWN = {}


# ---------------------------------------------------------------- cases
def lair_copy():
    """The Lair files as of LAIR_COMMIT, read with git show (the judge runs or cuts them)."""
    if args.lair_copy:
        return Path(args.lair_copy).resolve()
    dst = WORK / 'lair'
    for f in LAIR_FILES:
        p = subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{f}'], capture_output=True, text=True)
        if p.returncode:
            raise RuntimeError(p.stderr)
        (dst / f).parent.mkdir(parents=True, exist_ok=True)
        (dst / f).write_text(p.stdout)
    return dst


def js_number(v):
    """The JS number of an encoded value, or None for a non-number."""
    if v['t'] == 'num':
        return float(v['v']) if isinstance(v['v'], float) else v['v']
    if v['t'] == 'big':
        return float(int(v['v']))
    if v['t'] == 'neg0':
        return -0.0
    if v['t'] == 'nan':
        return math.nan
    if v['t'] == 'inf':
        return -math.inf if v.get('neg') else math.inf
    return None


def as_int(v):
    """The JSON layer: an exact integer number in i64 range (-0 is 0), else None."""
    x = js_number(v)
    if x is None or not math.isfinite(x) or x != int(x) or not (-I64 <= int(x) < I64):
        return None
    return int(x)


def value_words(v):
    """tag a text: 0 null, 1 bool, 2 int, 3 other number, 4 text, 5 object, 6 other."""
    t = v['t']
    if t == 'null':
        return [0, 0, '-']
    if t == 'bool':
        return [1, int(v['v']), '-']
    if js_number(v) is not None:
        n = as_int(v)
        return [2, n, '-'] if n is not None else [3, 0, '-']
    if t == 'str':
        return [4, 0, v['v'].encode().hex() or '-']
    if t == 'obj':
        return [5, 0, '-']
    return [6, 0, '-']


def budget_words(v):
    if v['t'] != 'obj':
        return [0] * 11
    items, ints = [], []
    for k in BUDGET:
        x = v['v'].get(k)
        n = as_int(x) if x is not None else None
        items.append(n if n is not None else 0)
        ints.append(int(n is not None))
    return [len(v['v'])] + items + ints


def num(x):
    return {'t': 'num', 'v': x}


def budget(r, broken=None):
    good = {'timeMinutes': r.randint(10, 1440), 'delegations': r.randint(1, 999), 'commands': r.randint(1, 99),
            'reviews': r.randint(1, 99), 'checks': r.randint(1, 99)}
    o = {k: num(x) for k, x in good.items()}
    if broken:
        k, val = broken
        if val is None:
            o.pop(k)
        else:
            o[k] = val
    return {'t': 'obj', 'v': o}


SCALARS = [{'t': 'null'}, {'t': 'undef'}, {'t': 'bool', 'v': True}, {'t': 'bool', 'v': False}, num(0), num(1), num(8),
           num(9), num(-1), num(3), num(2.5), num(1.0), num(8.0), num(150000), num(250000), num(150000.5), num(149999),
           num(250001), num(200000), {'t': 'neg0'}, {'t': 'nan'}, {'t': 'inf'}, {'t': 'inf', 'neg': True},
           {'t': 'big', 'v': str(2 ** 63)}, {'t': 'big', 'v': str(2 ** 53 + 2)}, {'t': 'str', 'v': ''},
           {'t': 'str', 'v': 'true'}, {'t': 'str', 'v': '3'}, {'t': 'arr', 'v': []}, {'t': 'arr', 'v': [num(1)]},
           {'t': 'obj', 'v': {}}]
TEXTS = ['screen', 'written', 'ko', 'en', 'ja', 'zh', 'simple', 'standard', 'full', 'grow', 'sidebar', 'new-set', 'stop',
         'wait', 'fallback'] + ENGINES + ['', 'Screen', 'KO', 'ko ', 'full\u0000', 'new_set', 'claude-', 'gpt', 'stopp',
                                        'fallbac', '한국어', 'ｋｏ']
NEAR_KEYS = ['', 'toString', 'constructor', '__proto__', 'hasOwnProperty', 'valueOf', 'recovery', 'recovery.', 'newChat',
             'replySummary.models', 'OsNotifications', 'answerlanguage', 'recovery.autoresume', 'newChat.engine ',
             'newChat.model', 'requestBudgets', 'autoRestart']


def gen_cases():
    r = random.Random(args.seed)
    cases = []
    engines = ENGINES + ['', 'Claude', 'CODEX', 'claude ', 'gpt', 'gemini-cli', 'toString', 'agy\u0000', 'kir', 'qwen2']
    for e in engines:
        cases.append({'p': 'E', 'name': e})
        for m in MODES:
            cases.append({'p': 'C', 'engine': e, 'mode': m})
    for name in SETTING_KEYS + NEAR_KEYS:
        for v in SCALARS:
            cases.append({'p': 'S', 'name': name, 'v': v})
        for t in TEXTS:
            cases.append({'p': 'S', 'name': name, 'v': {'t': 'str', 'v': t}})
        if name not in MAPS:
            cases.append({'p': 'S', 'name': name, 'v': budget(r)})
    # budget boundaries: each item at min-1, min, max, max+1, non-integer, non-number, missing; extra and missing keys
    lo = {'timeMinutes': 10, 'delegations': 1, 'commands': 1, 'reviews': 1, 'checks': 1}
    hi = {'timeMinutes': 1440, 'delegations': 999, 'commands': 99, 'reviews': 99, 'checks': 99}
    for k in BUDGET:
        for val in [num(lo[k] - 1), num(lo[k]), num(hi[k]), num(hi[k] + 1), num(lo[k] + 0.5), num(float(hi[k])),
                    {'t': 'neg0'}, {'t': 'str', 'v': str(lo[k])}, {'t': 'null'}, {'t': 'nan'}, {'t': 'inf'},
                    {'t': 'big', 'v': str(2 ** 64)}, None]:
            cases.append({'p': 'S', 'name': 'requestBudget', 'v': budget(r, (k, val))})
    for extra in [{'x': num(1)}, {'timeMinutes2': num(10)}]:
        b = budget(r)
        b['v'].update(extra)
        cases.append({'p': 'S', 'name': 'requestBudget', 'v': b})
        b2 = budget(r, (r.choice(BUDGET), None))
        b2['v'].update(extra)
        cases.append({'p': 'S', 'name': 'requestBudget', 'v': b2})
    for _ in range(args.random):
        name = r.choice(SETTING_KEYS + NEAR_KEYS[:4])
        if name in MAPS:
            continue
        k = r.random()
        v = r.choice(SCALARS) if k < 0.3 else {'t': 'str', 'v': r.choice(TEXTS)} if k < 0.5 else \
            num(r.randint(-3, 12)) if k < 0.6 else num(r.choice([150000, 200000, 250000]) + r.randint(-2, 2)) if k < 0.7 else \
            budget(r, (r.choice(BUDGET), r.choice([num(r.randint(-5, 2000)), num(r.uniform(0, 1500)), None])))
        cases.append({'p': 'S', 'name': name, 'v': v})
    for a in ASSETS + ['', 'darwin-x64', 'win32-arm64', 'linux-x64-rpm', 'Linux-x64', 'linux-x64 ', 'linux-x64-deb\n',
                       'linux', 'darwin-arm64-deb', 'toString']:
        cases.append({'p': 'A', 'name': a})
    names = ['Lair Preview', 'Lair', 'LairPreview.exe', 'Lair.exe', 'lair-preview', 'lair', '', 'lair.exe', 'LAIR',
             'Lair Preview ', 'LairPreview', 'lair-preview.exe', 'Lair.app', 'Lair Preview.exe', 'Lai']
    for p in PLATFORMS + ['freebsd', 'aix', 'android', 'openbsd', 'sunos', 'cygwin', 'netbsd']:
        for n in names:
            cases.append({'p': 'X', 'platform': p, 'name': n})
    for code in CODES:
        for terminal in (None, False, True):
            for permanent in (None, False, True):
                for retries in [0, 1, 2, 3, 4, 5, 6, 100, 2 ** 31, 2 ** 53 - 2]:
                    cases.append({'p': 'T', 'code': code, 'terminal': terminal, 'permanent': permanent, 'retries': retries})
    return cases + fixed_cases()


# GAPS LMAPWXWY-T1: control characters and odd names the random generator does not make.
ODD = [chr(i) for i in range(32)] + ['"', '\\', '\u2028', '\u2029', '\ufeff']
EXECUTABLES = ['Lair Preview', 'Lair', 'LairPreview.exe', 'Lair.exe', 'lair-preview', 'lair']


def fixed_cases():
    def variants(names):
        return [''] + [text for name in names for odd in ODD for text in (odd + name, name + odd)]
    cases = [{'p': 'E', 'name': name} for name in variants(ENGINES)]
    cases += [{'p': 'S', 'name': name, 'v': {'t': 'bool', 'v': True}} for name in variants(SETTING_KEYS) + ['autoRestart']]
    cases += [{'p': 'A', 'name': name} for name in variants(ASSETS)]
    cases += [{'p': 'X', 'platform': platform, 'name': name} for platform in PLATFORMS for name in variants(EXECUTABLES)]
    cases.append({'p': 'S', 'name': 'requestBudget', 'v': {'t': 'obj', 'v': {}}})
    for case in cases:
        case['fixed'] = True
    return cases


def harness_line(cs):
    p = cs['p']
    if p == 'E':
        return 'E ' + (cs['name'].encode().hex() or '-')
    if p == 'C':
        return f"C {cs['engine'].encode().hex() or '-'} {MODES.index(cs['mode'])}"
    if p == 'S':
        return 'S ' + ' '.join(map(str, [cs['name'].encode().hex() or '-'] + value_words(cs['v']) + budget_words(cs['v'])))
    if p == 'A':
        return 'A ' + (cs['name'].encode().hex() or '-')
    if p == 'X':
        plat = PLATFORMS.index(cs['platform']) if cs['platform'] in PLATFORMS else 3
        return f"X {plat} {cs['name'].encode().hex() or '-'}"
    return f"T {CODES.index(cs['code'])} {int(cs['terminal'] is True)} {int(cs['permanent'] is True)} {cs['retries']}"


def build(backend, src, tag):
    out = WORK / tag
    out.mkdir(exist_ok=True)
    built = g.compile_pruv('rs', str(src), str(out), backend, FLAGS)
    if built['rc']:
        return None, built['errors'] or built['stderr']
    extra = []
    if built['ll']:
        clang = os.environ.get('PRUV_CLANG') or shutil.which('clang') or 'clang'
        extra = llvm_lto.bench_link_args(clang, built['ll'], HERE.parents[2] / 'pruvc/runtime.c', 'gen', rustc=g.RUSTC)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', built['rs'])
                       .replace('@HAND@', str(HERE / 'hand' / 'tables.rs')))
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra],
                       capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    return exe, None


def judged_cases():
    cases = gen_cases()
    (WORK / 'cases.json').write_text(json.dumps(cases))
    lair = lair_copy()
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.json'), str(WORK / 'lists.json')],
                       capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    lists = json.loads((WORK / 'lists.json').read_text())
    groups = ['notifications'] + ['chat'] * 4 + ['run'] * 4 + ['recovery'] * 3 + ['app'] * 3 + ['newChat'] * 3
    for name, mine in [('engines', ENGINES), ('settingKeys', SETTING_KEYS), ('groups', groups), ('assets', ASSETS),
                       ('tunnelCodes', CODES), ('backoff', [2000, 4000, 8000, 16000, 30000])]:
        if lists[name] != mine:
            raise RuntimeError(f'table {name} differs from the TS list: {lists[name]}')
    print(f"fixed cases: {sum(1 for cs in cases if cs.get('fixed'))} of {len(cases)}")
    print('tables: engines, setting keys and groups, asset keys, tunnel codes and BACKOFF_MS match the TS lists')
    expect = p.stdout.splitlines()
    assert len(expect) == len(cases), (len(expect), len(cases))
    (WORK / 'cases.txt').write_text('\n'.join(harness_line(cs) for cs in cases) + '\n')
    return cases, expect


def compare(exe, cases, expect, lanes=('hand', 'pruv')):
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=600)
    if p.returncode:
        return None, p.stderr[-500:]
    got = p.stdout.splitlines()
    if len(got) != len(cases):
        return None, f'runner gave {len(got)} lines for {len(cases)} cases'
    diffs = []
    for cs, e, line in zip(cases, expect, got):
        h, s = line.split('|')
        res = {'hand': h, 'pruv': s}
        for lane in lanes:
            if res[lane] != e:
                diffs.append((lane, cs, e, res[lane]))
    return (diffs, {}), None


def run_cases(cases, expect):
    failed = False
    for _, backend in c.PAIRS:
        exe, err = build(backend, HERE / 'root.pruv', f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        res, err = compare(exe, cases, expect)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        diffs, kd = res
        by = {}
        for _, cs, _, _ in diffs:
            by[cs['p']] = by.get(cs['p'], 0) + 1
        counts = {}
        for cs in cases:
            counts[cs['p']] = counts.get(cs['p'], 0) + 1
        print(f'rs/{backend}: {len(cases)} cases {counts}, {len(diffs)} unexplained differences {by}; known: {kd}')
        for d in diffs[:10]:
            print('  DIFF', d)
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits of root.pruv)
MUTANTS = [
    ('codex_write_no_shell', 'Mode::Write => { return caps(Files::Copy, Shell::Copy, Write::Copy, Web::No, Some(CODEX_OUTPUT_LIMIT)); }',
     'Mode::Write => { return caps(Files::Copy, Shell::No, Write::Copy, Web::No, Some(CODEX_OUTPUT_LIMIT)); }'),
    ('claude_limit_codex', 'Mode::Check => { return caps(Files::Scope, Shell::Approval, Write::No, Web::No, Some(CLAUDE_OUTPUT_LIMIT)); }',
     'Mode::Check => { return caps(Files::Scope, Shell::Approval, Write::No, Web::No, Some(CODEX_OUTPUT_LIMIT)); }'),
    ('acp_web_policy', 'Mode::Research => { return caps(Files::Scope, Shell::No, Write::No, Web::No, None); }',
     'Mode::Research => { return caps(Files::Scope, Shell::No, Write::No, Web::Policy, None); }'),
    ('engine_list_swap', '"gemini", "copilot", "cursor"];\n  let mut i', '"gemini", "cursor", "copilot"];\n  let mut i'),
    ('group_budget_app', '      | SettingKey::RequestBudget => { return Group::Run; }', '      | SettingKey::RequestBudget => { return Group::App; }'),
    ('running_max_lt', 'n >= RUNNING_MIN && n <= RUNNING_MAX', 'n >= RUNNING_MIN && n < RUNNING_MAX'),
    ('compact_drop_200000', ' || n == 200000 ||', ' ||'),
    ('autorestart_name_kept', '"autoCompactTokens", "outputFolderOff"', '"autoCompactTokens", "autoRestart"'),
    ('compact_drop_null', '        Value::Null => { return Parsed::Null; }\n        Value::Int(n) if n == 150000',
     '        Value::Int(n) if n == 150000'),
    ('detail_list_short', 'choice(["simple", "standard", "full"]', 'choice(["simple", "standard", "ful"]'),
    ('budget_time_min', 'let min: [i64; 5] = [10, 1, 1, 1, 1];', 'let min: [i64; 5] = [9, 1, 1, 1, 1];'),
    ('budget_keys_ge', 'if key_count != 5 {', 'if key_count < 5 {'),
    ('setting_key_typo', '"recovery.onLimit"', '"recovery.onlimit"'),
    ('deb_desktop', 'AssetKey::LinuxX64Deb | AssetKey::LinuxArm64Deb => { return false; }',
     'AssetKey::LinuxX64Deb | AssetKey::LinuxArm64Deb => { return true; }'),
    ('exe_old_name_only', 'return same_text(name, win32[0]) || same_text(name, win32[1]);', 'return same_text(name, win32[0]);'),
    ('backoff_cap_3', '3 => { return 16000; }', '3 => { return 30000; }'),
    ('retry_refused_stops', 'TunnelCode::Auth | TunnelCode::Hostkey | TunnelCode::Negotiate =>',
     'TunnelCode::Auth | TunnelCode::Hostkey | TunnelCode::Negotiate | TunnelCode::Refused =>'),
    ('retry_ignores_permanent', '_ if terminal || permanent =>', '_ if terminal =>'),
]


def run_mutants(cases, expect):
    src = (HERE / 'root.pruv').read_text()
    mdir = WORK / 'mutants'
    mdir.mkdir(exist_ok=True)
    (mdir / 'pruv.json').write_text((HERE / 'pruv.json').read_text())
    results = []
    for name, old, new in MUTANTS:
        assert src.count(old) == 1, name
        (mdir / 'root.pruv').write_text(src.replace(old, new))
        global FLAGS
        saved, FLAGS = FLAGS, ['--manifest', str(mdir / 'pruv.json')]
        try:
            exe, err = build('rust', mdir / 'root.pruv', f'mut_{name}')
        finally:
            FLAGS = saved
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
def measure(exe, n, side):
    """One side in its own process: its cell rows and its max RSS in bytes."""
    command = [str(exe), 'perf', str(args.rounds), n, side]
    linux = sys.platform.startswith('linux')
    if linux:
        command = ['/usr/bin/time', '-v', *command]
    else:
        child = ('import resource,subprocess,sys; c=subprocess.run(sys.argv[1:]); '
                 'print(resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss, file=sys.stderr); sys.exit(c.returncode)')
        command = [sys.executable, '-c', child, *command]
    done = subprocess.run(command, capture_output=True, text=True, timeout=1800, check=True)
    pattern = r'Maximum resident set size \(kbytes\):\s+(\d+)' if linux else r'(?m)^(\d+)$'
    rss = int(re.search(pattern, done.stderr)[1]) * (1024 if linux else 1)
    return {row['lane'].rsplit('_', 1)[0]: row for row in map(json.loads, done.stdout.splitlines())}, rss


def run_perf():
    for _, backend in c.PAIRS:
        exe, err = build(backend, HERE / 'root.pruv', f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); continue
        print(f'\nrs/{backend} perf smoke ({args.repeats} alternating processes x {args.rounds} rounds; ratio = Pruv / hand)')
        for n in args.sizes.split(','):
            runs = {'hand': [], 'pruv': []}
            for k in range(args.repeats):
                for side in (('hand', 'pruv') if k % 2 == 0 else ('pruv', 'hand')):
                    runs[side].append(measure(exe, n, side))
            for cell in runs['hand'][0][0]:
                hand, pruv = (statistics.median(rows[cell]['median_ns'] for rows, _ in runs[side]) for side in ('hand', 'pruv'))
                ratios = [p[0][cell]['median_ns'] / h[0][cell]['median_ns'] for h, p in zip(runs['hand'], runs['pruv'])]
                h, p = runs['hand'][0][0][cell], runs['pruv'][0][0][cell]
                same = 'same' if h['check'] == p['check'] else 'CHECK DIFFERS'
                print(f"  smoke {cell:<7} n={n:<8} pruv {pruv:>12.0f} hand {hand:>12.0f} ratio {pruv / hand:6.3f} "
                      f"(per run {min(ratios):.3f}-{max(ratios):.3f}) allocs {p['allocs_per_round']}/{h['allocs_per_round']} "
                      f"peak {p['peak_heap']}/{h['peak_heap']} {same}")
            rss = [max(r for _, r in runs[side]) for side in ('pruv', 'hand')]
            print(f'  smoke max RSS n={n} pruv {rss[0]} hand {rss[1]} ratio {rss[0] / rss[1]:.3f}')


failed = False
if args.only in (None, 'cases', 'mutants'):
    cases, expect = judged_cases()
    if args.only in (None, 'cases'):
        failed |= run_cases(cases, expect)
    if args.only in (None, 'mutants'):
        failed |= run_mutants(cases, expect)
if args.only in (None, 'perf'):
    run_perf()
sys.exit(1 if failed else 0)
