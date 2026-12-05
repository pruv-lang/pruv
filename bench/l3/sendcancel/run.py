"""LMAP-FJ runner: generated cases (boundaries + random) judged by Node on the Lair source at d4ba65e3
(src/backend/send-cancel.ts l14-436 with a stub for the imports and the host answers), hand Rust and Pruv compared on
rs/rust and rs/llvm (withdrawStopped, planEngineRewind, markSteerCut, markSteerCancelled, sendCancelWay, titleOf,
pruneDeliveryQueue + markDeliveryCanceled, stillTarget, cancelSent / completeSendCancel on the turn way, afterSendCancel,
adoptCancel through the host halves of harness.rs); mutants of root.pruv; a structure check; perf smoke cells against
hand (prune_queue 100,000 ids / 1,000 canceled (L); previous_index 1,000 sessions x 200 turns (M); title_of 1 MiB (L);
since_cut 100,000 rows (L)).
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--cells M,L] [--lair-copy DIR]
          [--no-verify] [--mutants a:b]"""
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, itertools, json, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path('/Users/spica4345/Projects/lair')
LAIR_COMMIT = 'd4ba65e3'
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
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/sendcancel.rs'

# The judged lines at LAIR_COMMIT per file: (line count, [(first line, last line, sha256 prefix of the lines joined by
# '\n' plus a final '\n', the first line's start)]). Each range is asserted by number, text and hash.
SOURCES = {
    'src/backend/send-cancel.ts': (437, [
        (14, 436, '29be9dba8f399813', '/** 보내기 전 중지 요청을 거두는'),
    ]),
}

# The imports (l1-13) are not copied: this stub (not Lair lines) gives the types, WireError / wire (a key holder),
# copiedTurn / threadSlot / sameSendCancelTarget as written in src/logic at d4ba65e3, a sendCancelTarget answering
# `G.__now`, planWithdraw / mergeIntoDraft answering by `G.__ok` (planWithdraw clones the session, drops the turn and
# marks pendingAttachments / relocations 'N'; its `cleared` per `G.__cleared`), no usage row, RUNNING as in
# src/logic, and quiet logLine / message / wireReason. harness.rs reproduces the same host answers.
STUB = r'''type Attachment = any; type EngineId = any; type EngineThread = any; type Session = any; type Steer = any;
type Turn = any; type SteerCut = any; type WireText = any; type LastCanceled = any; type SendCancelTarget = any;
type WithdrawDeps = any;
const G = globalThis as any;
class WireError extends Error { key: string; constructor(w: any, text: string) { super(text); this.key = w.key; } }
const wire = (key: string, ..._a: unknown[]) => ({ key });
const wireReason = (_e: unknown) => undefined;
const RUNNING = new Set(['running', 'waiting-approval', 'stopping']);
const message = (e: unknown) => String(e);
const logLine = (..._a: unknown[]) => {};
const copiedTurn = (t: any) => Boolean(t.copiedFrom || t.imported);
const threadSlot = (e: string, a?: string) => (a ? `${e}:${a}` : e);
const sameSendCancelTarget = (a: any, b: any) => Boolean(a && b && a.turnId === b.turnId && (a.steerId ?? '') === (b.steerId ?? ''));
const sendCancelTarget = (_s: unknown) => G.__now;
const usageRowOf = (_t: unknown) => undefined;
const addUsageRow = (..._a: unknown[]) => {};
const planWithdraw = (live: any, turn: any, _d: string, _x?: unknown) => {
  if (!G.__ok) return undefined;
  const next = structuredClone(live);
  next.turns = next.turns.filter((x: any) => x.id !== turn.id);
  next.pendingAttachments = 'N';
  next.relocations = 'N';
  return { next, text: 'x', cleared: [[], ['c'], undefined][G.__cleared ?? 0] };
};
const mergeIntoDraft = (_t: string[], _a: unknown, pending: unknown, _d: string) => (G.__ok ? { text: 'm', pending } : undefined);
'''
TAIL = '''export { titleOf, planSentCancel, markDeliveryCanceled, pruneDeliveryQueue, stillTarget, adoptCancel };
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


TITLES = ['', ' ', '\n', 'a', ' a ', '\n\n  x  \n y', '\t　장면 ', ' a', '﻿b', '​z', 'x' * 80,
          'x' * 81, 'x' * 79 + '😀', 'x' * 78 + '😀', 'x' * 79 + '😀z', '가' * 100, '😀' * 50, '      q',
          '᠎', '\u0085q', 'a\r\nb', '\r', '  \n 　 끝 ', 'é' * 90, 'á' * 45, '\n' * 5 + 'z' * 200]
TOKS = ['U', '~', 'a', 'b', 'zz']


def gen_cases():
    r = random.Random(args.seed)
    cases = []
    b = lambda: str(r.randrange(2))

    # withdrawStopped: every guard alone, every receipt state, the answers
    for v in itertools.product(range(2), repeat=7):
        cases.append(' '.join(['W', *map(str, v), '0', '1', '1', '1', '1', '1', '0']))
    for st in range(6):
        cases.append(f'W 1 0 0 1 0 1 0 2 0 {st} 1 1 1 1 1 0')
    for ok, saved, att, cl, host, temp in itertools.product(range(2), range(2), range(3), range(3), range(2), range(2)):
        cases.append(f'W 1 0 0 1 0 1 0 0 {ok} {saved} {att} {cl} {host} {temp}')
    for _ in range(args.random):
        n = r.randrange(3)
        cases.append(' '.join(['W', '1', str(int(r.random() < .1)), str(int(r.random() < .1)), str(int(r.random() < .9)),
                               str(int(r.random() < .1)), str(int(r.random() < .9)), str(int(r.random() < .1)), str(n)]
                              + [str(r.randrange(6)) for _ in range(n)] + [b(), b(), str(r.randrange(3)), str(r.randrange(3)), b(), b()]))

    # planEngineRewind: random sessions over the engines, accounts, copies, cuts and capabilities
    def R(n=None):
        n = r.randrange(5) if n is None else n
        rows = []
        for _ in range(n):
            rows += [r.choice(['U', 'c', 'c', 'l', 'g']), r.choice(['U', '~', 'a', 'b']), str(r.choice([0, 0, 0, 1, 2])),
                     str(int(r.random() < .8)), b()]
        idx = r.randrange(-1, n) if n else -1
        cut = r.choice(['U', 'N', 'C'])
        cases.append(' '.join(['R', str(int(r.random() < .1)), r.choice(['c', 'l', 'g', 'x']), str(n), *rows, str(idx),
                               r.choice(['U', 'c', 'l', 'g']), r.choice(['U', '~', 'a']), str(int(r.random() < .9)), b(), b(),
                               str(r.choice([0, 1, 2, 2, 2])), str(int(r.random() < .3)), b(), b(), str(r.randrange(3)), cut,
                               r.choice(['U', '~', 'm1']), str(r.randrange(3))]))
    for _ in range(args.random * 2):
        R()
    for n in (0, 1, 6):
        for _ in range(50):
            R(n)

    # markSteerCut: messageId, execution, capability, reply length around 20,000 UTF-16 units
    for msg, exec_, cap in itertools.product(['U', '~', 'm'], range(2), range(3)):
        for rep in ['0:-', '20000:' + fx('a'), '20001:' + fx('a'), '10000:' + fx('😀'), '9999:' + fx('😀') ,
                    '10001:' + fx('😀'), '6667:' + fx('가가가'), '6666:' + fx('가가가'), '20000:' + fx('é')]:
            cases.append(f'M {msg} {exec_} {cap} {rep}')

    # markSteerCancelled
    for _ in range(args.random):
        n = r.randrange(-1, 4)
        rows = [x for _ in range(max(n, 0)) for x in (r.choice(['a', 'b', 'c']), b(), str(r.randrange(3)), b())]
        cases.append(' '.join(['X', str(n), *rows, r.choice(['a', 'b', 'z', '~'])]))

    # sendCancelWay
    for _ in range(args.random * 2):
        n = r.randrange(-1, 4)
        rows = [x for _ in range(max(n, 0)) for x in (r.choice(['a', 'b', 'c']), str(int(r.random() < .2)), str(r.randrange(3)),
                                                   str(r.randrange(4)))]
        q = r.randrange(-1, 4)
        qs = [x for _ in range(max(q, 0)) for x in (r.choice(['a', 'b', 'c', 'q']), str(int(r.random() < .4)))]
        cases.append(' '.join(['Y', r.choice(['U', '~', 'a', 'b', 'c', 'q']), str(n), *rows, str(q), *qs, str(r.randrange(3)), b()]))

    # titleOf
    for t in TITLES:
        cases.append(f'T {fx(t)}')
    pieces = [' ', '\n', '\t', 'a', '가', '😀', '　', ' ', '﻿', ' ', 'é', '\r', '​', '᠎']
    for _ in range(args.random):
        t = ''.join(r.choice(pieces) for _ in range(r.randint(0, 6))) + ''.join(r.choice(pieces[3:7]) for _ in range(r.choice([0, 5, 78, 79, 80, 81, 90])))
        cases.append(f'T {fx(t)}')

    # pruneDeliveryQueue + markDeliveryCanceled
    ids = ['d0', 'd1', 'd2', 'd3']
    for _ in range(args.random * 2):
        nq = r.randrange(-1, 4)
        items = []
        for k in range(max(nq, 0)):
            c = r.randrange(-1, 4)
            items += [f'q{k}', str(c)] + [r.choice(ids) for _ in range(max(c, 0))]
        nd = r.randrange(-1, 4)
        nc = r.randrange(0, 4)
        cases.append(' '.join(['Q', str(nq), *items, str(nd), *[r.choice(ids) for _ in range(max(nd, 0))], str(nc),
                               *[r.choice(ids + ['zz']) for _ in range(nc)]]))

    # stillTarget
    for _ in range(args.random * 2):
        ln = r.randrange(-1, 3)
        q = r.randrange(-1, 3)
        cases.append(' '.join(['S', b(), r.choice(['a', 'b']), r.choice(['U', '~', 'x', 'y']), str(ln),
                               *[r.choice(['x', 'y', '~']) for _ in range(max(ln, 0))], str(q),
                               *[x for _ in range(max(q, 0)) for x in (r.choice(['x', 'y', '~']), str(int(r.random() < .3)))],
                               r.choice(['a', 'b']), r.choice(['U', '~', 'x', 'y'])]))

    # cancelSent / completeSendCancel on the turn way
    texts = ['', ' ', '\n', 'hello', '  둘째 줄\n', 'x' * 90]
    def C(g=None):
        v = g or [str(int(r.random() < p)) for p in (.95, .05, .05, .95, .95, .9, .9, .85, .6, .15)]
        ns = r.randrange(3)
        np_ = r.randrange(-1, 3)
        nd = r.randrange(-1, 4)
        nq = r.randrange(-1, 3)
        queue = []
        for _ in range(max(nq, 0)):
            c = r.randrange(-1, 3)
            queue += [str(c)] + [r.choice(['d0', 'd1', 'd2', 'zz']) for _ in range(max(c, 0))]
        cases.append(' '.join(['C', *v, str(r.choice([0, 0, 0, 1, 2, 3])), str(r.choice([0, 0, 5, 1, 2, 3, 4])),
                               str(int(r.random() < .05)), b(), r.choice(['U', '~', 'p', 't']), fx(r.choice(texts)), str(ns),
                               *[x for _ in range(ns) for x in (str(int(r.random() < .3)), fx(r.choice(texts)))],
                               str(r.randrange(3)), str(r.randrange(3)), str(r.randrange(3)), str(np_),
                               *[x for _ in range(max(np_, 0)) for x in (b(), b())], str(nd),
                               *[x for _ in range(max(nd, 0)) for x in (b(), b())], str(nq), *queue,
                               str(r.randrange(3)), b(), str(r.randrange(3))]))
    for _ in range(args.random * 2):
        C()
    for v in itertools.product(range(2), repeat=10):
        C([str(x) for x in v])

    for f, cl in itertools.product(range(2), range(2)):
        cases.append(f'A {f} {cl}')
    for lb in range(0, 256, 5):
        for nb in range(0, 256, 7):
            cases.append(f'K {lb} {nb}')

    # planSentCancel, the steer ways (queued from the turn or the queue, cut, unconfirmed; the turn way only as 'turn')
    def steer_case():
        sid = r.choice(['U', 'a', 'a', 'b', 'b', 'z'])
        w = ['P', sid]
        ns = r.randrange(5)
        w.append(str(ns))
        for _ in range(ns):
            w += [r.choice('abc'), str(int(r.random() < 0.1)), str(r.randrange(3)), str(r.choice([0, 0, *range(1, 9)])), r.choice(['U', '~', 'm'])]
        nq = r.randrange(-1, 4)
        w.append(str(nq))
        for _ in range(max(nq, 0)):
            c = r.randrange(-1, 3)
            w += [r.choice('abcq'), str(c), *[r.choice(['d0', 'd1', 'd2', 'x']) for _ in range(c)]]
        for _ in range(3):  # activity, approvals, questions
            n = r.randrange(-1, 4)
            w.append(str(n))
            if len(w) and _ == 0:
                for _a in range(max(n, 0)):
                    w += [b(), str(r.randrange(10))]
            else:
                w += [str(r.randrange(10)) for _a in range(max(n, 0))]
        nd = r.randrange(-1, 4)
        w.append(str(nd))
        for _ in range(max(nd, 0)):
            w += [b(), str(r.randrange(10))]
        w += [r.choice(['U', '~', 'p']), str(int(r.random() < 0.9)), str(r.randrange(3)), b()]
        return ' '.join(w)
    for _ in range(max(args.random, 1) * 4):
        cases.append(steer_case())
    return cases


OUT_LLVM = ('impl Bytes for sol::pruv_owned::PruvOwned<u8> { fn bytes(&self) -> &[u8] { self.as_slice() } }\n'
            'impl Codes for sol::pruv_owned::PruvOwned<i64> { fn codes(&self) -> &[i64] { self.as_slice() } }')
OUT_RUST = ''
GLUE_RUST = ('pub fn i(v: &[i64]) -> Vec<i64> { v.to_vec() }\n'
             'pub fn b(v: &[bool]) -> Vec<bool> { v.to_vec() }')
GLUE_LLVM = ('pub fn i(v: &[i64]) -> crate::sol::pruv_owned::PruvOwned<i64> { crate::sol::pruv_owned::PruvOwned::from_slice(v) }\n'
             'pub fn b(v: &[bool]) -> crate::sol::pruv_owned::PruvOwned<bool> { crate::sol::pruv_owned::PruvOwned::from_slice(v) }')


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
        extra, err = g.build_llvm_objects(sol['ll'], 'sendcancel', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs']).replace('@HAND@', str(HAND))
                       .replace('@OUTIMPL@', OUT_LLVM if sol['ll'] else OUT_RUST)
                       .replace('@SOLGLUE@', GLUE_LLVM if sol['ll'] else GLUE_RUST))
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
    ts = [x.split('\t')[0] for x in lines]
    expect = [x.split('\t')[1] for x in lines]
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
    ('steer_reply_cap', 'units_at_most(reply, 20000)', 'units_at_most(reply, 20001)'),
    ('title_81_units', 'if units + size > 80 {', 'if units + size > 81 {'),
    ('trim_2029', 'c2 == 168 || c2 == 169 || c2 == 175', 'c2 == 168 || c2 == 175'),
    ('time_tie_after', 'return len(a) >= len(b);', 'return len(a) > len(b);'),
    ('previous_any_account', '      if same(vec_get::<String>(accounts, k), account) {\n        return k;', '      if true {\n        return k;'),
    ('prune_empty_kept', '      if left == 0 {\n        out = vec_push::<i64>(move out, 0);', '      if left < 0 {\n        out = vec_push::<i64>(move out, 0);'),
    ('files_any_kind', 'if vec_get::<bool>(is_file, k) && vec_get::<i64>(since, k) == 1 {', 'if vec_get::<i64>(since, k) == 1 {'),
    ('delegations_any_time', 'if !has_from || at_least(vec_get::<String>(created, k), from) {', 'if true {'),
    ('cancel_unknown_late', '  if status == 1 {\n    return 6;\n  }\n  if storage_failed || pending {\n    return 2;\n  }',
     '  if storage_failed || pending {\n    return 2;\n  }\n  if status == 1 {\n    return 6;\n  }'),
    ('adopt_no_last', '"canceledUsage", "lastCanceled", "settingsProposals"', '"canceledUsage", "lastCanceledX", "settingsProposals"'),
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
