"""LMAP-EN / LMAP-AAV runner: generated cases (fixed + boundaries + random) judged by Node on the Lair source lines, hand
Rust and Pruv compared on rs/rust and rs/llvm; mutants of root.pruv; the structure check against hand; smoke perf cells.
usage: run.py [--only cases|mutants|structure|perf] [--seed N] [--random N] [--rounds N] [--calls N] [--lair-copy DIR]"""
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, json, os, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path(os.environ.get('LAIR_REPO', Path.home() / 'Projects/lair'))
LAIR_COMMIT = 'dc75b4738'
# Judged names in src/backend/sent-context.ts: SentContext, ContextBlock, ContextBlocks, contextFingerprint,
# ContextPick, pickContextBlocks, withoutSentContext, SentContexts.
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

# The judged lines, by number and the sha256 of the lines joined by '\n': the `createHash` import, then
# SentContext .. SentContexts.
RANGES = [
    (SRC, 3, 3, '9d196a1875159c508cfac6bfb2060ff64a56d5d38cb28623767e3b75870fba67'),
    (SRC, 6, 106, '03637af98e26561296f822821fcfaedb29829bb12ee1dfc236c99e5b66fce518'),
]
# not Lair text: stand-ins for the two types of the type import, which is not copied
EXTRA = 'type EngineThread = any;\ntype Session = any;'


def source_text(path):
    if args.lair_copy:
        return (Path(args.lair_copy) / path).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{path}'], capture_output=True, text=True,
                          check=True).stdout


def lair_copy():
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    parts = []
    for path, first, last, want in RANGES:
        part = '\n'.join(source_text(path).split('\n')[first - 1:last])
        assert hashlib.sha256(part.encode()).hexdigest() == want, (path, first, last)
        parts.append(part)
    parts.insert(1, EXTRA)
    (dst / 'sent.ts').write_text('\n'.join(parts) + '\n')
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


def fixed():
    """inputs the random generators rarely make (GAPS LMAPWXWY-T1)"""
    F = []

    def both(engine, resume, b0, blocks, b1, thread, compact=0, rec=0):
        F.append({'p': 'P', 'engine': engine, 'resume': resume, 'binding0': b0, 'blocks': blocks})
        F.append({'p': 'R', 'engine': engine, 'resume': resume, 'binding0': b0, 'blocks': blocks, 'binding1': b1,
                  'compact': compact, 'rec': rec, 'thread': thread})

    # each of U+0000-U+001F in the resume id, the thread ids, the stored prints and the block text
    for n in range(32):
        ch = chr(n)
        for resume in ('th' + ch, ch):
            sc = {'memory': fp(ch), 'rules': 'p' + ch}
            b = {'threadId': resume, 'sentContext': sc}
            blocks = {'memory': ch, 'rules': 'r' + ch, 'output': None}
            both('claude', resume, b, blocks, b, resume)
            both('codex', resume, b, blocks, b, resume + ch)
            both('claude', resume, {'threadId': resume + ch, 'sentContext': sc}, blocks, b, resume)
        same = {'memory': fp('M'), 'rules': fp('R') + ch}
        both('claude', 't', {'threadId': 't', 'sentContext': same}, {'memory': 'M', 'rules': 'R', 'output': None},
             {'threadId': 't'}, 't')
    # every engine id and two near misses, with no / one / all blocks, with and without `rewind: {}`
    full = {'memory': fp('M'), 'rules': fp('R'), 'output': fp('O')}
    none = {'memory': None, 'rules': None, 'output': None}
    one = {'memory': None, 'rules': 'R', 'output': None}
    every = {'memory': 'M', 'rules': 'R', 'output': 'O'}
    for engine in ('codex', 'claude', 'agy', 'grok', 'opencode', 'kiro', 'qwen', 'gemini', 'copilot', 'cursor', '',
                   'Claude'):
        for blocks in (none, one, every):
            for extra in ({}, {'rewind': {}}):
                b = {'threadId': 'th-1', 'sentContext': full, **extra}
                both(engine, 'th-1', b, blocks, b, 'th-1')
    # an empty resume; a binding with no threadId, `sentContext: {}`, no `sentContext`; compact and rec against a
    # result thread equal and unequal to the resume
    for resume in ('', 'th-1'):
        for b in (None, {}, {'sentContext': full}, {'sentContext': {}}, {'threadId': resume},
                  {'threadId': resume, 'sentContext': {}}, {'threadId': resume, 'sentContext': full},
                  {'threadId': resume, 'rewind': {}}):
            for compact in (0, 1, 2):
                for rec in (0, 1):
                    for thread in (resume, 'th-9'):
                        b1 = b if b is None or 'threadId' not in b else {**b, 'threadId': thread}
                        both('claude', resume, b, every, b1, thread, compact, rec)
    return F


def gen_cases():
    r = random.Random(args.seed)
    return fixed() + edges() + [gen(r, 'P') for _ in range(args.random)] + [gen(r, 'R') for _ in range(args.random)]


# ---------------------------------------------------------------- harness lines
def hx(s):
    return 'x' + s.encode('utf-8').hex()


def opt(s):
    return '-' if s is None else hx(s)


def bind_fields(b):
    """has thread fork rewind has_sent sent0 sent1 sent2"""
    if b is None:
        return ['0', '-', '0', '0', '0', '-', '-', '-']
    sc = b.get('sentContext')
    return (['1', opt(b.get('threadId')), str(int(bool(b.get('fork')))), str(int(b.get('rewind') is not None)),
             str(int(sc is not None))] + [opt(sc.get(k) if sc else None) for k in NAMES])


def harness_line(cs):
    prints = [opt(fp(cs['blocks'][k]) if cs['blocks'][k] is not None else None) for k in NAMES]
    w = [cs['p'], hx(cs['engine']), opt(cs['resume']), *prints, *bind_fields(cs['binding0'])]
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
    print(f'judged: {len(cases)} cases ({len(fixed())} fixed) {dict(sorted(stat.items()))}')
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
    ('codex_off', 'Engine::Codex => { return true; }', 'Engine::Codex => { return false; }'),
    ('grok_on', '        _ => { return false; }', '        Engine::Grok => { return true; }\n        _ => { return false; }'),
    ('resume_empty_ok', 'let free: bool = len(r) > 0 && string_eq', 'let free: bool = string_eq'),
    ('bound_ignored', ' && string_eq(t, r) && !b.fork', ' && !b.fork'),
    ('fork_ignored', ' && !b.fork && !b.rewind;', ' && !b.rewind;'),
    ('rewind_ignored', ' && !b.fork && !b.rewind;', ' && !b.fork;'),
    ('stored_none_matches', '  match stored {\n    None => { return false; }', '  match stored {\n    None => { return true; }'),
    ('sent_none_skips', '      match b.sent {\n        None => { return false; }\n        Some(s) => {\n          match block {',
     '      match b.sent {\n        None => { return true; }\n        Some(s) => {\n          match block {'),
    ('print_ignored', 'Some(p) => { return string_eq(s, p); }', 'Some(p) => { return true; }'),
    ('pending_unlisted', '      if listed {\n        return Some', '      if true {\n        return Some'),
    ('skip_flag_off', 'skipped: skip_memory || skip_rules || skip_output', 'skipped: false'),
    # the old packed-result swap: send and pending have different types now, so two send fields change places
    ('send_swap', '    memory: has_text(prints, Block::Memory) && !skip_memory,\n    rules: has_text(prints, Block::Rules) && !skip_rules,',
     '    memory: has_text(prints, Block::Rules) && !skip_rules,\n    rules: has_text(prints, Block::Memory) && !skip_memory,'),
    ('block_dropped', '    output: has_text(prints, Block::Output) && !skip_output,', '    output: false,'),
    ('applies_compacted', 'if w.compacted || !string_eq(t, thread) {', 'if !string_eq(t, thread) {'),
    ('applies_thread', 'if w.compacted || !string_eq(t, thread) {', 'if w.compacted {'),
    ('applies_pending', '  match waiting {\n    None => { return None; }',
     '  match waiting {\n    None => { return Some(Prints { memory: None, rules: None, output: None }); }'),
    ('kept_same_off', 'kept_prints(w.pick, resumed(w.resume, thread))', 'kept_prints(w.pick, false)'),
    ('kept_has_resume', 'ensures !is_some(resume) ==> !result\n{\n  match resume {\n    None => { return false; }',
     'ensures !is_some(resume) ==> !result\n{\n  match resume {\n    None => { return true; }'),
    ('kept_sent_off', 'if same || sent {', 'if same {'),
    ('kept_pending_off', 'memory: kept_print(same, pick.send.memory, pick.pending.memory),',
     'memory: kept_print(true, pick.send.memory, pick.pending.memory),'),
    ('compact_never', 'Some(s) => { return true; }', 'Some(s) => { return false; }'),
    ('compact_no_binding', 'ensures !is_some(binding) ==> !result\n{\n  match binding {\n    None => { return false; }',
     'ensures !is_some(binding) ==> !result\n{\n  match binding {\n    None => { return true; }'),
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
            if code in ('verify_unknown', 'verify_resource_limit', 'verify_timeout'):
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


# ---------------------------------------------------------------- structure (types, fns, per-fn branch spots)
def types_of(src):
    """[(kind, name, variants or field names)] in order"""
    out = []
    src = re.sub(r'//.*', '', src)
    for kind, name, body in re.findall(r'^(?:pub )?(struct|enum) (\w+) \{(.*?)\}', src, re.M | re.S):
        items = [x.strip() for x in body.split(',') if x.strip()]
        names = [re.sub(r'^pub ', '', x).split(':')[0].strip() + ':' + x.split(':', 1)[1].strip() if ':' in x else x
                 for x in items]
        out.append((kind, name, names))
    return out


def fn_body(src, name):
    """the body of a top-level fn, without comments, Pruv contracts and assert lines"""
    text = re.search(r'^(?:pub )?fn ' + name + r'\b.*?^}', src, re.M | re.S).group(0)
    text = re.sub(r'//.*', '', text)
    contract = re.search(r'^\{$', text, re.M)
    body = text[contract.start():] if contract else text[text.index('{'):]
    return '\n'.join(x for x in body.split('\n') if not x.strip().startswith('assert '))


def run_structure():
    hand = (HERE / 'hand/sentctx.rs').read_text()
    root = ROOT.read_text()
    ht, rt = types_of(hand), types_of(root)
    hf = re.findall(r'^(?:pub )?fn (\w+)', hand, re.M)
    rf = re.findall(r'^(?:pub )?fn (\w+)', root, re.M)
    diffs = (ht != rt) + (hf != rf)
    print(f'types ({len(ht)} / {len(rt)}) {[t[1] for t in ht]} equal {ht == rt}\nfns hand {hf}\nfns root {rf}')

    def shape(body):
        """loops, ifs, matches, text comparisons, calls of this file's fns in order"""
        return (len(re.findall(r'\b(?:while|for) ', body)), len(re.findall(r'\bif ', body)),
                len(re.findall(r'\bmatch ', body)),
                len(re.findall(r'(?<![=!<>])[!=]= |\bstring_eq\(', body)),
                [x for x in re.findall(r'\b(\w+)\(', body) if x in hf])
    for f in hf:
        h, r = shape(fn_body(hand, f)), shape(fn_body(root, f))
        # a fn's own name is not part of its body shape
        h, r = (*h[:4], [x for x in h[4] if x != f]), (*r[:4], [x for x in r[4] if x != f])
        print(f'  {f}: loops/ifs/matches/eqs {h[:4]} / {r[:4]}, calls {h[4]}{"" if h == r else f"  DIFF root calls {r[4]}"}')
        diffs += h != r
    print(f'structure diff vs hand: {diffs} (over {len(ht)} types and {len(hf)} fns)')
    return bool(diffs)


# ---------------------------------------------------------------- perf (smoke)
def memory(exe, lane):
    """allocations and peak heap of one lane run, and the max RSS (KB) of that process"""
    p = subprocess.Popen([str(exe), 'mem', str(args.calls), lane], stdout=subprocess.PIPE, text=True)
    out = p.stdout.read()
    _, status, usage = os.wait4(p.pid, 0)
    p.returncode = os.waitstatus_to_exitcode(status)
    assert p.returncode == 0, (lane, p.returncode)
    rss = usage.ru_maxrss // 1024 if sys.platform == 'darwin' else usage.ru_maxrss
    return {**json.loads(out), 'rss_kb': rss}


def run_perf():
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); continue
        p = subprocess.run([str(exe), 'perf', str(args.rounds), str(args.calls)], capture_output=True, text=True, timeout=1800)
        if p.returncode:
            print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); continue
        rows = {j['lane']: j for j in map(json.loads, p.stdout.splitlines())}
        print(f'\nrs/{backend} perf, smoke (median ns over {args.rounds} rounds; ratio = Pruv / hand; Pruv/hand allocs, '
              f'peak heap bytes, max RSS KB)')
        for lane, j in rows.items():
            if lane.endswith('_pruv'):
                name = lane[:-5]
                h = rows[name + '_hand']
                mp, mh = memory(exe, lane), memory(exe, name + '_hand')
                print(f"  {name:<7} n={j['n']:<8} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {mp['allocs']}/{mh['allocs']} "
                      f"heap {mp['peak_heap']}/{mh['peak_heap']} rss {mp['rss_kb']}/{mh['rss_kb']}"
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
