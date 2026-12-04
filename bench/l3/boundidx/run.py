"""LMAP-DJ runner: generated cases (boundaries + random) judged by Node on the Lair source lines at 125f84be, hand Rust and
Pruv compared on rs/rust and rs/llvm; mutants of root.pruv; a smoke perf cell (M/L) against hand.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--sizes M,L] [--lair-copy DIR]"""
import sys
sys.dont_write_bytecode = True
import argparse, importlib.util, json, random, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path('/Users/spica4345/Projects/lair')
LAIR_COMMIT = '125f84be'
BOUND = 'src/backend/engine-import/bound.ts'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=3000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--sizes', default='1000,100000', help='perf session counts for the M and L cells')
ap.add_argument('--lair-copy', help=f'a folder holding {BOUND} at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST = HERE / 'root.pruv', HERE / 'pruv.json'

# The exact source lines judged (asserted once each), in order: sessionThreads bound.ts:15, excludedFromBound 30,
# boundSessionIndex 35, boundThreadIndex 48.
LINES = [
    'export function* sessionThreads(session: Session): Generator<BoundThread> {\n'
    '  const origin = session.externalThread;\n'
    '  if (origin) {\n'
    '    yield { engine: origin.engine, thread: origin.thread };\n'
    '    for (const fork of origin.forks ?? []) yield { engine: origin.engine, thread: fork };\n'
    '  }\n'
    '  // 엔진 터미널 대화(Lair 안 터미널)도 같은 번호를 쓴다. Claude·Grok 은 앱이 정한 번호, Codex 는 훅이 알린 번호가 cliSession 에 있다.\n'
    '  const cli = session.terminal?.cliSession;\n'
    "  if (cli) yield { engine: session.engine ?? 'codex', thread: cli };\n"
    '  for (const [slot, bound] of Object.entries(session.engineThreads ?? {})) {\n'
    "    if (bound?.threadId) yield { engine: slot.split(':', 1)[0], thread: bound.threadId };\n"
    '  }\n'
    '}',
    'export function excludedFromBound(session: Session, isTemporary: (id: string) => boolean): boolean {\n'
    '  return session.temporary === true || isTemporary(session.id);\n'
    '}',
    'export function boundSessionIndex(sessions: Iterable<Session>, isTemporary: (id: string) => boolean): Map<string, string> {\n'
    '  const out = new Map<string, string>();\n'
    '  for (const session of sessions) {\n'
    '    if (excludedFromBound(session, isTemporary)) continue;\n'
    '    for (const bound of sessionThreads(session)) {\n'
    '      const key = `${bound.engine}:${bound.thread}`;\n'
    '      if (!out.has(key)) out.set(key, session.id);\n'
    '    }\n'
    '  }\n'
    '  return out;\n'
    '}',
    'export function boundThreadIndex(sessions: Iterable<Session>, isTemporary: (id: string) => boolean): Set<string> {\n'
    '  const index = new Set<string>();\n'
    '  for (const session of sessions) {\n'
    '    if (excludedFromBound(session, isTemporary)) continue;\n'
    '    for (const { engine, thread } of sessionThreads(session)) index.add(`${engine}:${thread}`);\n'
    '  }\n'
    '  return index;\n'
    '}',
]
# KD edits for spec_bound.ts (README.md "Intent / bug / accident")
SPEC_EDITS = [
    ('  if (origin) {\n', '  if (origin && origin.engine) {\n'),                                        # KD-1
    ("engine: session.engine ?? 'codex'", "engine: session.engine || 'codex'"),                           # KD-2
]


# ---------------------------------------------------------------- lair copy
def lair_copy():
    """bound.ts: the judged lines as of LAIR_COMMIT (git show, or --lair-copy); spec_bound.ts: the same with SPEC_EDITS."""
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    if args.lair_copy:
        text = (Path(args.lair_copy) / BOUND).read_text()
    else:
        text = subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{BOUND}'], capture_output=True, text=True,
                              check=True).stdout
    lines = text.split('\n')
    for w in LINES:
        n = w.count('\n') + 1
        hits = sum(1 for i in range(len(lines)) if '\n'.join(lines[i:i + n]) == w)
        assert hits == 1, (w[:50], hits)
    s = '\n'.join(LINES) + '\n'
    (dst / 'bound.ts').write_text(s)
    for old, new in SPEC_EDITS:
        assert s.count(old) == 1, old
        s = s.replace(old, new)
    (dst / 'spec_bound.ts').write_text(s)
    return dst


# ---------------------------------------------------------------- cases
ENGINES = ['codex', 'claude', 'grok', 'kiro', '']                  # '' = present but empty (KD-1 / KD-2)
THREADS = ['t1', 't2', 't3', 'a:b', '스레드', '']
SLOTS = ['codex', 'claude', 'claude:lead', 'grok:x:y', ':lead', '', '0', '7', '12', '012', 'é:1', 'codex:2']


def is_index(k):
    """an array-index key (Object.entries lists these first, ascending)."""
    return k.isascii() and k.isdigit() and (k == '0' or not k.startswith('0')) and int(k) < 2 ** 32 - 1


def entries(d):
    """Object.entries order of a JSON object written in insertion order d."""
    ix = sorted((k for k in d if is_index(k)), key=int)
    return [(k, d[k]) for k in ix] + [(k, v) for k, v in d.items() if not is_index(k)]


def gen_session(r, i):
    s = {'id': f's{i}'}
    t = r.random()
    if t < 0.1:
        s['temporary'] = True
    elif t < 0.15:
        s['temporary'] = False
    e = r.random()
    if e < 0.75:
        s['engine'] = r.choice(ENGINES[:-1]) if r.random() < 0.9 else ''
    if r.random() < 0.6:
        o = {'engine': r.choice(ENGINES[:-1]) if r.random() < 0.93 else '', 'thread': r.choice(THREADS)}
        f = r.random()
        if f < 0.3:
            o['forks'] = []
        elif f < 0.7:
            o['forks'] = [r.choice(THREADS) for _ in range(r.randint(1, 3))]
        s['externalThread'] = o
    tm = r.random()
    if tm < 0.2:
        s['terminal'] = {}
    elif tm < 0.6:
        s['terminal'] = {'cliSession': r.choice(THREADS)}
    if r.random() < 0.6:
        d = {}
        for _ in range(r.randint(0, 4)):
            b = r.random()
            d[r.choice(SLOTS)] = None if b < 0.1 else {} if b < 0.2 else {'threadId': r.choice(THREADS)}
        s['engineThreads'] = d
    return s


def gen_cases():
    r = random.Random(args.seed)
    cases = [{'p': 'E', 'session': {'id': 's0', **({} if t is None else {'temporary': t})}, 'host': h}
             for t in (None, True, False) for h in (False, True)]
    edge = [
        [],
        [{'id': 's0'}],
        [{'id': 's0', 'externalThread': {'engine': 'codex', 'thread': 't1'}}],
        [{'id': 's0', 'externalThread': {'engine': '', 'thread': 't1', 'forks': ['t2']}}],              # KD-1
        [{'id': 's0', 'engine': '', 'terminal': {'cliSession': 't1'}}],                                   # KD-2
        [{'id': 's0', 'terminal': {'cliSession': 't1'}}],                                                 # absent -> codex
        [{'id': 's0', 'terminal': {'cliSession': ''}}],
        [{'id': 's0', 'engineThreads': {'claude:a:b': {'threadId': 't1'}, '': {'threadId': 't2'}, ':x': {'threadId': 't3'},
                                        'grok': None, 'kiro': {}, 'codex': {'threadId': ''}}}],
        [{'id': 's0', 'engineThreads': {'b': {'threadId': 't1'}, '10': {'threadId': 't2'}, '2': {'threadId': 't3'},
                                        '012': {'threadId': 't4'}}}],                                    # entries order
        [{'id': 's0', 'temporary': True, 'externalThread': {'engine': 'codex', 'thread': 't1'}},
         {'id': 's1', 'externalThread': {'engine': 'codex', 'thread': 't1'}}],
        [{'id': 's0', 'externalThread': {'engine': 'codex', 'thread': 't1', 'forks': ['t1', 't1']},
          'terminal': {'cliSession': 't1'}, 'engineThreads': {'codex': {'threadId': 't1'}}},
         {'id': 's1', 'engine': 'codex', 'terminal': {'cliSession': 't1'}}],
    ]
    for ss in edge:
        for hm in range(1 << min(len(ss), 2)):
            cases.append({'p': 'B', 'sessions': ss, 'host': [bool(hm >> i & 1) for i in range(len(ss))]})
    for _ in range(args.random):
        n = r.choice([0, 1, 2, 3, 4, 5, 6, 8, 12])
        ss = [gen_session(r, i) for i in range(n)]
        cases.append({'p': 'B', 'sessions': ss, 'host': [r.random() < 0.08 for _ in range(n)]})
    return cases


# ---------------------------------------------------------------- harness lines (README.md "Entries")
def hx(s):
    return 'x' + s.encode('utf-8').hex()


def lst(xs):
    return ','.join(xs) if xs else '_'


def harness_line(cs):
    if cs['p'] == 'E':
        return f"E {int(cs['session'].get('temporary') is True)} {int(cs['host'])}"
    temp, host, eng, oe, ot, fe, forks, cli, se, slot, st = ([] for _ in range(11))
    for s, h in zip(cs['sessions'], cs['host']):
        temp.append(str(int(s.get('temporary') is True)))
        host.append(str(int(h)))
        eng.append(hx(s.get('engine', '')))
        o = s.get('externalThread')
        oe.append(hx(o['engine'] if o else ''))
        ot.append(hx(o['thread'] if o else ''))
        forks += [hx(f) for f in (o or {}).get('forks') or []]
        fe.append(str(len(forks)))
        cli.append(hx((s.get('terminal') or {}).get('cliSession') or ''))
        for k, b in entries(s.get('engineThreads') or {}):
            slot.append(hx(k))
            st.append(hx((b or {}).get('threadId') or ''))
        se.append(str(len(slot)))
    return ' '.join(['B'] + [lst(x) for x in (temp, host, eng, oe, ot, fe, forks, cli, se, slot, st)])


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
        extra, err = g.build_llvm_objects(sol['ll'], 'boundidx', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs'])
                       .replace('@HAND@', str(HERE / 'hand/boundidx.rs')))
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
    assert not any('ORDER' in e for e in expect), 'Map / Set key order differ'
    (WORK / 'cases.txt').write_text('\n'.join(harness_line(cs) for cs in cases) + '\n')
    kinds = {}
    nkeys = 0
    for cs, e in zip(cases, expect):
        kinds[cs['p']] = kinds.get(cs['p'], 0) + 1
        if cs['p'] == 'B':
            k = e.split('\t')[1].split('|')[0]
            nkeys += len(k.split(',')) if k else 0
    print(f'judged: {len(cases)} cases {kinds}; {nkeys} keys in total')
    return cases, expect


def kd_rows(cs):
    """the KD rows a case meets (an origin with engine '' / a cli with engine '')."""
    rows = set()
    for s, h in zip(cs.get('sessions', []), cs.get('host', [])):
        if s.get('temporary') is True or h:
            continue
        o = s.get('externalThread')
        if o and o['engine'] == '':
            rows.add('KD-1')
        if (s.get('terminal') or {}).get('cliSession') and s.get('engine') == '':
            rows.add('KD-2')
    return rows


def compare(exe, cases, expect, lanes=('hand', 'pruv')):
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=600)
    if p.returncode:
        return None, p.stderr[-500:]
    got = p.stdout.split('\n')[:-1]
    assert len(got) == len(cases), (len(got), len(cases))
    diffs, kd = [], {}
    for cs, e, line in zip(cases, expect, got):
        h, s = line.split('\t')
        ts, want = e.split('\t')
        if ts != want:
            rows = kd_rows(cs)
            assert rows, ('ts/spec differ outside a KD row', cs)
            for row in rows:
                kd[row] = kd.get(row, 0) + 1
        for lane, v in (('hand', h), ('pruv', s)):
            if lane in lanes and v != want:
                diffs.append((lane, cs, want, v))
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
        print(f'rs/{backend}: {len(cases)} cases, {len(diffs)} unexplained differences; judged by spec (ts != spec): {kd}')
        for d in diffs[:10]:
            print('  DIFF', str(d)[:600])
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits of root.pruv)
MUTANTS = [
    ('origin_no_seen', 'if !set_contains::<String>(seen, ko) {', 'if true {'),
    ('fork_skip', '        let mut j: i64 = f0;', '        let mut j: i64 = fp;'),
    ('codex_default', 'return key("codex", cli);', 'return key("claude", cli);'),
    ('cli_empty', 'if !is_empty(vec_get::<String>(cli, i)) {', 'if true {'),
    ('slot_thread_empty', 'if !is_empty(vec_get::<String>(slot_thread, j)) {', 'if true {'),
    ('slot_whole', 'key(subview(slot, 0, c), thread)', 'key(subview(slot, 0, len(slot)), thread)'),
    ('key_sep', 'string_push_char(move k, 58)', 'string_push_char(move k, 47)'),
    ('host_flag', 'host_temporary[i] == 1)', 'false)'),
    ('origin_empty', 'if !is_empty(vec_get::<String>(origin_engine, i)) {', 'if true {'),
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
            code = err[0].get('code') if isinstance(err, list) and err and isinstance(err[0], dict) else str(err)[:60]
            status = f'rejected ({code})'
        else:
            res, rerr = compare(exe, cases, expect, lanes=('pruv',))
            status = 'detected (runner failed)' if rerr else f'detected ({len(res[0])} cases)' if res[0] else 'SURVIVED'
        results.append({'mutant': name, 'status': status})
        print(f'mutant {name}: {status}', flush=True)
    (WORK / 'mutants.json').write_text(json.dumps(results, indent=1))
    return any(r['status'] == 'SURVIVED' for r in results)


# ---------------------------------------------------------------- perf (smoke, loaded)
def run_perf():
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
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
        print(f'\nrs/{backend} perf, smoke, loaded (median ns over {args.rounds} rounds; ratio = Pruv / hand; allocs per round)')
        for (lane, n), j in sorted(rows.items(), key=lambda kv: (kv[0][1], kv[0][0])):
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                print(f"  {lane[:-5]:<6} n={n:<8} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']}"
                      f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}")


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
