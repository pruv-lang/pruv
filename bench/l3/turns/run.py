"""LMAP-M runner: generated cases (boundaries + random) judged by Node on the Lair sources at 657ef63e, hand Rust and
Pruv compared on rs/rust and rs/llvm; mutants of root.pruv; a small perf cell (M/L) against hand.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--sizes M,L] [--lair-copy DIR]"""
import sys
sys.dont_write_bytecode = True
import argparse, importlib.util, json, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path('/Users/spica4345/Projects/lair')
LAIR_COMMIT = '657ef63e'
LAIR_FILES = ['src/shared/turn-outcome.ts', 'src/logic/send-cancel.ts', 'src/logic/records.ts', 'src/logic/delegation-time.ts',
              'src/shared/contracts.ts', 'src/shared/cli-door.ts', 'src/cli/lair.ts', 'src/logic/board-spot.ts']
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=3000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--sizes', default='10000,100000', help='perf n for the M and L cells')
ap.add_argument('--llvm-trust-callers', action='store_true',
                help='LMAPM-G1 probe: build rs/llvm with --trust-callers (no runtime entry requires), labelled in the output')
ap.add_argument('--lair-copy', help='a folder holding LAIR_FILES at LAIR_COMMIT (for lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
FLAGS = ['--manifest', str(HERE / 'pruv.json')]

# turn-outcome.ts: the i18n value import is used only by finishedState (not judged).
I18N_IMPORT = "import { t as resultText } from './i18n/result';"
I18N_STUB = "const resultText = (_k: string): string => { throw new Error('finishedState is not judged'); };"
# delegation-time.ts: the three constants come from the large shared/contracts.ts; inline its own lines.
CONST_IMPORT = "import { COMMAND_LONG_SECONDS, DELEGATION_LONG_SECONDS, DELEGATION_WARN_RATIO } from '../shared/contracts';"
CONST_NAMES = ['DELEGATION_LONG_SECONDS', 'COMMAND_LONG_SECONDS', 'DELEGATION_WARN_RATIO']
# cli/lair.ts: limitFor is private and the file runs the CLI on import; lift its one line over the real cli-door.ts.
LIMIT_LINE = 'function limitFor(wait: boolean): number { return wait ? CLI_WAIT_LIMIT_MS + CLI_WAIT_SLACK_MS : CLI_QUICK_LIMIT_MS; }'


# ---------------------------------------------------------------- cases
def lair_copy():
    """LAIR_FILES as of LAIR_COMMIT (git show, or --lair-copy) with the three edits above."""
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    text = {}
    for f in LAIR_FILES:
        if args.lair_copy:
            text[f] = (Path(args.lair_copy) / f).read_text()
        else:
            p = subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{f}'], capture_output=True, text=True, check=True)
            text[f] = p.stdout
    t = text['src/shared/turn-outcome.ts']
    assert t.count(I18N_IMPORT) == 1
    text['src/shared/turn-outcome.ts'] = t.replace(I18N_IMPORT, I18N_STUB)
    lines = [ln for ln in text['src/shared/contracts.ts'].splitlines()
             if any(ln.startswith(f'export const {n} = ') for n in CONST_NAMES)]
    assert len(lines) == 3, lines
    t = text['src/logic/delegation-time.ts']
    assert t.count(CONST_IMPORT) == 1
    text['src/logic/delegation-time.ts'] = t.replace(CONST_IMPORT, '\n'.join(ln.replace('export ', '', 1) for ln in lines))
    assert text['src/cli/lair.ts'].count(LIMIT_LINE) == 1
    text['src/cli/limit-for.ts'] = ("import { CLI_WAIT_LIMIT_MS, CLI_WAIT_SLACK_MS, CLI_QUICK_LIMIT_MS } from '../shared/cli-door';\n"
                                    f'export {LIMIT_LINE}\n')
    for f in ('src/shared/contracts.ts', 'src/cli/lair.ts'):
        del text[f]
    # Node resolves only full file names: give the relative value imports their .ts (type imports are stripped).
    text = {f: re.sub(r"(from '\.{1,2}/[^']*?)(?<!\.ts)'", r"\1.ts'", body) for f, body in text.items()}
    for f, body in text.items():
        (dst / f).parent.mkdir(parents=True, exist_ok=True)
        (dst / f).write_text(body)
    return dst


KINDS = ['command', 'file', 'search', 'Command', 'command ', '', 'comman', 'commands']
STATUSES = ['running', 'completed', 'failed', 'declined', 'Failed', 'declined ', 'runnin', '', 'ok', 'declinedd']
EXITS = [None, -1, 0, 1, 2, 255]
EXEMPT = [None, True, False]
TURNS = ['t1', 't2', '', 'T1', 't1 ', '턴']
STEERS = ['', 's1', 's2', ' ', '지시']
MODES = ['command', 'app', 'research', 'Command', 'command ', '', 'comman']
MINUTES = [None, -(2 ** 40), -61, -1, 0, 1, 15, 59, 60, 61, 62, 120, 180, 181, 2 ** 40]


def side(r):
    return (r.random() < 0.9, r.choice(TURNS[:2]) if r.random() < 0.8 else r.choice(TURNS), r.random() < 0.6, r.choice(STEERS))


def card(r):
    w = r.randint(1, 300) if r.random() < 0.9 else r.randint(-50, 0)
    h = r.randint(1, 300) if r.random() < 0.9 else r.randint(-50, 0)
    return [r.randint(-40, 900), r.randint(-40, 700), w, h]


def board_case(r):
    # tiled boards (so the search has to step) half the time, scattered cards otherwise
    if r.random() < 0.5:
        cw, chh, per, gap = r.choice([100, 200, 300]), r.choice([80, 100, 160]), r.randint(1, 6), r.choice([0, 8, 16, 24])
        n = r.randint(1, 24)
        cards = [[16 + (i % per) * (cw + gap), 16 + (i // per) * (chh + gap), cw, chh] for i in range(n)]
        for _ in range(r.randint(0, 2)):
            if cards:
                cards.pop(r.randrange(len(cards)))
    else:
        cards = [card(r) for _ in range(r.randint(0, 8))]
    w = r.randint(1, 400) if r.random() < 0.9 else r.randint(-60, 0)
    h = r.randint(1, 300) if r.random() < 0.9 else r.randint(-60, 0)
    return {'p': 'B', 'cards': cards, 'w': w, 'h': h, 'limit': r.randint(-200, 1600)}


def gen_cases():
    r = random.Random(args.seed)
    cases = []
    for kind in KINDS:
        for status in STATUSES:
            for ex in EXITS:
                for em in EXEMPT:
                    cases.append({'p': 'A', 'kind': kind, 'status': status, 'exit': ex, 'exempt': em})
    for _ in range(args.random):
        cases.append({'p': 'A', 'kind': 'command' if r.random() < 0.5 else r.choice(KINDS), 'status': r.choice(STATUSES),
                      'exit': r.choice(EXITS + [1, 1, r.randint(-300, 300)]), 'exempt': r.choice(EXEMPT)})
    sides = [(False, 't1', False, '')] + [(True, t, h, s) for t in TURNS[:3] for h, s in [(False, ''), (True, ''), (True, 's1'), (True, 's2')]]
    for a in sides:
        for b in sides:
            cases.append({'p': 'S', 'ap': a[0], 'at': a[1], 'ah': a[2], 'as': a[3], 'bp': b[0], 'bt': b[1], 'bh': b[2], 'bs': b[3]})
    for _ in range(args.random):
        a, b = side(r), side(r)
        cases.append({'p': 'S', 'ap': a[0], 'at': a[1], 'ah': a[2], 'as': a[3], 'bp': b[0], 'bt': b[1], 'bh': b[2], 'bs': b[3]})
    for mode in MODES:
        for t in MINUTES:
            cases.append({'p': 'D', 'mode': mode, 't': t})
    for _ in range(args.random // 10):
        cases.append({'p': 'D', 'mode': 'command' if r.random() < 0.7 else r.choice(MODES),
                      't': None if r.random() < 0.1 else r.randint(-200, 400)})
    cases += [{'p': 'L', 'wait': True}, {'p': 'L', 'wait': False}]
    B = lambda cards, w, h, limit: {'p': 'B', 'cards': cards, 'w': w, 'h': h, 'limit': limit}
    cases += [
        B([], 100, 100, 1000), B([], 0, 0, 0), B([], -10, -10, -500),
        B([[16, 16, 100, 100]], 100, 100, 1000),                       # beside the one card
        B([[16, 16, 100, 100]], 100, 100, 100),                        # no room beside: below
        B([[16, 16, 100, 100]], 100, 100, 148), B([[16, 16, 100, 100]], 100, 100, 147),
        B([[0, 0, 900, 40], [16, 100, 100, 100]], 100, 100, 1000),      # gap above the lowest card is not used
        B([[16, 16, 100, 100], [140, 16, 100, 50]], 100, 100, 1000),    # tie-free: lowest card is the first
        B([[16, 16, 100, 100], [140, 16, 100, 100]], 100, 100, 1000),   # tie on bottom: the first wins
        B([[140, 16, 100, 100], [16, 0, 100, 116]], 100, 100, 1000),    # tie on bottom, different top
        B([[16, 16, 0, 100]], 100, 100, 1000), B([[16, 16, 100, -100]], 100, 100, 1000),
        B([[16, 16, 1000, 30]], 100, 100, 1000), B([[16, 40, 1000, 30]], 100, 100, 1000),
        B([[16, 16, 100, 100]], -60, 100, -1000), B([[16, 16, 100, 100]], 2000, 100, 1000),
    ]
    for _ in range(args.random):
        cases.append(board_case(r))
    return cases


def hx(s):
    return '-' if not s else s.encode().hex()


def harness_line(cs):
    p = cs['p']
    if p == 'A':
        return ' '.join(['A', hx(cs['kind']), hx(cs['status']), '-' if cs['exit'] is None else str(cs['exit']),
                         str(int(cs['exempt'] is True))])
    if p == 'S':
        return ' '.join(['S', str(int(cs['ap'])), hx(cs['at']), str(int(cs['ah'])), hx(cs['as']),
                         str(int(cs['bp'])), hx(cs['bt']), str(int(cs['bh'])), hx(cs['bs'])])
    if p == 'D':
        return f"D {hx(cs['mode'])} {'-' if cs['t'] is None else cs['t']}"
    if p == 'L':
        return f"L {int(cs['wait'])}"
    col = lambda k: ','.join(str(cd[k]) for cd in cs['cards']) or '-'
    return ' '.join(['B', str(cs['w']), str(cs['h']), str(cs['limit']), col(0), col(1), col(2), col(3)])


CARDS = {
    'rust': 'type SolCards = Vec<sol::Card>;\n'
            'fn sol_cards(v: &[[i64; 4]]) -> SolCards { v.iter().map(|c| sol::Card { x: c[0], y: c[1], w: c[2], h: c[3] }).collect() }',
    'llvm': 'type SolCards = sol::pruv_owned::PruvOwned<sol::pruv_elements::Card>;\n'
            'fn sol_cards(v: &[[i64; 4]]) -> SolCards { let mut o = SolCards::with_capacity(v.len());\n'
            '    for c in v { o.push(sol::pruv_elements::Card { x: c[0], y: c[1], w: c[2], h: c[3] }); } o }',
}


def build(backend, src, tag):
    out = WORK / tag
    out.mkdir(exist_ok=True)
    flags = FLAGS + (['--trust-callers'] if backend == 'llvm' and args.llvm_trust_callers else [])
    built = g.compile_pruv('rs', str(src), str(out), backend, flags)
    if built['rc']:
        return None, built['errors'] or built['stderr']
    extra = []
    if built['ll']:
        extra, err = g.build_llvm_objects(built['ll'], 'turns', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', built['rs'])
                       .replace('@HAND@', str(HERE / 'hand' / 'turns.rs')).replace('@CARDS@', CARDS[backend]))
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    return exe, None


def judged_cases():
    cases = gen_cases()
    (WORK / 'cases.json').write_text(json.dumps(cases))
    lair = lair_copy()
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.json')], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    expect = p.stdout.splitlines()
    assert len(expect) == len(cases)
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
        ts, want = e.split('|')
        if ts != want:                    # no known differences in this bundle: never taken
            kd['KD'] = kd.get('KD', 0) + 1
        res = {'hand': h, 'pruv': s}
        for lane in lanes:
            if res[lane] != want:
                diffs.append((lane, cs, want, res[lane]))
    return (diffs, kd), None


def run_cases(cases, expect):
    failed = False
    count = {}
    for cs in cases:
        count[cs['p']] = count.get(cs['p'], 0) + 1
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
        tag = ' (--trust-callers, LMAPM-G1 probe)' if backend == 'llvm' and args.llvm_trust_callers else ''
        print(f'rs/{backend}{tag}: {len(cases)} cases {count}, {len(diffs)} unexplained differences {by}; known differences '
              f'judged by spec: {kd}')
        for d in diffs[:10]:
            print('  DIFF', d)
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits of root.pruv)
MUTANTS = [
    ('declined_late', '  if same(status, "declined") {\n    return Outcome::Declined;\n  }\n  if same(kind, "command") && search_exempt && exit_code == Some(1) {\n    return Outcome::NoResult;\n  }',
     '  if same(kind, "command") && search_exempt && exit_code == Some(1) {\n    return Outcome::NoResult;\n  }\n  if same(status, "declined") {\n    return Outcome::Declined;\n  }'),
    ('exempt_ignored', '&& search_exempt && exit_code == Some(1)', '&& exit_code == Some(1)'),
    ('any_kind', 'if same(kind, "command") && search_exempt', 'if search_exempt'),
    ('exit_any_nonzero', '    nonzero = code != 0;', '    nonzero = code > 0;'),
    ('failed_status_ignored', '  if same(status, "failed") || nonzero {', '  if nonzero {'),
    ('missing_steer_never', '  if a_has {\n    return len(a_steer) == 0;\n  }', '  if a_has {\n    return false;\n  }'),
    ('steer_ignored', '  return same(a_turn, b_turn) && same_steer(a_has_steer, a_steer, b_has_steer, b_steer);',
     '  return same(a_turn, b_turn);'),
    ('default_61', '  let mut minutes: i64 = 60;', '  let mut minutes: i64 = 61;'),   # any default <= 60 is equivalent
    ('max_flipped', '  if half > COMMAND_LONG_SECONDS { return half; }', '  if half < COMMAND_LONG_SECONDS { return half; }'),
    ('no_slack', '  if wait { return CLI_WAIT_LIMIT_MS + CLI_WAIT_SLACK_MS; }', '  if wait { return CLI_WAIT_LIMIT_MS; }'),
    ('tie_last', '    if c.y + c.h > bottom {', '    if c.y + c.h >= bottom {'),
    ('no_break', '      if x + 24 + w > right {\n        break;\n      }\n', ''),
    ('touch_hits', '    if x < c.x + c.w && x + w > c.x && y < c.y + c.h && y + h > c.y {',
     '    if x <= c.x + c.w && x + w > c.x && y < c.y + c.h && y + h > c.y {'),
    ('some_last_only', '      return true;\n    }\n    i = i + 1;\n  }\n  return false;',
     '      return i + 1 == len(cards);\n    }\n    i = i + 1;\n  }\n  return false;'),
    ('top_from_gap', '  if top > BOARD_PICK_GAP {\n    y = top;\n  }\n', ''),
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
            code = err[0].get('code') if isinstance(err, list) and err else str(err)[:60]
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
        tag = ' (--trust-callers, LMAPM-G1 probe)' if backend == 'llvm' and args.llvm_trust_callers else ''
        print(f'\nrs/{backend}{tag} perf (median ns over {args.rounds} rounds; ratio = Pruv / hand; allocs per round)')
        for (lane, n), j in sorted(rows.items(), key=lambda kv: (kv[0][1], kv[0][0])):
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                print(f"  {lane[:-5]:<12} n={n:<8} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} "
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
