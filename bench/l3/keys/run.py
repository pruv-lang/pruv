"""LMAP-G runner: generated cases (boundaries + random) judged by Node on the Lair sources at 657ef63e, hand Rust and
Pruv compared on rs/rust and rs/llvm; mutants of root.pruv; a small perf cell (M/L) against hand.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import os
import sys
sys.dont_write_bytecode = True
import argparse, importlib.util, json, random, string, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = '657ef63e'
LAIR_FILES = ['src/desktop/secure-desktop/keymap.ts', 'src/desktop/quit-wait.ts']
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=2000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--sizes', default='10000,1000000', help='perf n for the M and L cells')
ap.add_argument('--lair-copy', help='a dir that already holds LAIR_FILES at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
FLAGS = ['--manifest', str(HERE / 'pruv.json')]

# The port's single-name table (hand/keys.rs `single_key`), checked against the TS KEYS the judge lists.
SINGLE = ['Enter', 'NumpadEnter', 'Backspace', 'Delete', 'Tab', 'Escape', 'Space', 'ArrowUp', 'ArrowDown', 'ArrowLeft',
          'ArrowRight', 'Home', 'End', 'PageUp', 'PageDown', 'Insert', 'PrintScreen', 'ContextMenu', 'Minus', 'Equal',
          'BracketLeft', 'BracketRight', 'Backslash', 'Semicolon', 'Quote', 'Backquote', 'Comma', 'Period', 'Slash',
          'NumpadAdd', 'NumpadSubtract', 'NumpadMultiply', 'NumpadDivide', 'NumpadDecimal', 'NumLock', 'AudioVolumeMute',
          'AudioVolumeDown', 'AudioVolumeUp', 'ShiftLeft', 'ShiftRight', 'ControlLeft', 'ControlRight', 'AltLeft',
          'AltRight', 'MetaLeft', 'MetaRight', 'OSLeft', 'OSRight']
RANGE_NAMES = ([f'Key{ch}' for ch in string.ascii_uppercase] + [f'Digit{d}' for d in range(10)] +
               [f'Numpad{d}' for d in range(10)] + [f'F{n}' for n in range(1, 25)])
SEEN = ['received', 'busy', 'cancelled']  # Seen 1..3; 0 absent, 4 other

# Known differences (README.md): none of the generated cases needs the spec judge.
KNOWN = {}


# ---------------------------------------------------------------- cases
def lair_copy():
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


def hexs(s):
    return s.encode().hex() or '-'


def record_word(f):
    """The JSON layer of readRecord: m missing, u unreadable, p<pid> a positive integer pid."""
    if f['t'] == 'missing':
        return 'm'
    if f['t'] == 'eacces':
        return 'u'
    try:
        saved = json.loads(f['v'])
    except ValueError:
        return 'u'
    pid = saved.get('pid') if isinstance(saved, dict) else None
    if isinstance(pid, bool) or not isinstance(pid, (int, float)) or pid != int(pid) or pid <= 0:
        return 'u'
    return f'p{int(pid)}'


def seen_word(f):
    """readOutcome: 0 absent (no file / unreadable / not an object), 1..3 the outcomes, 4 any other value."""
    if f['t'] != 'text':
        return 0
    try:
        o = json.loads(f['v'])
    except ValueError:
        return 0
    if o is None:
        return 0
    v = o.get('outcome') if isinstance(o, dict) else None
    return SEEN.index(v) + 1 if v in SEEN else 4


def pid_file(pid):
    return {'t': 'text', 'v': json.dumps({'pid': pid})}


BAD_RECORDS = [{'t': 'eacces'}, {'t': 'text', 'v': 'not json'}, {'t': 'text', 'v': '{"pid":0}'},
               {'t': 'text', 'v': '{"pid":1.5}'}, {'t': 'text', 'v': '{"pid":"12"}'}, {'t': 'text', 'v': 'null'},
               {'t': 'text', 'v': '{"pid":-3}'}, {'t': 'text', 'v': '{}'}, {'t': 'text', 'v': '{"pid":true}'}, {'t': 'text', 'v': ''}]
ABSENT = [{'t': 'missing'}, {'t': 'eacces'}, {'t': 'text', 'v': '{'}, {'t': 'text', 'v': 'null'}]
OTHER = [{'t': 'text', 'v': '{"outcome":"done"}'}, {'t': 'text', 'v': '{}'}, {'t': 'text', 'v': '{"outcome":2}'},
         {'t': 'text', 'v': '{"outcome":"Received"}'}, {'t': 'text', 'v': '[]'}, {'t': 'text', 'v': '7'}]


def outcome_file(r, k):
    """k: 0 absent, 1..3 outcomes, 4 other (a random file of that kind)."""
    if k == 0:
        return r.choice(ABSENT)
    if k == 4:
        return r.choice(OTHER)
    return {'t': 'text', 'v': json.dumps({'outcome': SEEN[k - 1], 'at': '2026-12-04T00:00:00Z'})}


def tick(r, now, rec, seen=0, gone=False, recheck=None):
    return {'now': now, 'record': rec, 'seen': outcome_file(r, seen), 'gone': 'esrch' if gone else r.choice([False, 'eperm']),
            'recheck': recheck if recheck is not None else rec}


def gen_quit(r):
    cases = []
    def add(start, t0, ticks, start_gone=False):
        cases.append({'p': 'Q', 'start': start, 'startGone': 'esrch' if start_gone else False, 't0': t0, 'ticks': ticks})
    pids = [1, 2, 4321, 2 ** 31 - 1, 2 ** 53 - 1]
    for pid in pids:
        t0 = r.choice([0, 1_700_000_000_000, 2 ** 53 - 400_000])
        me, other = pid_file(pid), pid_file(pid + 1 if pid < 2 ** 53 - 1 else pid - 1)
        # no record / gone at the start
        add({'t': 'missing'}, t0, [])
        for bad in BAD_RECORDS:
            add(bad, t0, [])
        add(me, t0, [], start_gone=True)
        # delivery boundary: no answer until 14999 / 15000 / 15001
        for edge in (14999, 15000, 15001):
            add(me, t0, [tick(r, t0 + 500 * i, me) for i in range(1, 30)] + [tick(r, t0 + edge, me)])
            add(me, t0, [tick(r, t0 + edge, me, seen=4)])
            add(me, t0, [tick(r, t0 + edge, me, seen=s) for s in (1, 2)] + [tick(r, t0 + edge + 1, me)])
        # timeout boundary after delivery
        for edge in (299999, 300000, 300001):
            add(me, t0, [tick(r, t0 + 500, me, seen=1)] + [tick(r, t0 + 5000 * i, me) for i in range(1, 60)] + [tick(r, t0 + edge, me)])
        # cancel beats gone; gone beats everything after it
        add(me, t0, [tick(r, t0 + 500, me, seen=1), tick(r, t0 + 1000, me, seen=3, gone=True)])
        add(me, t0, [tick(r, t0 + 500, me, seen=2), tick(r, t0 + 20000, me, gone=True)])
        add(me, t0, [tick(r, t0 + 400000, me, gone=True)])
        # record changes: grace boundary 9999 / 10000, recheck missing / other / same / unreadable
        for rec in ({'t': 'missing'}, other):
            for gap in (9999, 10000, 10001):
                for recheck in ({'t': 'missing'}, other, me, {'t': 'eacces'}):
                    add(me, t0, [tick(r, t0 + 500, rec, seen=1), tick(r, t0 + 500 + gap, rec, recheck=recheck),
                                 tick(r, t0 + 600 + gap, rec), tick(r, t0 + 11000 + gap, rec)])
            # back to the pid inside the grace, then changed again (the grace restarts)
            add(me, t0, [tick(r, t0 + 500, rec, seen=2), tick(r, t0 + 5000, me), tick(r, t0 + 9000, rec),
                         tick(r, t0 + 14000, rec), tick(r, t0 + 19000, rec), tick(r, t0 + 19001, rec)])
        # unreadable never starts nor clears a grace
        add(me, t0, [tick(r, t0 + 500, BAD_RECORDS[1], seen=1)] + [tick(r, t0 + 500 + 2000 * i, BAD_RECORDS[1]) for i in range(1, 8)])
        add(me, t0, [tick(r, t0 + 500, other, seen=1), tick(r, t0 + 5000, BAD_RECORDS[0]), tick(r, t0 + 10500, BAD_RECORDS[0], recheck=other)])
        # clock going backwards
        add(me, t0 + 100000, [tick(r, t0 + 50000, me), tick(r, t0 + 100000 + 15000, me)])
    for _ in range(args.random):
        pid = r.choice(pids + [r.randint(1, 99999)])
        t0 = r.randint(0, 2 ** 50)
        me, other = pid_file(pid), pid_file(pid + r.randint(1, 3))
        recs = [me] * 6 + [{'t': 'missing'}, other, r.choice(BAD_RECORDS)]
        now, ticks = t0, []
        for _ in range(r.randint(1, 60)):
            now += r.choice([500, 500, 500, r.randint(0, 2000), r.randint(0, 20000), 9999, 10000, 15000])
            seen = r.choices([0, 1, 2, 3, 4], [60, 10, 10, 2, 8])[0]
            ticks.append(tick(r, now, r.choice(recs), seen=seen, gone=r.random() < 0.01, recheck=r.choice(recs)))
        add(r.choice([me] * 8 + [{'t': 'missing'}, r.choice(BAD_RECORDS)]), t0, ticks, start_gone=r.random() < 0.03)
    return cases


def gen_keys(r):
    codes = SINGLE + RANGE_NAMES
    near = ['', 'Key', 'KeyAA', 'Keya', 'Key@', 'Key[', 'Digit/', 'Digit:', 'Digit', 'Numpad', 'NumpadA', 'Numpad10',
            'F0', 'F25', 'F01', 'F09', 'F99', 'F100', 'F', 'f1', 'F1 ', ' F1', 'F2a', 'F3:', 'F/', 'F-1', 'F+1',
            'toString', '__proto__', 'constructor', 'hasOwnProperty', 'valueOf', 'enter', 'Enter ', 'OSLeftX', 'CapsLock',
            'Lang1', 'KanaMode', 'Fn', 'Meta', 'NumpadEqual', 'NumpadComma', 'IntlBackslash', 'KeyÄ', '한', 'Key\u0000',
            'Ｆ1', 'Digit０', 'NumpadEnte', 'NumpadEnterX', 'Arrow', 'Shift', 'Control', 'Alt', 'OS', 'F1\u0000']
    codes += near
    for prefix in ('Key', 'Digit', 'Numpad', 'F'):
        for b in range(0x20, 0x7f):
            codes.append(prefix + chr(b))
    for a in range(10):
        for b in range(10):
            codes.append(f'F{a}{b}')
    for a in '0123':
        codes.append(f'F{a}00')
    for _ in range(args.random):
        base = list(r.choice(SINGLE + RANGE_NAMES))
        k = r.random()
        if k < 0.3 and base:
            base[r.randrange(len(base))] = r.choice(string.printable[:94])
        elif k < 0.5 and base:
            del base[r.randrange(len(base))]
        elif k < 0.7:
            base.insert(r.randrange(len(base) + 1), r.choice(string.ascii_letters + string.digits))
        elif k < 0.8:
            base = [ch.swapcase() for ch in base]
        codes.append(''.join(base))
    return [{'p': 'K', 'code': x} for x in codes]


def gen_cases():
    r = random.Random(args.seed)
    return gen_keys(r) + gen_quit(r)


def harness_line(cs):
    if cs['p'] == 'K':
        return 'K ' + hexs(cs['code'])
    words = ['Q', record_word(cs['start']), str(int(cs['startGone'] == 'esrch')), str(cs['t0']), str(len(cs['ticks']))]
    for t in cs['ticks']:
        words += [str(t['now']), record_word(t['record']), str(seen_word(t['seen'])), str(int(t['gone'] == 'esrch')),
                  record_word(t['recheck'])]
    return ' '.join(words)


def build(backend, src, tag):
    out = WORK / tag
    out.mkdir(exist_ok=True)
    built = g.compile_pruv('rs', str(src), str(out), backend, FLAGS)
    if built['rc']:
        return None, built['errors'] or built['stderr']
    extra = []
    if built['ll']:
        extra, err = g.build_llvm_objects(built['ll'], 'keys', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', built['rs'])
                       .replace('@HAND@', str(HERE / 'hand' / 'keys.rs')))
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra], capture_output=True, text=True)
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
    ts_names = [k for k, _, _ in lists['keys']]
    if ts_names != SINGLE + RANGE_NAMES:
        raise RuntimeError(f'key table differs from the TS KEYS: {ts_names}')
    print(f'tables: the {len(SINGLE)} single names and {len(RANGE_NAMES)} range names match the TS KEYS (order kept)')
    expect = p.stdout.splitlines()
    assert len(expect) == len(cases), (len(expect), len(cases))
    if any('?' in e for e in expect):
        raise RuntimeError('judge could not name an exit reason')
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
                diffs.append((lane, cs['p'], harness_line(cs)[:200], e, res[lane]))
    return (diffs, {}), None


def run_cases(cases, expect):
    failed = False
    counts = {}
    for cs in cases:
        counts[cs['p']] = counts.get(cs['p'], 0) + 1
    ends = {}
    for cs, e in zip(cases, expect):
        if cs['p'] == 'Q':
            k = e.split(' ')[1]
            ends[k] = ends.get(k, 0) + 1
    print(f'judge: quit endings {dict(sorted(ends.items()))}')
    for _, backend in c.PAIRS:
        exe, err = build(backend, HERE / 'root.pruv', f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        res, err = compare(exe, cases, expect)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        diffs, kd = res
        by = {}
        for _, p, _, _, _ in diffs:
            by[p] = by.get(p, 0) + 1
        print(f'rs/{backend}: {len(cases)} cases {counts}, {len(diffs)} unexplained differences {by}; known: {kd}')
        for d in diffs[:10]:
            print('  DIFF', d)
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits of root.pruv)
MUTANTS = [
    ('delete_not_extended', '    false, true, false, true, false, false, false,', '    false, true, false, false, false, false, false,'),
    ('quote_vk', '    222, 192, 188, 190, 191,', '    221, 192, 188, 190, 191,'),
    ('table_name_typo', '"NumpadDivide"', '"NumpadDevide"'),
    ('key_range_hi', 'let hi: [i64; 3] = [90, 57, 57];', 'let hi: [i64; 3] = [91, 57, 57];'),
    ('numpad_first', 'let first: [i64; 3] = [65, 48, 96];', 'let first: [i64; 3] = [65, 48, 97];'),
    ('f_leading_zero', 'if d1 < 1 || d1 > 9 {', 'if d1 < 0 || d1 > 9 {'),
    ('f_max_25', 'if n > 24 {', 'if n > 25 {'),
    ('grace_lt', 'if now - g >= RECORD_GRACE_MS {', 'if now - g > RECORD_GRACE_MS {'),
    ('unreadable_starts_grace', '} else if record != Record::Unreadable && grace == None {', '} else if grace == None {'),
    ('busy_not_delivered', 'now_delivered: bool = delivered || seen == Seen::Received || seen == Seen::Busy ||',
     'now_delivered: bool = delivered || seen == Seen::Received ||'),
    ('gone_before_cancel', '  if seen == Seen::Cancelled {\n    return Tick { decision: Decision::Cancelled',
     '  if seen == Seen::Cancelled && !gone {\n    return Tick { decision: Decision::Cancelled'),
    ('recheck_unreadable_changed', '    Record::Unreadable => { return false; }\n  }\n}', '    Record::Unreadable => { return true; }\n  }\n}'),
    ('timeout_code_5', '    Decision::Timeout => { return Some(4); }', '    Decision::Timeout => { return Some(5); }'),
    ('start_ignores_gone', 'Record::Pid(pid) if !gone => { return Some(pid); }', 'Record::Pid(pid) => { return Some(pid); }'),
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
                same = 'same' if h['check'] == j['check'] else 'CHECK DIFFERS'
                print(f"  {lane[:-5]:<8} n={n:<8} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} "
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
