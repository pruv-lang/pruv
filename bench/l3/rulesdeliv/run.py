"""LMAP-YV runner: generated cases (fixed + boundaries + random) judged by Node on the Lair source ranges at dc75b4738,
hand Rust and Pruv compared on rs/rust and rs/llvm; mutants of root.pruv; a smoke perf cell (M/L) against hand.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--sizes M,L] [--lair-copy DIR]"""
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, json, os, platform, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / 'tests'))
import llvm_lto  # noqa: E402
WORK = HERE / 'work'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = 'dc75b4738'
RULES, CONTRACT, TEXT = 'src/backend/app-rules-delivery.ts', 'src/backend/engine-contract.ts', 'src/shared/engine-text.ts'
PAIRS = ('rust', 'llvm')

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=4000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--sizes', default='10000,1000000', help='perf n (calls) for the M and L cells')
ap.add_argument('--compiler', default=os.environ.get('PRUVC_RS') or str(REPO / 'pruvc-rs/target/release/pruvc'))
ap.add_argument('--lair-copy', help=f'a folder holding {RULES}, {CONTRACT} and {TEXT} at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
ROOT, MANIFEST = HERE / 'root.pruv', HERE / 'pruv.json'

# The judged ranges (path, first line, last line, sha256 of those lines joined with '\n'); no Lair text is kept here.
# The RULES ranges are run, in order: DELIVERY_GENERATION, rulesOf, appInstructionsInfo, Binding / RecordedTurns,
# lastRequestDelivered, narrationDelivered, appRulesPending. The other two are only asserted: AppRulesDelivery and
# INSTRUCTION_LANGUAGES, which the enums come from.
RANGES = (
    (RULES, 20, 20, '5857199760b426299e03344d19e255046aaa229cbfd041c2386c393844b8b93a'),
    (RULES, 26, 39, 'd46afe3d4634f549a87e5efaa7712f633592c96459ebef1b46f55212ccaf8b95'),
    (RULES, 76, 82, 'c431305ecd56f1fbaa6167b7c784ad31fb99555ba6e3c915a2b013d9a4ff0663'),
    (RULES, 84, 85, '460c35976d5d5480ce2c8f25ee777c2743df7c83761babe4b5239d4201100449'),
    (RULES, 88, 90, '026f04dcae211449b3fc00a51100213912cd5155642a8beb58828c2bf19fb205'),
    (RULES, 97, 101, '92ec1cecfd6d14b2df94827759136ce58a355e3820b2fed2192c8d72ce863f9a'),
    (RULES, 111, 122, '6d9efe4031849df22e4fbd7b663ab26841465073901e4d4e50a6ccddb82b0cc4'),
    (CONTRACT, 254, 254, '69d731d40aa0b6ba89040f85ae224e6e67bd386e1945718531ee6dff5c35dc20'),
    (TEXT, 21, 21, 'f1391217a1745b47c2c81f8131ad162af47385244bdc87c27fbe686efeedee74'),
)
# Judge prelude (not Lair text): the real createHash, a cache that records the keys rulesOf asks for (and never hits, so
# every call computes), an appInstructions stub. The trailing export exposes the private fns.
PRELUDE = ("import { createHash } from 'node:crypto';\n"
           "export const keys = [];\n"
           "const cache = { get(key) { keys.push(key); return undefined; }, set() {} };\n"
           "const appInstructions = () => '';\n")
EPILOGUE = 'export { lastRequestDelivered, rulesOf };\n'


# ---------------------------------------------------------------- lair copy
def lair_copy():
    """rules.ts: prelude + the judged ranges as of LAIR_COMMIT (git show, or --lair-copy) + export; spec_rules.ts: the
    same text (no KD edit)."""
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    texts = {}
    for f in (RULES, CONTRACT, TEXT):
        if args.lair_copy:
            texts[f] = (Path(args.lair_copy) / f).read_text(encoding='utf-8')
        else:
            texts[f] = subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{f}'], capture_output=True,
                                      encoding='utf-8', check=True).stdout
    parts = []
    for f, first, last, digest in RANGES:
        cut = '\n'.join(texts[f].split('\n')[first - 1:last])
        assert hashlib.sha256(cut.encode()).hexdigest() == digest, (f, first, last)
        if f == RULES:
            parts.append(cut)
    s = PRELUDE + '\n'.join(parts) + '\n' + EPILOGUE
    (dst / 'rules.ts').write_text(s, encoding='utf-8')
    (dst / 'spec_rules.ts').write_text(s, encoding='utf-8')
    return dst


# ---------------------------------------------------------------- cases
def uuid(r):
    h = '%032x' % r.getrandbits(128)
    return f'{h[:8]}-{h[8:12]}-{h[12:16]}-{h[16:20]}-{h[20:]}'


DELIVERIES = ['system', 'thread-start', 'prefix', 'resume-inject']
ODD_DELIVERIES = ['', 'Prefix', 'thread-start ', 'other']          # outside the union: all "other"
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
    for k in ('memory', 'web', 'guides'):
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
    # every key / base / omitted combination
    for lang in ('ko', 'en'):
        for aa in (True, False):
            for mem in (None, True, False):
                for web in (None, True, False):
                    for guides in (None, True, False):
                        for eng in (None, 'codex', 'claude'):
                            for p in ('K', 'I'):
                                cases.append({'p': p, 'language': lang, 'appActions': aa,
                                              'sections': {'memory': mem, 'web': web, 'guides': guides, 'engine': eng}})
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
    random_start = len(cases)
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
    fixed = fixed_cases()
    print(f'fixed cases: {len(fixed)}; matrix and edges: {random_start}; random: {args.random}')
    return cases + fixed


# LMAPWXWY-T1: text that random generators rarely make, in every text field
ODD_TEXT = [chr(i) for i in range(32)] + ['"', '\\', '\u2028', '\u2029', '\ufeff', '']


def fixed_cases():
    out = []

    def turn(i, v):
        return {'id': i, 'status': 'completed', 'rules': {'app': {'narration': True, 'version': v}}}

    def all_three(binding, turns, current):
        out.append({'p': 'L', 'binding': binding, 'turns': turns})
        out.append({'p': 'N', 'delivery': 'thread-start', 'binding': binding, 'turns': turns})
        for d in ('prefix', 'resume-inject'):
            out.append({'p': 'P', 'delivery': d, 'binding': binding, 'turns': turns, 'current': current})

    for t in ODD_TEXT:
        all_three({'threadId': t, 'lastTurnId': 'a'}, [turn('a', 'v')], 'v')           # thread id
        all_three({'threadId': 't', 'lastTurnId': t}, [turn('a', 'v'), turn(t, 'v')], 'v')   # last id = turn id
        all_three({'threadId': 't', 'lastTurnId': 'a' + t}, [turn('a', 'v')], 'v')     # last id one char off
        all_three({'threadId': 't', 'lastTurnId': 'a'}, [turn('a' + t, 'v'), turn('a', 'w')], 'v')   # turn id
        all_three({'threadId': 't', 'lastTurnId': 'a'}, [turn('a', t)], t)             # both versions equal
        all_three({'threadId': 't', 'lastTurnId': 'a'}, [turn('a', 'v' + t)], 'v')     # recorded version one char off
        all_three({'threadId': 't', 'lastTurnId': 'a'}, [turn('a', 'v')], t + 'v')     # current version one char off
    all_three({'threadId': 't', 'lastTurnId': ''}, [], 'v')                            # empty list
    all_three({'threadId': 't', 'lastTurnId': ''}, [turn('a', 'v'), turn('', 'v')], 'v')   # the only match has id ''
    all_three({}, [{'id': ''}], '')                                                    # flag-only records
    all_three({'threadId': 't', 'lastTurnId': 'a'}, [{'id': 'a'}], '')
    # guides with and without app actions, and next to an omitted section
    for aa in (True, False):
        for sections in ({'guides': False}, {'guides': True}, {'guides': False, 'memory': False},
                         {'guides': False, 'web': False, 'engine': 'codex'}):
            for p in ('K', 'I'):
                out.append({'p': p, 'language': 'en', 'appActions': aa, 'sections': sections})
    return out


# ---------------------------------------------------------------- harness lines
def hx(s):
    return 'x' + s.encode('utf-8').hex()


def ox(s):
    return '-' if s is None else hx(s)


def tri(v):
    return '-' if v is None else str(int(v is not False))


def turns_word(turns):
    if not turns:
        return '-'
    out = []
    for t in turns:
        st = {'completed': 'c', 'failed': 'f'}.get(t.get('status'), 'o')
        app = (t.get('rules') or {}).get('app') or {}
        nr = app.get('narration')
        nc = '1' if nr is True else '0' if nr is False else '-'
        out.append(f"{hx(t['id'])}:{st}:{nc}:{ox(app.get('version'))}")
    return ','.join(out)


def bind_words(b):
    hb = '0' if b is None else '1'
    b = b or {}
    return [hb, ox(b.get('threadId')), ox(b.get('lastTurnId'))]


def harness_line(cs):
    p = cs['p']
    if p in 'KI':
        s = cs['sections'] or {}
        return ' '.join([p, cs['language'], str(int(cs['appActions'])), tri(s.get('memory')), tri(s.get('web')),
                         tri(s.get('guides')), str(int(s.get('engine') == 'codex'))])
    if p == 'L':
        return ' '.join(['L'] + bind_words(cs['binding']) + [turns_word(cs['turns'])])
    d = cs['delivery'] if cs['delivery'] in DELIVERIES else 'system'   # outside the union: the host's System (D5)
    w = [p, d] + bind_words(cs['binding']) + [turns_word(cs['turns'])]
    if p == 'P':
        w.append(hx(cs['current']))
    return ' '.join(w)


def tool(name):
    return shutil.which(name) or str(Path.home() / '.cargo/bin' / name)


def build(backend, tag, root=None):
    """root: optional mutant root.pruv. Returns (exe, diagnostics)."""
    out = WORK / tag
    if out.exists():
        shutil.rmtree(out)
    out.mkdir()
    src = out / 'root.pruv'
    src.write_text((root or ROOT).read_text(encoding='utf-8'), encoding='utf-8')
    manifest = out / 'pruv.json'
    shutil.copyfile(MANIFEST, manifest)
    binding = out / 'solution.rs'
    llvm = backend == 'llvm'
    artifact = out / 'gen.ll' if llvm else binding
    cmd = [args.compiler, str(src), '--manifest', str(manifest), '--backend', backend, '-o', str(artifact),
           '--proof-cache', str(WORK / 'proof'), '--module-cache', str(WORK / 'modules')]
    if llvm:
        cmd += ['--rust-bindings', str(binding)]
    p = subprocess.run(cmd, capture_output=True, encoding='utf-8')
    if p.returncode:
        return None, (p.stdout + p.stderr)[-1500:]
    link = []
    if llvm:
        clang = os.environ.get('PRUV_CLANG') or shutil.which('clang') or 'clang'
        link = llvm_lto.bench_link_args(clang, artifact, REPO / 'pruvc/runtime.c', rustc=tool('rustc'))
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text(encoding='utf-8').replace('@SOL@', str(binding))
                       .replace('@HAND@', str(HERE / 'hand/rulesdeliv.rs')), encoding='utf-8')
    exe = out / 'runner'
    p = subprocess.run([tool('rustc'), '-O', '--edition', '2021', str(harness), '-o', str(exe), *link],
                       capture_output=True, encoding='utf-8')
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
    for backend in PAIRS:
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
    ('empty_thread', '        Some(t) => { return len(t) > 0; }', '        Some(t) => { return true; }'),
    ('find_last', '      return Some(i);\n    }\n    i = i + 1;', '    }\n    i = i + 1;'),
    ('narration_false', '        Some(n) => { return n; }', '        Some(n) => { return true; }'),
    ('resume_status', 'if turn.status != Status::Completed {', 'if turn.status == Status::Failed {'),
    ('resume_empty_version', 'return Some(len(v) == 0 || !string_eq(v, current));', 'return Some(!string_eq(v, current));'),
    ('prefix_failed', 'if turn.status == Status::Failed {\n        return Some(true);', 'if turn.status == Status::Failed {\n        return Some(false);'),
    ('prefix_no_thread', 'return Some(delivery == Delivery::Prefix);', 'return Some(false);'),
    ('other_delivery', 'if delivery != Delivery::Prefix && delivery != Delivery::ResumeInject {\n    return None;',
     'if delivery != Delivery::Prefix && delivery != Delivery::ResumeInject {\n    return Some(true);'),
    ('key_memory', 'let memory: bool = match sections.memory { Some(m) => m, None => true };',
     'let memory: bool = match sections.memory { Some(m) => m, None => false };'),
    ('key_codex', '":codex"', '":Codex"'),
    ('omitted_web', 'return Some(Omitted { memory: memory, web: web });', 'return Some(Omitted { memory: memory, web: memory });'),
    ('guides_ignored', 'if guides {\n    out', 'if true {\n    out'),
    ('guides_without_actions', 'let guides: bool = app_actions && match sections.guides', 'let guides: bool = match sections.guides'),
    ('full_no_base', 'if !memory && !web && !full {', 'if !memory && !web {'),
    ('omitted_stale', 'return Some(Omitted { memory: memory, web: web });', 'return Some(Omitted { memory: memory || full, web: web });'),
    ('base_key_caller_guides', 'Sections { memory: None, web: None, guides: None, codex: codex }',
     'Sections { memory: None, web: None, guides: Some(false), codex: codex }'),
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
            found = re.search(r'"code": "([^"]+)"', err)
            code = found.group(1) if found else err[:80]
            status = f'rejected ({code})'
        else:
            res, rerr = compare(exe, cases, expect, lanes=('pruv',))
            status = 'detected (runner failed)' if rerr else f'detected ({len(res[0])} cases)' if res[0] else 'SURVIVED'
        results.append({'mutant': name, 'status': status})
        print(f'mutant {name}: {status}', flush=True)
    (WORK / 'mutants.json').write_text(json.dumps(results, indent=1))
    return any(r['status'] == 'SURVIVED' for r in results)


# ---------------------------------------------------------------- perf (smoke)
def one_run(exe, lane, n):
    """One process: the harness's timed pass plus that process's max RSS (bytes) from /usr/bin/time."""
    mac = platform.system() == 'Darwin'
    p = subprocess.run(['/usr/bin/time', '-l' if mac else '-v', str(exe), 'perf', lane, str(n)], capture_output=True,
                       text=True, timeout=1800)
    if p.returncode:
        raise RuntimeError(p.stderr[-500:])
    j = json.loads(p.stdout)
    if mac:
        j['rss'] = int(re.search(r'(\d+)\s+maximum resident set size', p.stderr).group(1))
    else:
        j['rss'] = 1024 * int(re.search(r'Maximum resident set size \(kbytes\): (\d+)', p.stderr).group(1))
    return j


def run_perf():
    med = lambda v: sorted(v)[len(v) // 2]
    for backend in PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); continue
        print(f'rs/{backend} perf smoke, load {os.getloadavg()[0]:.1f} ({platform.system()}; median of {args.rounds} alternating '
              'processes; ratio = Pruv / hand)')
        for n in args.sizes.split(','):
            for cell in ('pending', 'key', 'info'):
                runs = {'hand': [], 'pruv': []}
                for _ in range(args.rounds):
                    for who in runs:
                        runs[who].append(one_run(exe, f'{cell}_{who}', int(n)))
                h, s = runs['hand'], runs['pruv']
                ht, st = med([x['ns'] for x in h]), med([x['ns'] for x in s])
                hr, sr = med([x['rss'] for x in h]), med([x['rss'] for x in s])
                print(f"  {cell:<7} n={n:<8} time {st / max(ht, 1):.3f} ({st}/{ht} ns) allocs {s[0]['allocs']}/{h[0]['allocs']} "
                      f"peak_heap {s[0]['peak_heap']}/{h[0]['peak_heap']} rss {sr / hr:.3f} ({sr}/{hr})"
                      f"{'' if s[0]['check'] == h[0]['check'] else '  CHECK MISMATCH'}", flush=True)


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
