"""LMAP-DE runner: generated cases (boundaries + random) judged by Node on the Lair source lines at 0db0d8f2, hand Rust and
Pruv compared on rs/rust and rs/llvm; mutants of root.pruv; a smoke perf cell (M/L) against hand.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--sizes M,L] [--lair-copy DIR]"""
import sys
sys.dont_write_bytecode = True
import argparse, importlib.util, json, random, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path('/Users/spica4345/Projects/lair')
LAIR_COMMIT = '0db0d8f2'
RULES, CONTRACT, TEXT = 'src/backend/app-rules-delivery.ts', 'src/backend/engine-contract.ts', 'src/shared/engine-text.ts'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=4000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--sizes', default='10000,1000000', help='perf n (calls) for the M and L cells')
ap.add_argument('--lair-copy', help=f'a folder holding {RULES}, {CONTRACT} and {TEXT} at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST = HERE / 'root.pruv', HERE / 'pruv.json'

# The exact source lines of app-rules-delivery.ts judged (asserted once each), in order: DELIVERY_GENERATION (17), rulesOf
# (23-35), appInstructionsInfo (71-75), Binding / RecordedTurns (77-78), lastRequestDelivered (81-83), narrationDelivered
# (90-94), appRulesPending (104-115). The comment lines between them are not copied.
LINES = [
    "const DELIVERY_GENERATION = '3';",
    "function rulesOf(language: InstructionLanguage, appActions: boolean, sections?: RulesSections): RulesText {\n  const memory = sections?.memory !== false;\n  const web = sections?.web !== false;\n  const codex = sections?.engine === 'codex';\n  const key = `${language}:${appActions ? 'actions' : 'plain'}:${memory ? 'memory' : 'nomemory'}:${web ? 'web' : 'noweb'}:${codex ? 'codex' : 'base'}`;\n  let found = cache.get(key);\n  if (!found) {\n    const text = appInstructions(language, { appActions, memory, web, ...(codex ? { engine: 'codex' as const } : {}) });\n    found = { text, version: createHash('sha256').update(`${text}\\n#delivery-${DELIVERY_GENERATION}`).digest('hex').slice(0, 12), chars: text.length };\n    cache.set(key, found);\n  }\n  return found;\n}",
    "export function appInstructionsInfo(language: InstructionLanguage, appActions = true, options?: RulesSections): { version: string; chars: number; base?: string; omitted?: ('memory' | 'web')[] } {\n  const { version, chars } = rulesOf(language, appActions, options);\n  const omitted: ('memory' | 'web')[] = [...(options?.memory === false ? ['memory' as const] : []), ...(options?.web === false ? ['web' as const] : [])];\n  return omitted.length ? { version, chars, base: rulesOf(language, appActions, { engine: options?.engine }).version, omitted } : { version, chars };\n}",
    'type Binding = { threadId?: string; lastTurnId?: string } | undefined;\ntype RecordedTurns = ReadonlyArray<{ id: string; status?: string; rules?: { app?: { narration?: boolean; version?: string } } }>;',
    'function lastRequestDelivered(binding: Binding, turns: RecordedTurns): boolean {\n  return turns.find(turn => turn.id === binding?.lastTurnId)?.rules?.app?.narration === true;\n}',
    "export function narrationDelivered(delivery: AppRulesDelivery, binding: Binding, turns: RecordedTurns): boolean {\n  if (delivery !== 'thread-start') return true;\n  if (!binding?.threadId) return true;\n  return lastRequestDelivered(binding, turns);\n}",
    "export function appRulesPending(delivery: AppRulesDelivery, binding: Binding, turns: RecordedTurns, currentVersion: string): boolean | undefined {\n  if (delivery === 'resume-inject') {\n    if (!binding?.threadId) return false;\n    const last = turns.find(turn => turn.id === binding.lastTurnId);\n    return !last || last.status !== 'completed' || !last.rules?.app?.version || last.rules.app.version !== currentVersion;\n  }\n  if (delivery !== 'prefix') return undefined;\n  if (!binding?.threadId) return true;\n  const last = turns.find(turn => turn.id === binding.lastTurnId);\n  if (last?.rules?.app?.narration !== true) return true;\n  return last.status === 'failed' || last.rules.app.version !== currentVersion;\n}",
]

# Lines the codes come from (asserted, not run): AppRulesDelivery (engine-contract.ts:247) and INSTRUCTION_LANGUAGES
# (engine-text.ts:21).
CODE_LINES = [
    (CONTRACT, "export type AppRulesDelivery = 'system' | 'thread-start' | 'prefix' | 'resume-inject';"),
    (TEXT, "export const INSTRUCTION_LANGUAGES: readonly InstructionLanguage[] = ['ko', 'en'];"),
]
# Judge prelude (not Lair text): the real createHash, a cache that records the keys rulesOf asks for (and never hits, so
# every call computes), an appInstructions stub. The trailing export exposes the private fns.
PRELUDE = ("import { createHash } from 'node:crypto';\n"
           "export const keys = [];\n"
           "const cache = { get(key) { keys.push(key); return undefined; }, set() {} };\n"
           "const appInstructions = () => '';\n")
EPILOGUE = 'export { lastRequestDelivered, rulesOf };\n'


def once(text, w, f):
    lines = text.split('\n')
    n = w.count('\n') + 1
    hits = sum(1 for i in range(len(lines)) if '\n'.join(lines[i:i + n]) == w)
    assert hits == 1, (f, w[:60], hits)


# ---------------------------------------------------------------- lair copy
def lair_copy():
    """rules.ts: prelude + the judged lines as of LAIR_COMMIT (git show, or --lair-copy) + export; spec_rules.ts: the same
    text (no KD edit)."""
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    texts = {}
    for f in (RULES, CONTRACT, TEXT):
        if args.lair_copy:
            texts[f] = (Path(args.lair_copy) / f).read_text()
        else:
            texts[f] = subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{f}'], capture_output=True, text=True,
                                      check=True).stdout
    for w in LINES:
        once(texts[RULES], w, RULES)
    for f, w in CODE_LINES:
        once(texts[f], w, f)
    s = PRELUDE + '\n'.join(LINES) + '\n' + EPILOGUE
    (dst / 'rules.ts').write_text(s)
    (dst / 'spec_rules.ts').write_text(s)
    return dst


# ---------------------------------------------------------------- cases
def uuid(r):
    h = '%032x' % r.getrandbits(128)
    return f'{h[:8]}-{h[8:12]}-{h[12:16]}-{h[16:20]}-{h[20:]}'


DELIVERIES = ['system', 'thread-start', 'prefix', 'resume-inject']
ODD_DELIVERIES = ['', 'Prefix', 'thread-start ', 'other']          # outside the union: all "other"
DCODE = {'thread-start': 1, 'prefix': 2, 'resume-inject': 3}
STATUSES = ['completed', 'failed', 'running', 'cancelled', 'Completed', '']
VERSIONS = ['0123456789ab', 'ba9876543210', '', '0123456789aB', '0123456789a', 'é123456789ab']
CUR = ['0123456789ab', '', 'ba9876543210']


def gen_turns(r, n):
    ids = [uuid(r) for _ in range(n)]
    if n and r.random() < 0.1:
        ids[r.randrange(n)] = ''                          # an empty id (matches an empty lastTurnId)
    if n > 1 and r.random() < 0.15:
        ids[r.randrange(n)] = ids[r.randrange(n)]         # a duplicate id: find() takes the first
    turns = []
    for i in ids:
        t = {'id': i}
        x = r.random()
        if x < 0.85:
            t['status'] = r.choice(STATUSES) if r.random() < 0.3 else r.choice(['completed', 'completed', 'failed'])
        y = r.random()
        if y < 0.1:
            pass                                          # no rules
        elif y < 0.2:
            t['rules'] = {}
        elif y < 0.3:
            t['rules'] = {'app': {}}
        else:
            app = {}
            z = r.random()
            if z < 0.6:
                app['narration'] = True
            elif z < 0.8:
                app['narration'] = False
            elif z < 0.85:
                app['narration'] = 'true'                 # outside the type: not `=== true`
            if r.random() < 0.85:
                app['version'] = r.choice(VERSIONS) if r.random() < 0.4 else VERSIONS[0]
            t['rules'] = {'app': app}
        turns.append(t)
    return turns


def gen_binding(r, turns):
    x = r.random()
    if x < 0.08:
        return None
    b = {}
    if r.random() < 0.85:
        b['threadId'] = '' if r.random() < 0.1 else uuid(r)
    y = r.random()
    if y < 0.7 and turns:
        b['lastTurnId'] = r.choice(turns)['id']
    elif y < 0.8:
        b['lastTurnId'] = '' if r.random() < 0.5 else uuid(r)
    elif y < 0.85 and turns:
        b['lastTurnId'] = turns[0]['id'][:-1]             # a prefix of a recorded id
    return b


def gen_sections(r):
    if r.random() < 0.15:
        return None
    s = {}
    for k in ('memory', 'web'):
        x = r.random()
        if x < 0.3:
            s[k] = False
        elif x < 0.6:
            s[k] = True
    x = r.random()
    if x < 0.4:
        s['engine'] = 'codex'
    elif x < 0.7:
        s['engine'] = r.choice(['claude', 'grok', 'Codex', ''])
    return s


def gen_cases():
    r = random.Random(args.seed)
    cases = []
    # every key / omitted combination
    for lang in ('ko', 'en'):
        for aa in (True, False):
            for mem in (None, True, False):
                for web in (None, True, False):
                    for eng in (None, 'codex', 'claude'):
                        for p in ('K', 'I'):
                            cases.append({'p': p, 'language': lang, 'appActions': aa,
                                          'sections': {'memory': mem, 'web': web, 'engine': eng}})
            for p in ('K', 'I'):
                cases.append({'p': p, 'language': lang, 'appActions': aa, 'sections': None})
    # binding edges over small turn lists
    base = gen_turns(r, 3)
    base[1].update({'status': 'completed', 'rules': {'app': {'narration': True, 'version': CUR[0]}}})
    bindings = [None, {}, {'threadId': ''}, {'threadId': 't'}, {'lastTurnId': base[1]['id']},
                {'threadId': '', 'lastTurnId': base[1]['id']}, {'threadId': 't', 'lastTurnId': base[1]['id']},
                {'threadId': 't', 'lastTurnId': ''}, {'threadId': 't', 'lastTurnId': 'nope'}]
    # the same list with the last turn's version empty: '' === '' for current '' but `!version` still says pending
    empty = json.loads(json.dumps(base))
    empty[1]['rules']['app']['version'] = ''
    for b in bindings:
        for turns in ([], base, empty):
            cases.append({'p': 'L', 'binding': b, 'turns': turns})
            for d in DELIVERIES + ODD_DELIVERIES[:1]:
                cases.append({'p': 'N', 'delivery': d, 'binding': b, 'turns': turns})
                for cur in CUR:
                    cases.append({'p': 'P', 'delivery': d, 'binding': b, 'turns': turns, 'current': cur})
    for _ in range(args.random):
        n = r.choice([0, 1, 2, 3, 5, 8]) if r.random() < 0.8 else r.randrange(0, 201)
        turns = gen_turns(r, n)
        b = gen_binding(r, turns)
        k = r.random()
        if k < 0.1:
            cases.append({'p': 'L', 'binding': b, 'turns': turns})
        elif k < 0.3:
            d = r.choice(ODD_DELIVERIES) if r.random() < 0.05 else r.choice(DELIVERIES + ['thread-start'] * 2)
            cases.append({'p': 'N', 'delivery': d, 'binding': b, 'turns': turns})
        elif k < 0.9:
            d = r.choice(ODD_DELIVERIES) if r.random() < 0.05 else r.choice(DELIVERIES + ['prefix', 'resume-inject'] * 2)
            cases.append({'p': 'P', 'delivery': d, 'binding': b, 'turns': turns,
                          'current': r.choice(CUR) if r.random() < 0.3 else CUR[0]})
        else:
            cases.append({'p': r.choice('KI'), 'language': r.choice(['ko', 'en']), 'appActions': r.random() < 0.5,
                          'sections': gen_sections(r)})
    return cases


# ---------------------------------------------------------------- harness lines
def hx(s):
    return 'x' + s.encode('utf-8').hex()


def ox(s):
    return '-' if s is None else hx(s)


def tri(v):
    return -1 if v is None else int(v is not False)


def turns_word(turns):
    if not turns:
        return '-'
    out = []
    for t in turns:
        st = {'completed': 0, 'failed': 1}.get(t.get('status'), 2)
        app = (t.get('rules') or {}).get('app') or {}
        nr = app.get('narration')
        nc = 1 if nr is True else 0 if nr is False else -1
        out.append(f"{hx(t['id'])[1:] and hx(t['id']) or 'x'}:{st}:{nc}:{ox(app.get('version'))}")
    return ','.join(out)


def bind_words(b, thread=True):
    hb = '0' if b is None else '1'
    b = b or {}
    w = [hb]
    if thread:
        w.append(ox(b.get('threadId')))
    w.append(ox(b.get('lastTurnId')))
    return w


def harness_line(cs):
    p = cs['p']
    if p in 'KI':
        s = cs['sections'] or {}
        return ' '.join([p, str(['ko', 'en'].index(cs['language'])), str(int(cs['appActions'])), str(tri(s.get('memory'))),
                         str(tri(s.get('web'))), str(int(s.get('engine') == 'codex'))])
    if p == 'L':
        return ' '.join(['L'] + bind_words(cs['binding'], thread=False) + [turns_word(cs['turns'])])
    d = str(DCODE.get(cs['delivery'], 0))
    w = [p, d] + bind_words(cs['binding']) + [turns_word(cs['turns'])]
    if p == 'P':
        w.append(hx(cs['current']))
    return ' '.join(w)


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
        extra, err = g.build_llvm_objects(sol['ll'], 'rulesdeliv', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs'])
                       .replace('@HAND@', str(HERE / 'hand/rulesdeliv.rs'))
                       .replace('@SB@', '.as_slice()' if backend == 'llvm' else '.as_bytes()'))
    exe = out / 'runner'
    cfg = ['--cfg', 'llvm'] if backend == 'llvm' else []
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', *cfg, str(harness), '-o', str(exe), *extra], capture_output=True, text=True)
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
    kinds, some = {}, {}
    for cs, e in zip(cases, expect):
        kinds[cs['p']] = kinds.get(cs['p'], 0) + 1
        v = e.split('\t')[0]
        some.setdefault(cs['p'], {})
        key = v if cs['p'] in 'LNP' else ('omit' if cs['p'] == 'I' and not v.startswith('-') else 'all')
        some[cs['p']][key] = some[cs['p']].get(key, 0) + 1
    print(f'judged: {len(cases)} cases {kinds}; results by kind {some}')
    return cases, expect


def compare(exe, cases, expect, lanes=('hand', 'pruv')):
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=600)
    if p.returncode:
        return None, p.stderr[-500:]
    got = p.stdout.split('\n')[:-1]
    assert len(got) == len(cases), (len(got), len(cases))
    diffs, kd = [], []
    for cs, e, line in zip(cases, expect, got):
        h, s = line.split('\t')
        ts, want = e.split('\t')
        if ts != want:
            kd.append(cs['p'])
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
        by = {}
        for _, cs, _, _ in diffs:
            by[cs['p']] = by.get(cs['p'], 0) + 1
        print(f'rs/{backend}: {len(cases)} cases, {len(diffs)} unexplained differences {by}; judged by spec: {len(kd)}')
        for d in diffs[:10]:
            print('  DIFF', str(d)[:600])
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits of root.pruv)
MUTANTS = [
    ('empty_thread', '    Some(t) => { return len(t) > 0; },', '    Some(t) => { return true; },'),
    ('find_last', '      return i;\n', '      i = i;\n'),
    ('narration_false', 'return k >= 0 && turn_narration[k] == 1;', 'return k >= 0 && turn_narration[k] != 0;'),
    ('resume_status', 'turn_status[k] != COMPLETED', 'turn_status[k] == FAILED'),
    ('resume_empty_version', '       || len(vec_get::<String>(turn_version, k)) == 0 || ', '       || '),
    ('prefix_failed', 'if turn_status[k] == FAILED || ', 'if '),
    ('prefix_no_thread', '  if !has_thread(has_binding, thread_id) {\n    return 1;', '  if !has_thread(has_binding, thread_id) {\n    return 0;'),
    ('other_delivery', '    return -1;\n  }\n  if !has_thread', '    return 1;\n  }\n  if !has_thread'),
    ('key_memory', '  if memory != 0 {\n    out', '  if memory == 1 {\n    out'),
    ('key_codex', '":codex"', '":Codex"'),
    ('mask_web', '    mask = mask + 2;', '    mask = mask + 1;'),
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
