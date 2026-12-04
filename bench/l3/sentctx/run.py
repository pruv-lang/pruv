"""LMAP-EN runner: generated cases (boundaries + random) judged by Node on the Lair source lines at 590e20c4, hand Rust and
Pruv compared on rs/rust and rs/llvm; mutants of root.pruv; the structure check against hand; smoke perf cells.
usage: run.py [--only cases|mutants|structure|perf] [--seed N] [--random N] [--rounds N] [--calls N] [--lair-copy DIR]"""
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, json, os, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path('/Users/spica4345/Projects/lair')
LAIR_COMMIT = '590e20c4'
SRC = 'src/backend/sent-context.ts'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'structure', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=3000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--calls', type=int, default=100000, help='perf calls per cell (L)')
ap.add_argument('--lair-copy', help=f'a folder holding {SRC} at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
ROOT = HERE / 'root.pruv'
NAMES = ['memory', 'rules', 'output']

# The exact source lines judged (asserted once each): sent-context.ts:3 and 6-106 (README.md "How to run").
IMPORT = "import { createHash } from 'node:crypto';"
EXTRA = 'type EngineThread = any;\ntype Session = any;\n'


def lair_copy():
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    if args.lair_copy:
        text = (Path(args.lair_copy) / SRC).read_text()
    else:
        text = subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{SRC}'], capture_output=True, text=True,
                              check=True).stdout
    lines = text.split('\n')
    assert lines[2] == IMPORT and lines[3].startswith('import type '), lines[2:4]
    body = '\n'.join(lines[5:106])
    assert body.startswith("export type SentContext = ") and body.endswith('  }\n}'), (body[:40], body[-10:])
    for w in (IMPORT, body):
        assert text.count(w) == 1, w[:50]
    (dst / 'sent.ts').write_text(IMPORT + '\n' + EXTRA + body + '\n')
    return dst


# ---------------------------------------------------------------- cases
def fp(t):
    return hashlib.sha256(t.encode('utf-8')).hexdigest()[:16]


ENGINES = ['claude', 'codex', 'grok', 'kiro', 'opencode', 'qwen', 'agy', 'gemini', '', 'Claude', 'codex ', 'claudex']
TEXTS = ['', 'x', '# memory\n- a', '규칙 블록', 'output folder: /tmp/결과', 'a' * 300, 'é', ' ']
THREADS = ['', 't', 'th-1', 'th-2', 'th-1x', '019a5f2e-7c1d-7b3e-9f00-0123456789ab', 'Ω' * 32, 'a' * 64]


def rand_binding(r, resume, prints, allow_none=True):
    if allow_none and r.random() < 0.1:
        return None
    b = {}
    u = r.random()
    if u < 0.55 and resume is not None:
        b['threadId'] = resume
    elif u < 0.85:
        b['threadId'] = r.choice(THREADS)
    if r.random() < 0.12:
        b['fork'] = r.choice([True, False])
    if r.random() < 0.12:
        b['rewind'] = r.choice([{'turnId': 'x', 'mode': 'turn'}, {}])
    if r.random() < 0.8:
        sc = {}
        for i, k in enumerate(NAMES):
            w = r.random()
            if w < 0.55 and prints[i] is not None:
                sc[k] = prints[i]
            elif w < 0.75:
                sc[k] = r.choice([fp('old'), fp(''), '', prints[i][:15] if prints[i] else 'z', (prints[i] or 'q') + 'x'])
        b['sentContext'] = sc
    return b


def rand_blocks(r):
    return {k: (r.choice(TEXTS) if r.random() < 0.75 else None) for k in NAMES}


def gen(r, kind):
    engine = r.choice(ENGINES[:2] * 4 + ENGINES)
    resume = None if r.random() < 0.15 else r.choice(THREADS)
    blocks = rand_blocks(r)
    prints = [fp(blocks[k]) if blocks[k] is not None else None for k in NAMES]
    b0 = rand_binding(r, resume, prints)
    cs = {'p': kind, 'engine': engine, 'resume': resume, 'binding0': b0, 'blocks': blocks}
    if kind == 'R':
        w = r.random()
        if w < 0.5 and b0 is not None:
            b1 = json.loads(json.dumps(b0))
        else:
            b1 = rand_binding(r, resume, prints)
        thread = r.choice([resume or 'th-1', resume or '', r.choice(THREADS)])
        if b1 is not None and r.random() < 0.6:
            b1['threadId'] = thread
        elif b1 is not None and r.random() < 0.3:
            b1['threadId'] = r.choice(THREADS)
        cs.update(binding1=b1, compact=r.choices([0, 1, 2], [70, 15, 15])[0], rec=int(r.random() < 0.08), thread=thread)
    return cs


def edges():
    E = []
    blocks = {'memory': 'M', 'rules': '', 'output': 'O'}
    pr = [fp('M'), fp(''), fp('O')]
    full = {'memory': pr[0], 'rules': pr[1], 'output': pr[2]}
    for engine in ('claude', 'codex', 'grok', ''):
        for resume in (None, '', 'th-1'):
            for b0 in (None, {}, {'threadId': 'th-1'}, {'threadId': 'th-1', 'sentContext': full},
                       {'threadId': 'th-1', 'sentContext': {}}, {'threadId': 'th-2', 'sentContext': full},
                       {'threadId': '', 'sentContext': full}, {'sentContext': full},
                       {'threadId': 'th-1', 'fork': True, 'sentContext': full},
                       {'threadId': 'th-1', 'rewind': {'mode': 'turn'}, 'sentContext': full},
                       {'threadId': 'th-1', 'sentContext': {'memory': pr[0], 'output': fp('o2')}}):
                for bl in (blocks, {'memory': None, 'rules': None, 'output': None}, {'memory': 'M', 'rules': None, 'output': None}):
                    E.append({'p': 'P', 'engine': engine, 'resume': resume, 'binding0': b0, 'blocks': bl})
                    for compact in (0, 1, 2):
                        for rec in (0, 1):
                            for thread in ('th-1', 'th-2', ''):
                                b1 = None if b0 is None else {**json.loads(json.dumps(b0)), 'threadId': thread}
                                E.append({'p': 'R', 'engine': engine, 'resume': resume, 'binding0': b0, 'blocks': bl,
                                          'binding1': b1, 'compact': compact, 'rec': rec, 'thread': thread})
    # binding1 without a threadId / without a binding
    for b1 in (None, {}, {'sentContext': full}):
        E.append({'p': 'R', 'engine': 'claude', 'resume': 'th-1', 'binding0': {'threadId': 'th-1'}, 'blocks': blocks,
                  'binding1': b1, 'compact': 0, 'rec': 0, 'thread': 'th-1'})
    return E


def gen_cases():
    r = random.Random(args.seed)
    return edges() + [gen(r, 'P') for _ in range(args.random)] + [gen(r, 'R') for _ in range(args.random)]


# ---------------------------------------------------------------- harness lines
def hx(s):
    return 'x' + (s or '').encode('utf-8').hex()


def ecode(e):
    return {'claude': 1, 'codex': 2}.get(e, 0)


def bind_fields(b):
    """has_binding has_bound bound fork rewind has_field stored_has stored0 stored1 stored2"""
    if b is None:
        return ['0', '0', hx(''), '0', '0', '0', '0', hx(''), hx(''), hx('')]
    sc = b.get('sentContext')
    mask = sum(1 << i for i, k in enumerate(NAMES) if sc is not None and k in sc)
    return (['1', str(int('threadId' in b)), hx(b.get('threadId')), str(int(bool(b.get('fork')))),
             str(int(b.get('rewind') is not None)), str(int(sc is not None)), str(mask)]
            + [hx(sc.get(k) if sc else None) for k in NAMES])


def harness_line(cs):
    present = sum(1 << i for i, k in enumerate(NAMES) if cs['blocks'][k] is not None)
    prints = [hx(fp(cs['blocks'][k]) if cs['blocks'][k] is not None else None) for k in NAMES]
    w = [cs['p'], str(ecode(cs['engine'])), str(int(cs['resume'] is not None)), hx(cs['resume']), str(present), *prints,
         *bind_fields(cs['binding0'])]
    if cs['p'] == 'R':
        w += [*bind_fields(cs['binding1']), str(cs['compact']), str(cs['rec']), hx(cs['thread'])]
    return ' '.join(w)


def build(backend, tag, root=None, flags=()):
    root = root or ROOT
    out = WORK / tag
    out.mkdir(exist_ok=True)
    sol = g.compile_pruv('rs', str(root), str(out), backend, list(flags))
    if sol['rc']:
        return None, sol['errors'] or sol['stderr']
    extra = []
    if sol['ll']:
        extra, err = g.build_llvm_objects(sol['ll'], 'sentctx', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs'])
                       .replace('@HAND@', str(HERE / 'hand/sentctx.rs')))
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
    assert not any('BADPRINT' in e for e in expect)
    (WORK / 'cases.txt').write_text('\n'.join(harness_line(cs) for cs in cases) + '\n')
    stat = {}
    for cs, e in zip(cases, expect):
        if cs['p'] == 'P':
            v = int(e)
            key = f"P skipped={v >> 6} send={'all' if v & 7 == sum(1 << i for i, k in enumerate(NAMES) if cs['blocks'][k] is not None) else 'part'}"
        else:
            key = f'R {e[0]}'
        stat[key] = stat.get(key, 0) + 1
    print(f'judged: {len(cases)} cases {dict(sorted(stat.items()))}')
    return cases, expect


def compare(exe, cases, expect, lanes=('hand', 'pruv')):
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=600)
    if p.returncode:
        return None, p.stderr[-500:]
    got = p.stdout.split('\n')[:-1]
    assert len(got) == len(cases), (len(got), len(cases))
    diffs = []
    for cs, want, line in zip(cases, expect, got):
        h, s = line.split('\t')
        for lane, v in (('hand', h), ('pruv', s)):
            if lane in lanes and v != want:
                diffs.append((lane, cs, want, v))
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
        print(f'rs/{backend}: {len(cases)} cases, {len(diffs)} unexplained differences (no known differences)')
        for d in diffs[:10]:
            print('  DIFF', d[0], 'want', d[2], 'got', d[3], json.dumps(d[1], ensure_ascii=False)[:1500])
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (string edits of root.pruv)
MUTANTS = [
    ('codex_off', '  return engine == engine_claude() || engine == engine_codex();', '  return engine == engine_claude();'),
    ('resume_empty_ok', 'has_resume && len(resume) > 0 && has_binding', 'has_resume && has_binding'),
    ('bound_ignored', '&& string_eq(bound_thread, resume) && !fork', '&& !fork'),
    ('fork_ignored', ' && !fork && !rewind;', ' && !rewind;'),
    ('rewind_ignored', ' && !fork && !rewind;', ' && !fork;'),
    ('stored_has_ignored', 'if reusable && (stored_has & bit) != 0 && string_eq', 'if reusable && string_eq'),
    ('print_ignored', ' && string_eq(vec_get::<String>(stored, b), vec_get::<String>(prints, b)) {', ' {'),
    ('pending_unlisted', '      if listed {\n        pending = pending | bit;', '      if true {\n        pending = pending | bit;'),
    ('skip_flag_off', '        skipped = 1;', '        skipped = 0;'),
    ('pack_swap', 'return send | pending << 3 | skipped << 6;', 'return pending | send << 3 | skipped << 6;'),
    ('blocks_two', '  while b < 3\n    invariant 0 <= b && b <= 3\n    invariant 0 <= send',
     '  while b < 2\n    invariant 0 <= b && b <= 3\n    invariant 0 <= send'),
    ('applies_compacted', 'return has_pending && !compacted && has_binding', 'return has_pending && has_binding'),
    ('applies_thread', ' && has_bound && string_eq(bound_thread, thread);', ' && has_bound;'),
    ('applies_pending', 'return has_pending && !compacted', 'return !compacted'),
    ('kept_same_off', '  let same: bool = has_resume && string_eq(resume, thread);', '  let same: bool = false;'),
    ('kept_has_resume', '  let same: bool = has_resume && string_eq(resume, thread);', '  let same: bool = string_eq(resume, thread);'),
    ('kept_sent_off', '(same || (sent & bit) != 0)', '(same)'),
    ('kept_pending_off', 'if (pending & bit) != 0 && (same', 'if (same'),
    ('compact_never', '  return has_sent_context;', '  return false;'),
]


def run_mutants(cases, expect):
    mdir = WORK / 'mutants'
    mdir.mkdir(exist_ok=True)
    src = ROOT.read_text()

    def one(m):
        name, old, new = m
        assert src.count(old) == 1, name
        d = mdir / name
        d.mkdir(exist_ok=True)
        (d / 'root.pruv').write_text(src.replace(old, new))
        exe, err = build('rust', f'mut_{name}', d / 'root.pruv')
        if err:
            code = err[0].get('code') if isinstance(err, list) and err and isinstance(err[0], dict) else None
            status = f'rejected ({code})' if code else f'BROKEN ({str(err)[:80]})'
            if code == 'verify_unknown':
                # an unknown is not a refutation: run the unverified build on the cases as well
                exe2, err2 = build('rust', f'mut_{name}_nv', d / 'root.pruv', ['--no-verify'])
                diffs, rerr = (None, err2) if err2 else compare(exe2, cases, expect, lanes=('pruv',))
                status += '; unverified build ' + ('failed' if rerr else f'detected ({len(diffs)} cases)' if diffs else 'SURVIVED')
        else:
            diffs, rerr = compare(exe, cases, expect, lanes=('pruv',))
            status = 'detected (runner failed)' if rerr else f'detected ({len(diffs)} cases)' if diffs else 'SURVIVED'
        print(f'mutant {name}: {status}', flush=True)
        return {'mutant': name, 'status': status}
    # mutants verify in parallel (one compiler process each); each has its own folder
    from concurrent.futures import ThreadPoolExecutor
    with ThreadPoolExecutor(6) as ex:
        results = list(ex.map(one, MUTANTS))
    (WORK / 'mutants.json').write_text(json.dumps(results, indent=1))
    return any(r['status'].endswith('SURVIVED') or r['status'].startswith('BROKEN') for r in results)


# ---------------------------------------------------------------- structure (fn names, order, loop / branch spots)
def run_structure():
    hand = (HERE / 'hand/sentctx.rs').read_text()
    root = ROOT.read_text()
    hf = re.findall(r'^(?:pub )?fn (\w+)', hand, re.M)
    rf = re.findall(r'^(?:pub )?fn (\w+)', root, re.M)
    diffs = 0 if hf == rf else 1
    print(f'fns hand {hf}\nfns root {rf}\nfn diff {diffs}')

    def body(src, name):
        i = src.index(f'fn {name}(')
        nxt = [x for x in (src.find('\nfn ', i + 1), src.find('\npub fn ', i + 1)) if x > 0]
        return src[i:min(nxt) if nxt else len(src)]
    for f in hf:
        hb, rb = body(hand, f), body(root, f)
        hb = hb[hb.index('{'):]
        # the Pruv body without its contracts (requires / ensures / invariant / decreases / assert lines)
        rb = '\n'.join(x for x in rb[rb.index('\n{'):].split('\n')
                       if not re.match(r'\s*(requires|ensures|invariant|decreases|assert)\b', x))
        h = (hb.count('while '), hb.count('if '), hb.count('=='), hb.count('|='))
        r = (rb.count('while '), rb.count('if '), rb.count('==') + rb.count('string_eq('), len(re.findall(r'(\w+) = \1 \|', rb)))
        print(f'  {f}: hand loops/ifs/eqs/or-assigns {h}, root {r}')
        diffs += h != r
    print(f'structure diff vs hand: {diffs}')
    return bool(diffs)


# ---------------------------------------------------------------- perf (smoke, loaded)
def run_perf():
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); continue
        p = subprocess.run([str(exe), 'perf', str(args.rounds), str(args.calls)], capture_output=True, text=True, timeout=1800)
        if p.returncode:
            print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); continue
        rows = {j['lane']: j for j in map(json.loads, p.stdout.splitlines())}
        print(f'\nrs/{backend} perf, smoke, loaded (median ns over {args.rounds} rounds; ratio = Pruv / hand; allocs per round)')
        for lane, j in rows.items():
            if lane.endswith('_pruv'):
                h = rows[lane[:-5] + '_hand']
                print(f"  {lane[:-5]:<8} n={j['n']:<8} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']}"
                      f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}")


failed = False
if args.only == 'structure':
    sys.exit(1 if run_structure() else 0)
g, run = c.configure(WORK)
if args.only in (None, 'cases', 'mutants'):
    cases, expect = judged_cases()
    if args.only in (None, 'cases'):
        failed |= run_cases(cases, expect)
    if args.only in (None, 'mutants'):
        failed |= run_mutants(cases, expect)
if args.only is None:
    failed |= run_structure()
if args.only in (None, 'perf'):
    run_perf()
sys.exit(1 if failed else 0)
