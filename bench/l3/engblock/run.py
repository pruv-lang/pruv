"""LMAP-AAO runner: generated cases (fixed + random) judged by Node on the Lair source at LAIR_COMMIT, hand Rust and
Pruv compared on rs/rust and rs/llvm (every entry runs on both); mutants of root.pruv; perf smoke cells (M/L) against hand.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import sys
sys.dont_write_bytecode = True
import argparse, difflib, hashlib, importlib.util, json, os, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path(os.environ.get('LAIR_REPO', Path.home() / 'Projects/lair'))
LAIR_COMMIT = 'dc75b4738'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=4000)
ap.add_argument('--rounds', type=int, default=21)
ap.add_argument('--cells', default='1000,100000', help='perf cells: turns (M, L)')
ap.add_argument('--lair-copy', help='a folder holding the four src/ files at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/engblock.rs'

# (path, first line, last line, sha256 of those lines joined by "\n"): ENGINE_IDS and ACP_ENGINE_IDS, isAcpEngine,
# terminalLoginCommand, engineBlockedError, engineRunCount. Types sit in type positions only and are stripped. PRELUDE
# stubs what engine-blocked.ts imports or defines beside the judged lines: each stub tags its result so judge.mjs reads
# the verdict.
RANGES = [
    ('src/shared/contracts.ts', 466, 467, 'f40720c4ee8a5e46db4c8d3f73ae9085abf37f4514596186250c76ae899df3de'),
    ('src/logic/engines.ts', 7, 9, '1f75403b21029f319f0901980e76f1fec9efdb606f0a2373c065978a6193494f'),
    ('src/backend/engine-blocked.ts', 9, 13, '5c066d89199547cbe9f56c9d67df9a6d560c4a030ac4d2ea2712575b9fcaa50a'),
    ('src/backend/engine-blocked.ts', 23, 39, 'b3bebcc0648bbf6c417373faea2c19b030dfa69d6b907487f9a0c3da16bf835b'),
    ('src/backend/engine-active-count.ts', 19, 35, 'b3a53b4cea7c05e40686c1191bc02ac751b94302dc66a9e058f30cf4dbb16556'),
]
# AGENTS[id].loginCommand: src/backend/acp/agents.ts 146, 199, 218, 246, 262, 272 (host data; harness.rs has the same
# strings, so the judged part is which source the command comes from).
PRELUDE = '''export const CASE = { inst: null };
const AGENTS = { opencode: { loginCommand: 'opencode auth login' }, kiro: { loginCommand: 'kiro-cli login' }, qwen: { loginCommand: 'qwen' },
  gemini: { loginCommand: 'gemini' }, copilot: { loginCommand: 'copilot login' }, cursor: { loginCommand: 'cursor-agent login' } };
const ENGINE_LABELS = new Proxy({}, { get: (_, k) => String(k) });
const withJosa = (label, josa) => label + josa;
const wire = (key, args) => ({ key, args });
const wireLocal = () => 'x';
export class WireError extends Error { constructor(w, text) { super(text ?? w.key); this.w = w; } }
const engineInstallOnlyJob = () => CASE.inst;
const installingError = () => ({ verdict: 0 });
const detailNotSentError = () => ({ verdict: 1 });'''
EPILOGUE = 'export { terminalLoginCommand };'


def source_text(path):
    if args.lair_copy:
        return (Path(args.lair_copy) / path).read_text().replace('\r\n', '\n')
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{path}'], capture_output=True, check=True).stdout.decode()


def lair_copy():
    """lair.ts: the stub prelude, then the judged ranges as of LAIR_COMMIT, each checked by line number and sha256"""
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    cuts = []
    for path, first, last, digest in RANGES:
        cut = '\n'.join(source_text(path).split('\n')[first - 1:last])
        assert hashlib.sha256(cut.encode()).hexdigest() == digest, f'pinned Lair source mismatch: {path}:{first}-{last}'
        cuts.append(cut)
    print(f'source: {len(RANGES)} ranges match {LAIR_COMMIT} (number, sha256)')
    (dst / 'lair.ts').write_text(PRELUDE + '\n\n' + '\n\n'.join(cuts) + '\n\n' + EPILOGUE + '\n')
    return dst


# ---------------------------------------------------------------- cases
def hx(s):
    return s.encode('utf-8').hex()


def hd(s):
    return hx(s) or '-'


STATES = ['checking', 'ready', 'missing', 'unsupported-version', 'login-required', 'usage-limit', 'unknown']
STATUSES = ['running', 'completed', 'failed', 'timeout', 'stopped', 'interrupted', 'unknown', 'preparing']
# reported loginCommand: None = no field, 'NULL' = null, else hex of the text ('' the empty text, which `??` keeps)
REPORTED = [None, 'NULL', hx(''), hx('my-cli login'), hx('로그인 해 줘')]
INST = [None, {'id': 'job'}]
LOCATE = [None, {}, {'explicitUnusable': True}, {'explicitUnusable': False}]


def has_rep(rep):
    return int(rep is not None and rep != 'NULL')


def rep_text(rep):
    return '-' if not has_rep(rep) or rep == '' else rep


def l_cases():
    return [{'p': 'L', 'e': e, 'rep': rep} for e in range(10) for rep in REPORTED]


def b_cases():
    return [{'p': 'B', 'e': e, 'inst': inst, 'locate': loc, 'state': st, 'app': app, 'rep': rep, 'i18n': i18n}
            for e in range(10) for inst in INST for loc in LOCATE for st in STATES for app in (False, True)
            for rep in (None, 'NULL', hx('x login')) for i18n in (False, True)]


TIDS = ['t1', 't2', 't3', '', 'T1', 't1 ', '턴', 't1\x00']
DIDS = ['d1', 'd2', 'd3', '']


def r_case(r, engines):
    """sessions s0..s{n-1}; runs and delegation runs may name a missing session 'sx'"""
    sessions = []
    for _ in range(r.choice([0, 1, 2, 3, 4])):
        turns = [(r.choice(TIDS), r.choice(['noexec', None] + engines * 2)) for _ in range(r.choice([0, 1, 2, 3, 5, 8]))]
        delegs = None if r.random() < 0.2 else [
            (r.choice(DIDS), None if r.random() < 0.2 else r.choice(engines),
             None if r.random() < 0.5 else [(r.choice(STATUSES), r.choice(engines)) for _ in range(r.choice([0, 1, 2, 4]))])
            for _ in range(r.choice([0, 1, 2, 3]))]
        sessions.append({'turns': turns, 'def': None if r.random() < 0.15 else r.choice(engines), 'delegs': delegs})
    sids = [f's{k}' for k in range(len(sessions))] + ['sx']
    active = [(r.choice(sids), r.choice([None, ''] + TIDS)) for _ in range(r.choice([0, 1, 2, 3, 6]))]
    druns = [(r.choice(DIDS), r.choice(sids)) for _ in range(r.choice([0, 1, 2, 3, 6]))]
    return {'p': 'R', 'e': r.choice(engines), 'sessions': sessions, 'active': active, 'druns': druns}


def r_pins():
    out = []
    # no runs; engine nowhere; every run on the default with no turn; every delegation found without write
    for e in range(10):
        out.append({'p': 'R', 'e': e, 'sessions': [], 'active': [], 'druns': []})
        s = {'turns': [('t1', e), ('t2', None)], 'def': e, 'delegs': [('d1', e, None), ('d2', e, [('running', e)])]}
        other = {'turns': [('t1', (e + 1) % 10)], 'def': (e + 2) % 10, 'delegs': [('d1', (e + 3) % 10, [('preparing', (e + 4) % 10)])]}
        out.append({'p': 'R', 'e': e, 'sessions': [s], 'active': [('s0', None), ('s0', ''), ('sx', 't1')],
                    'druns': [('d1', 's0'), ('d2', 's0'), ('d9', 's0'), ('d1', 'sx')]})
        out.append({'p': 'R', 'e': e, 'sessions': [other], 'active': [('s0', 't1'), ('s0', None)], 'druns': [('d1', 's0')]})
        # first match: a duplicate turn id, the first without an engine (falls back to the default, not the second)
        dup = {'turns': [('t1', 'noexec'), ('t1', e)], 'def': (e + 1) % 10, 'delegs': None}
        out.append({'p': 'R', 'e': e, 'sessions': [dup], 'active': [('s0', 't1')], 'druns': [('d1', 's0')]})
        dup2 = {'turns': [('t1', (e + 1) % 10), ('t1', e)], 'def': e, 'delegs': [('d1', None, None), ('d1', e, None)]}
        out.append({'p': 'R', 'e': e, 'sessions': [dup2], 'active': [('s0', 't1')], 'druns': [('d1', 's0')]})
        # attempts: every status on the engine, then a write delegation with two live attempts (counted once)
        for st in STATUSES:
            w = {'turns': [], 'def': None, 'delegs': [('d1', e, [(st, e)]), ('d2', None, [('completed', e), (st, e), ('running', e)])]}
            out.append({'p': 'R', 'e': e, 'sessions': [w], 'active': [], 'druns': [('d1', 's0'), ('d2', 's0')]})
    return out


def r_one(e, sessions, active, druns):
    return {'p': 'R', 'e': e, 'sessions': sessions, 'active': active, 'druns': druns}


def extra_fixed():
    out = []
    # every C0 control character in a turn id and in a reported login command
    for k in range(32):
        tid, text = 't' + chr(k), 'x' + chr(k) + 'y'
        s = {'turns': [('t', 1), (tid, 4)], 'def': 0, 'delegs': None}
        for e in (4, 1):
            out.append(r_one(e, [s], [('s0', tid)], []))
        out.append({'p': 'L', 'e': 4, 'rep': hx(text)})
        out.append({'p': 'B', 'e': 9, 'inst': None, 'locate': None, 'state': 'login-required', 'app': False, 'rep': hx(text), 'i18n': False})
    for e in range(10):
        empty = {'turns': [], 'def': e, 'delegs': []}
        # empty runs / turns / delegations / attempts; a run whose turn region is empty; write with no attempts
        out.append(r_one(e, [empty], [], []))
        out.append(r_one(e, [empty], [('s0', 't1')], []))
        out.append(r_one(e, [{'turns': [], 'def': None, 'delegs': [('d1', e, [])]}], [], [('d1', 's0')]))
        # every attempt status with a matching and a non-matching engine
        for st in STATUSES:
            for ae in (e, (e + 1) % 10):
                out.append(r_one(e, [{'turns': [], 'def': None, 'delegs': [('d1', e, [(st, ae)])]}], [], [('d1', 's0')]))
        # all ten engines with one run each
        out.append(r_one(e, [{'turns': [], 'def': k, 'delegs': None} for k in range(10)], [(f's{k}', None) for k in range(10)], []))
    return out


def gen_cases():
    r = random.Random(args.seed)
    cases = l_cases() + b_cases() + r_pins() + extra_fixed()
    print(f'fixed cases: {len(cases)} ({len(extra_fixed())} added by LMAP-AAO)')
    for _ in range(args.random):
        engines = r.choice([list(range(10)), [0, 1], [3, 4, 9], [r.randrange(10)]])
        cases.append(r_case(r, engines))
    return cases


def flatten(cs):
    """the host side of engineRunCount: per-session turn regions, the run rows, the first delegation match and its
    attempt region"""
    sess = {f's{k}': s for k, s in enumerate(cs['sessions'])}
    tids, teng, region = [], [], {}
    for sid, s in sess.items():
        a = len(tids)
        for tid, e in s['turns']:
            tids.append(tid)
            teng.append(e if isinstance(e, int) else -1)
        region[sid] = (a, len(tids))
    runs = []
    for sid, turn_id in cs['active']:
        s = sess.get(sid)
        a, b = region[sid] if s else (0, 0)
        d = -1 if s is None or s['def'] is None else s['def']
        runs.append((turn_id or '', int(bool(turn_id)), a, b, d))
    delegs, attempts = [], []
    for did, sid in cs['druns']:
        s = sess.get(sid)
        match = None
        if s is not None and s['delegs'] is not None:
            match = next((x for x in s['delegs'] if x[0] == did), None)
        a = len(attempts)
        if match is None:
            delegs.append((0, -1, a, a))
        elif match[2] is not None:
            attempts += [(STATUSES.index(st), ae) for st, ae in match[2]]
            delegs.append((2, -1 if match[1] is None else match[1], a, len(attempts)))
        else:
            delegs.append((1, -1 if match[1] is None else match[1], a, a))
    return tids, teng, runs, delegs, attempts


def harness_line(cs):
    """the host side: the flags / codes it passes (has_reported = loginCommand not undefined / null, install_only and
    explicit_unusable truthiness, state codes from exact strings)"""
    p = cs['p']
    if p == 'L':
        return f"L {cs['e']} {has_rep(cs['rep'])} {rep_text(cs['rep'])}"
    if p == 'B':
        unusable = int(bool(cs['locate'] and cs['locate'].get('explicitUnusable')))
        return (f"B {cs['e']} {int(bool(cs['inst']))} {unusable} {STATES.index(cs['state'])} {int(cs['app'])} "
                f"{has_rep(cs['rep'])} {rep_text(cs['rep'])}")
    if p == 'R':
        tids, teng, runs, delegs, attempts = flatten(cs)
        j = lambda xs: '/'.join(xs) or '-'
        return ' '.join(['R', str(cs['e']),
                         j([f'{hd(t)}.{h}.{a}.{b}.{d}' for t, h, a, b, d in runs]),
                         j([f'{hd(t)}:{e}' for t, e in zip(tids, teng)]),
                         j([f'{f}.{e}.{a}.{b}' for f, e, a, b in delegs]),
                         j([f'{s}:{e}' for s, e in attempts])])
    raise ValueError(p)


def manifest(root):
    """pruvc wants the manifest's root to be the input file, so a copied root.pruv gets its own pruv.json."""
    root = Path(root)
    if root == ROOT:
        return MANIFEST
    mf = root.parent / 'pruv.json'
    mf.write_text(json.dumps({**json.loads(MANIFEST.read_text()), 'root': root.name}))
    return mf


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
        extra, err = g.build_llvm_objects(sol['ll'], 'engblock', str(out))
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
    diffs = []
    for cs, want, line in zip(cases, expect, got):
        h, s = line.split('\t')
        res = {'hand': h, 'pruv': s}
        for lane in lanes:
            if res[lane] != want:
                diffs.append((lane, cs, want, res[lane]))
    return diffs, None


def run_cases(cases, expect):
    failed = False
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        diffs, err = compare(exe, cases, expect)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        by, per = {}, {}
        for lane, cs, _, _ in diffs:
            by[f"{lane}:{cs['p']}"] = by.get(f"{lane}:{cs['p']}", 0) + 1
        for cs in cases:
            per[cs['p']] = per.get(cs['p'], 0) + 1
        print(f'rs/{backend}: {len(cases)} cases {per}, {len(diffs)} unexplained differences {by}')
        for lane, cs, want, got in diffs[:10]:
            print('  DIFF', lane, str(cs)[:300], '\n    want', want[:200], '\n    got ', got[:200])
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits of root.pruv)
MUTANTS = [
    ('acp_arm', 'Engine::Cursor => { return true; }', 'Engine::Cursor => { return false; }'),
    ('reported_first', 'if has_reported {', 'if !has_reported {'),
    ('codex_claude', 'if engine == Engine::Codex {\n        return LoginSource::CodexLogin;', 'if engine == Engine::Claude {\n        return LoginSource::CodexLogin;'),
    ('install_first', 'if install_only {', 'if install_only && state != EngineState::Missing {'),
    ('missing_login', 'if state == EngineState::Missing {', 'if state == EngineState::Missing && !app_login {'),
    ('grok_verdict', 'if engine == Engine::Grok {', 'if engine == Engine::Claude {'),
    ('default_engine', 'let mut e: Option<Engine> = run.default_engine;', 'let mut e: Option<Engine> = None;'),
    ('has_turn', 'if run.has_turn {', 'if !run.has_turn {'),
    ('turn_eq', 'if string_eq(other, id) {', 'if len(other) == len(id) {'),
    ('turn_fallback', 'None => {}\n                    }\n                    break;', 'None => { e = None; }\n                    }\n                    break;'),
    ('first_match', '                    break;\n', ''),
    ('preparing', 'attempt.status == AttemptStatus::Preparing || attempt.status == AttemptStatus::Running', 'attempt.status == AttemptStatus::Running'),
    ('running', 'attempt.status == AttemptStatus::Preparing || attempt.status == AttemptStatus::Running', 'attempt.status == AttemptStatus::Preparing'),
    ('write_found', 'if item.found == Found::Write {', 'if item.found == Found::Plain {'),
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
            diffs, rerr = compare(exe, cases, expect, lanes=('pruv',))
            status = 'detected (runner failed)' if rerr else f'detected ({len(diffs)} cases)' if diffs else 'SURVIVED'
        results.append({'mutant': name, 'status': status})
        print(f'mutant {name}: {status}', flush=True)
    (WORK / 'mutants.json').write_text(json.dumps(results, indent=1))
    return any(r['status'] == 'SURVIVED' for r in results)


# ---------------------------------------------------------------- perf (smoke)
def memory(exe, n, which):
    """allocations and peak heap bytes of one pass, and the max RSS (KB) of that process"""
    p = subprocess.Popen([str(exe), 'mem', n, which], stdout=subprocess.PIPE, text=True)
    out = p.stdout.read()
    _, status, usage = os.wait4(p.pid, 0)
    p.returncode = os.waitstatus_to_exitcode(status)
    assert p.returncode == 0, f'mem {n} {which} failed'
    allocs, peak = map(int, out.split())
    return allocs, peak, usage.ru_maxrss // 1024 if sys.platform == 'darwin' else usage.ru_maxrss


def run_perf():
    failed = False
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        for n in args.cells.split(','):
            p = subprocess.run([str(exe), 'perf', str(args.rounds), n], capture_output=True, text=True, timeout=1800)
            if p.returncode:
                print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); failed = True; break
            h, s = map(int, p.stdout.split())
            (ha, hp, hr), (pa, pp, pr) = memory(exe, n, 'hand'), memory(exe, n, 'pruv')
            print(f'rs/{backend} run_count n={n} smoke: {s / h:.3f}x ({h} ns hand, {s} ns Pruv); allocs {pa}/{ha}, '
                  f'peak heap {pp}/{hp}, max RSS KB {pr}/{hr} (Pruv/hand)', flush=True)
    return failed


def normalize_hand(text):
    """Hand Rust spelled as Pruv spells it; anything left over is a structure difference."""
    text = re.sub(r'pub (\w+):', r'\1:', text)
    text = text.replace('&Vec<', 'Vec<')
    text = re.sub(r'let (\w+): &(\w+) = &(\w+)\[(\w+)\];', r'let \1: ref \2 = vec_get::<\2>(\3, i64(\4));', text)
    text = re.sub(r'let (\w+): &str = &(\w+)\.(\w+);', r'let \1: ref str = \2.\3;', text)
    text = text.replace('other == id', 'string_eq(other, id)')
    return re.sub(r'(\w+)\.len\(\)', r'len(\1)', text)


def check_structure():
    """Whole text (every fn and type, in order) after the spelling rules, then per fn the loop / allocation counts."""
    strip = lambda t: re.sub(r'(?m)^\s*(?://|#!?\[)[^\n]*\n', '', t)
    root, hand = strip(ROOT.read_text()), strip(HAND.read_text())
    actual = re.sub(r'(?m)^\s*(?:requires|ensures|invariant|decreases) [^\n]*\n', '', root)
    expected = normalize_hand(hand)
    if actual.split() != expected.split():
        diff = difflib.unified_diff(expected.split(), actual.split(), fromfile='hand', tofile='Pruv', lineterm='')
        print('structure DIFFERS\n' + '\n'.join(list(diff)[:60]))
        return True
    names, types = r'(?m)^(?:pub )?fn (\w+)', r'(?m)^(?:pub )?(struct|enum) (\w+)'
    fns, kinds = re.findall(names, hand), re.findall(types, hand)

    def counts(source, name, allocations):
        start = re.search(rf'(?m)^(?:pub )?fn {name}\b', source).start()
        following = re.search(r'(?m)^(?:pub )?(?:fn|struct|enum) ', source[start + 4:])
        body = source[start:start + 4 + following.start() if following else len(source)]
        return len(re.findall(r'(?m)^\s*while ', body)), len(re.findall(allocations, body))

    bad = fns != re.findall(names, root) or kinds != re.findall(types, root)
    for name in fns:
        bad |= (counts(hand, name, r'String::new\(|Vec::new\(|\.push\(|\.clone\(')
                != counts(root, name, r'string_new\(|vec_new::|vec_push::|copy\('))
    print(f'structure: {"DIFFERS" if bad else "0 differences"} ({len(fns)} fns, {len(kinds)} types)', flush=True)
    return bad


failed = check_structure()
if args.only in (None, 'cases', 'mutants'):
    cases, expect = judged_cases()
    if args.only in (None, 'cases'):
        failed |= run_cases(cases, expect)
    if args.only in (None, 'mutants'):
        failed |= run_mutants(cases, expect)
if args.only in (None, 'perf'):
    failed |= run_perf()
sys.exit(1 if failed else 0)
