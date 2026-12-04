"""LMAP-I runner: generated cases (boundaries + random) judged by Node on the Lair sources at 657ef63e, hand Rust and
Pruv compared on rs/rust and rs/llvm; mutants of root.pruv; a small perf cell (M/L) against hand.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N]"""
import sys
sys.dont_write_bytecode = True
import argparse, importlib.util, json, math, random, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path('/Users/spica4345/Projects/lair')
LAIR_COMMIT = '657ef63e'
LAIR_FILES = ['src/web/session-history.ts', 'src/screen/capture.ts']
IMPORT_LINE = "import { navBase, navCursor, navEnd, onNavPush, seekTo, setSeekDriver } from '../renderer/session-history';"
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=3000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--sizes', default='10000,1000000', help='perf n for the M and L cells')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
FLAGS = ['--manifest', str(HERE / 'pruv.json')]
I64 = 2 ** 63
BIG = 2 ** 40

# Known differences (README.md): the case is judged by the spec judge instead of the TS output.
KNOWN = {'nonint_i': 'a finite lairNav.i that is not an i64 integer (Lair never writes one): TS seeks to it and then '
                     'restamps; the port reads no entry and restamps without a seek (KD-1)'}


# ---------------------------------------------------------------- Lair copy
def lair_copy():
    """The two pieces as of LAIR_COMMIT, read with git show. session-history.ts gets only its import line swapped for
    the judge's stubs of renderer/session-history; capture.ts is copied for the record (the judge transcribes it)."""
    dst = WORK / 'lair'
    for f in LAIR_FILES:
        p = subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{f}'], capture_output=True, text=True)
        if p.returncode:
            raise RuntimeError(p.stderr)
        text = p.stdout
        if f.endswith('session-history.ts'):
            assert text.count(IMPORT_LINE) == 1
            text = text.replace(IMPORT_LINE, 'const { navBase, navCursor, navEnd, onNavPush, seekTo, setSeekDriver } '
                                             '= globalThis.__lairNavStub;')
        (dst / f).parent.mkdir(parents=True, exist_ok=True)
        (dst / f).write_text(text)
    return dst


# ---------------------------------------------------------------- cases
STATE_KEYS = 11


def frame(port, gen, tags, flushing, queue, ts, now):
    return {'op': 'F', 'port': port, 'gen': gen, 'tags': tags, 'flushing': flushing, 'queue': queue, 'ts': ts, 'now': now}


def capture_boundaries():
    out = []
    base = [3, 0, 0, 0, 1000, 1, 500, 0, 0, 0, 0]
    def st(**kw):
        s = list(base)
        for k, v in kw.items():
            s[['credits', 'force', 'cfg', 'wait', 'lk', 'hin', 'lts', 'stv', 'ls', 'dd', 'dr'].index(k)] = v
        return s
    # slot gate: credits - tags around 0, port, gen 0
    for credits, tags in [(0, 0), (1, 0), (1, 1), (2, 1), (3, 2), (3, 3), (3, 4), (BIG, BIG), (BIG, BIG - 1)]:
        for port in (0, 1):
            for gen in (0, 1, 7):
                out.append((st(credits=credits), [frame(port, gen, tags, 0, 0, 600, 3000)]))
    # flushing and queue 2/3
    for flushing in (0, 1):
        for queue in (0, 2, 3, 9):
            out.append((st(), [frame(1, 1, 0, flushing, queue, 600, 3000)]))
    # ts order with and without input
    for hin in (0, 1):
        for ts in (-BIG, 499, 500, 501, BIG):
            out.append((st(hin=hin), [frame(1, 1, 0, 0, 0, ts, 3000)]))
    # key interval 2000 and starved window 5000 / 10000
    for lk in (0, 1000):
        for d in (0, 1, 1999, 2000, 2001, 9999, 10000, 10001):
            for stv, ago in [(0, 0), (1, 0), (1, 4999), (1, 5000), (1, 1)]:
                for force in (0, 1):
                    now = lk + d
                    ls = max(now - ago, 0)
                    out.append((st(lk=lk, stv=stv, ls=ls, force=force), [frame(1, 1, 0, 0, 0, 600, now)]))
    out.append((st(lk=BIG, ls=BIG, stv=1), [frame(1, 1, 0, 0, 0, 600, BIG)]))
    # chunks: every live/key/decoder with wait/config/credit boundaries
    for credits in (0, 1, 2):
        for wait in (0, 1):
            for cfg in (0, 1):
                for live in (0, 1):
                    for key in (0, 1):
                        for dec in (0, 1):
                            out.append((st(credits=credits, wait=wait, cfg=cfg),
                                        [{'op': 'E', 'live': live, 'key': key, 'decoder': dec}]))
    # door ops and post
    for prev, gen in [(0, 0), (1, 1), (1, 2), (2, 0)]:
        for credits in (-BIG, -1, 0, 1, BIG):
            for cfg in (0, 1):
                out.append((st(cfg=0, hin=1), [{'op': 'K', 'prev': prev, 'gen': gen, 'credits': credits, 'config': cfg}]))
    for n in (-BIG, -1, 0, 1, BIG):
        out.append((st(credits=0), [{'op': 'R', 'n': n}]))
    for wait in (0, 1):
        for force in (0, 1):
            for key in (0, 1):
                for sent in (0, 1):
                    out.append((st(wait=wait, force=force), [{'op': 'P', 'key': key, 'sent': sent}]))
    return out


def capture_random(r):
    credits = r.randint(0, 4)
    lk = r.choice([0, r.randint(0, 20000)])
    stv = r.random() < 0.4
    ls = r.randint(0, lk) if stv else r.choice([0, 123])
    hin = r.random() < 0.6
    lts = r.randint(-5, 50) * 1000
    state = [credits, int(r.random() < 0.3), int(r.random() < 0.3), int(r.random() < 0.3), lk, int(hin), lts, int(stv), ls,
             r.randint(0, 3), r.randint(0, 3)]
    now = max(lk, ls) + r.choice([0, r.randint(0, 12000)])
    ts = lts
    gen = r.randint(0, 2)
    ops = []
    for _ in range(r.randint(1, 14)):
        k = r.random()
        if k < 0.1:
            prev, gen = gen, r.choice([gen, gen + 1, 0])
            ops.append({'op': 'K', 'prev': prev, 'gen': gen, 'credits': r.randint(-2, 5), 'config': int(r.random() < 0.4)})
        elif k < 0.2:
            ops.append({'op': 'R', 'n': r.randint(-2, 4)})
        elif k < 0.6:
            now += r.choice([0, 16, 17, 1000, 1999, 2000, 4999, 5000, r.randint(0, 11000)])
            ts += r.choice([-1000, 0, 1, 16666, 16667, r.randint(-40000, 40000)])
            ops.append(frame(int(r.random() < 0.9), r.choice([gen, gen, gen, 0]), r.randint(0, 3), int(r.random() < 0.1),
                             r.choice([0, 0, 1, 2, 3]), ts, now))
        elif k < 0.85:
            ops.append({'op': 'E', 'live': int(r.random() < 0.85), 'key': int(r.random() < 0.3), 'decoder': int(r.random() < 0.8)})
        else:
            ops.append({'op': 'P', 'key': int(r.random() < 0.4), 'sent': int(r.random() < 0.7)})
    return state, ops


NAV_I = [{'t': 'num', 'v': x} for x in [0, 1, 2, 3, 5, 7, -1, 9007199254740991, -9007199254740991, 1.5, 2.5, 1e20, -1e20, 3.0]] + \
        [{'t': 'nan'}, {'t': 'inf', 'neg': False}, {'t': 'inf', 'neg': True}, {'t': 'neg0'}, {'t': 'str', 'v': '3'},
         {'t': 'null'}, {'t': 'bool', 'v': True}, {'t': 'absent'}]
NAV_EPOCH = [{'t': 'mine'}, {'t': 'str', 'v': 'nother'}, {'t': 'str', 'v': ''}, {'t': 'num', 'v': 1}, {'t': 'null'},
             {'t': 'absent'}]


def nav_states():
    """history.state shapes: not an object, lairNav falsy / not an object / partial / full."""
    outs = [{'t': 'null'}, {'t': 'undef'}, {'t': 'num', 'v': 5}, {'t': 'str', 'v': 's'}, {'t': 'obj', 'f': {}},
            {'t': 'arr'}]
    for ln in [{'t': 'null'}, {'t': 'num', 'v': 0}, {'t': 'num', 'v': 5}, {'t': 'str', 'v': ''}, {'t': 'str', 'v': 's'},
               {'t': 'bool', 'v': False}, {'t': 'arr'}, {'t': 'obj', 'f': {}}]:
        outs.append({'t': 'obj', 'f': {'lairNav': ln, 'other': {'t': 'num', 'v': 1}}})
    return outs


def nav_entry(epoch, i):
    return {'t': 'obj', 'f': {'lairNav': {'t': 'obj', 'f': {'epoch': epoch, 'i': i}}}}


def history_cases(r):
    out = []
    def pop(state, target_hint, from_, applied, after, base, end):
        out.append({'p': 'N', 'state': state, 'from': from_, 'applied': applied, 'cursor': after, 'base': base, 'end': end})
    for s in nav_states():
        pop(s, 0, 3, 0, 3, 0, 9)
    for e in NAV_EPOCH:
        for i in NAV_I:
            pop(nav_entry(e, i), 0, 3, 0, 3, 0, 9)
    # after seekTo: cursor == target or not, applied 0/1, target around from/base/end
    for t in range(0, 8):
        for from_ in (2, 4, 5):
            for applied in (0, 1, 2):
                for after in (t, t + 1, from_):
                    for base, end in [(0, 9), (t, 9), (t - 1, t + 1), (0, t), (3, 5)]:
                        pop(nav_entry({'t': 'mine'}, {'t': 'num', 'v': t}), t, from_, applied, after, base, end)
    for _ in range(args.random // 2):
        e = r.choice(NAV_EPOCH + [{'t': 'mine'}] * 4)
        i = r.choice(NAV_I + [{'t': 'num', 'v': r.randint(-3, 12)}] * 6)
        st = r.choice([nav_entry(e, i)] * 6 + nav_states())
        t = i['v'] if i['t'] == 'num' and i['v'] == int(i['v']) and abs(i['v']) < 100 else r.randint(0, 9)
        pop(st, t, r.randint(0, 9), r.choice([0, 0, 1]), r.choice([int(t), int(t), r.randint(0, 9)]), r.randint(-1, 5),
            r.randint(4, 11))
    for target, at in [(0, 0), (3, 3), (4, 3), (2, 3), (0, 9), (9, 0), (-BIG, BIG), (BIG, -BIG)]:
        out.append({'p': 'S', 'target': target, 'from': at})
    for _ in range(args.random // 10):
        out.append({'p': 'S', 'target': r.randint(-20, 20), 'from': r.randint(-20, 20)})
    return out


def gen_cases():
    r = random.Random(args.seed)
    cases = [{'p': 'C', 'state': s, 'ops': ops} for s, ops in capture_boundaries()]
    cases += [dict(zip(('state', 'ops'), capture_random(r)), p='C') for _ in range(args.random)]
    cases += history_cases(r)
    return cases


def i64_of(v):
    """The boundary decoding of lairNav.i: an i64 integer, or None (not a number, not finite, fractional, out of range)."""
    if v['t'] == 'neg0':
        return 0
    if v['t'] != 'num' or isinstance(v['v'], bool):
        return None
    x = v['v']
    if not math.isfinite(x) or x != int(x) or not (-I64 <= int(x) < I64):
        return None
    return int(x)


def truthy(v):
    return v['t'] in ('obj', 'arr') or (v['t'] == 'num' and v['v'] != 0) or (v['t'] == 'str' and v['v'] != '') or \
        (v['t'] == 'bool' and v['v'])


def nav_fields(state):
    """(has_nav, epoch_is_text, epoch id, i_is_finite, i) as the host boundary decodes history.state. Epoch ids:
    this document's epoch is 1 (mine), any other text 2."""
    if state['t'] != 'obj' or 'lairNav' not in state['f'] or not truthy(state['f']['lairNav']):
        return 0, 0, 0, 0, 0
    ln = state['f']['lairNav']
    f = ln['f'] if ln['t'] == 'obj' else {}
    e = f.get('epoch', {'t': 'absent'})
    etext = e['t'] in ('str', 'mine')
    eid = 1 if e['t'] == 'mine' else 2 if etext else 0
    i = i64_of(f.get('i', {'t': 'absent'}))
    return 1, int(etext), eid, int(i is not None), i or 0


def harness_line(cs):
    if cs['p'] == 'C':
        ops = []
        for o in cs['ops']:
            if o['op'] == 'K':
                ops += [0, o['prev'], o['gen'], o['credits'], o['config']]
            elif o['op'] == 'R':
                ops += [1, o['n']]
            elif o['op'] == 'F':
                ops += [2, o['port'], o['gen'], o['tags'], o['flushing'], o['queue'], o['ts'], o['now']]
            elif o['op'] == 'E':
                ops += [3, o['live'], o['key'], o['decoder']]
            else:
                ops += [4, o['key'], o['sent']]
        return 'C ' + ' '.join(map(str, cs['state'] + ops))
    if cs['p'] == 'N':
        nums = list(nav_fields(cs['state'])) + [1, cs['from'], cs['applied'], cs['cursor'], cs['base'], cs['end']]
        return 'N ' + ' '.join(map(str, nums))
    return f"S {cs['target']} {cs['from']}"


def known(cs):
    if cs['p'] != 'N' or cs['state']['t'] != 'obj':
        return None
    ln = cs['state']['f'].get('lairNav')
    if not ln or ln['t'] != 'obj':
        return None
    e, i = ln['f'].get('epoch'), ln['f'].get('i')
    if e and e['t'] == 'mine' and i and i['t'] == 'num' and math.isfinite(i['v']) and i64_of(i) is None:
        return 'nonint_i'
    return None


def spec_judge(cs, why):
    """KD-1: the read gives no entry, so onPopState restamps without seeking."""
    assert why == 'nonint_i'
    return 'seek=none restamp'


def build(backend, src, tag):
    out = WORK / tag
    out.mkdir(exist_ok=True)
    built = g.compile_pruv('rs', str(src), str(out), backend, FLAGS)
    if built['rc']:
        return None, built['errors'] or built['stderr']
    extra = []
    if built['ll']:
        extra, err = g.build_llvm_objects(built['ll'], 'screen', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    solcap = 'sol::pruv_elements::Capture' if backend == 'llvm' else 'sol::Capture'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', built['rs'])
                       .replace('@HAND@', str(HERE / 'hand' / 'screen.rs')).replace('@SOLCAP@', solcap))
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
    expect = p.stdout.splitlines()
    assert len(expect) == len(cases), (len(expect), len(cases))
    (WORK / 'cases.txt').write_text('\n'.join(harness_line(cs) for cs in cases) + '\n')
    return cases, expect


def compare(exe, cases, expect, lanes=('hand', 'pruv')):
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=600)
    if p.returncode:
        return None, p.stderr[-500:]
    got = p.stdout.splitlines()
    diffs, kd = [], {}
    for cs, e, line in zip(cases, expect, got):
        h, s = line.split('|')
        why = known(cs)
        want = e
        if why:
            want = spec_judge(cs, why)
            if e != want:
                kd[why] = kd.get(why, 0) + 1
        res = {'hand': h, 'pruv': s}
        for lane in lanes:
            if res[lane] != want:
                diffs.append((lane, cs, want, res[lane]))
    return (diffs, kd), None


def run_cases(cases, expect):
    failed = False
    by_piece = {}
    for cs in cases:
        by_piece[cs['p']] = by_piece.get(cs['p'], 0) + 1
    print(f'cases by piece: {by_piece}')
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
        print(f'rs/{backend}: {len(cases)} cases, {len(diffs)} unexplained differences {by}; known differences judged by '
              f'spec: {kd}')
        for d in diffs[:10]:
            print('  DIFF', json.dumps(d)[:600])
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits of root.pruv)
MUTANTS = [
    ('queue_ge', 'if queue > QUEUE_LIMIT {', 'if queue >= QUEUE_LIMIT {'),
    ('key_interval_gt', 'now - c.last_key_at >= interval;', 'now - c.last_key_at > interval;'),
    ('slot_lt', 'if !port || generation == 0 || c.credits - tags <= 0 {', 'if !port || generation == 0 || c.credits - tags < 0 {'),
    ('ts_lt', 'if c.has_input && ts <= c.last_input_ts {', 'if c.has_input && ts < c.last_input_ts {'),
    ('starved_le', 'now - c.last_starved < STARVED_WINDOW_MS {', 'now - c.last_starved <= STARVED_WINDOW_MS {'),
    ('wait_drops_keys', 'if c.key_wait && !key {', 'if c.key_wait {'),
    ('config_latch', '    c.need_config = false;\n    c.credits = c.credits - 1;', '    c.credits = c.credits - 1;'),
    ('gen_same_resets', 'if generation != prev_generation {', 'if generation == prev_generation {'),
    ('back_ge_base', 'if target < from && target > base {', 'if target < from && target >= base {'),
    ('epoch_ignored', 'Some(n) if n.epoch == mine =>', 'Some(n) if n.epoch == n.epoch =>'),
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
def run_perf():
    for _, backend in c.PAIRS:
        exe, err = build(backend, HERE / 'root.pruv', f'rs_{backend}')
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
        print(f'\nrs/{backend} perf (median ns over {args.rounds} rounds; ratio = Pruv / hand; allocs per round)')
        for (lane, n), j in sorted(rows.items(), key=lambda kv: (kv[0][1], kv[0][0])):
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                same = 'same' if j['check'] == h['check'] else 'CHECK DIFFERS'
                print(f"  {lane[:-5]:<10} n={n:<8} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']} {same}")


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
