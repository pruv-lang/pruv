"""LMAP-N runner: generated cases (boundaries + random) judged by Node on the Lair sources at dc75b4738, hand Rust and
Pruv compared on rs/rust and rs/llvm; the port's kind tables checked against the TS sets; mutants of root.pruv; a small
perf cell (M/L) against hand.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import sys
sys.dont_write_bytecode = True
import argparse, importlib.util, json, os, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = 'dc75b4738'
POLICY = 'src/shared/request-policy.ts'
GUEST = 'src/desktop/remote-guest.ts'
REACH = 'src/remote/reachable.ts'
PREP = 'src/web/bridge-prepared.ts'
GATE = 'src/host/request-gate.ts'
LAIR_FILES = [POLICY, GUEST, REACH, PREP, GATE]
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=3000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--sizes', default='10000,1000000', help='perf n for the M and L cells')
ap.add_argument('--lair-copy', help='a folder holding the five LAIR_FILES at LAIR_COMMIT (for lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
FLAGS = ['--manifest', str(HERE / 'pruv.json')]


# ---------------------------------------------------------------- cases
def lair_text(f):
    if args.lair_copy:
        return (Path(args.lair_copy) / f).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{f}'], capture_output=True, text=True,
                          check=True).stdout


def block(text, head):
    """The lines from the one line starting with `head` to the first line that is exactly `}` (a top-level function)."""
    lines = text.split('\n')
    starts = [i for i, l in enumerate(lines) if l.startswith(head)]
    assert len(starts) == 1, head
    end = lines.index('}', starts[0])
    return '\n'.join(lines[starts[0]:end + 1])


def line(text, head):
    found = [l for l in text.split('\n') if l.startswith(head)]
    assert len(found) == 1, head
    return found[0]


def lair_copy():
    """request-policy.ts as written, plus slices.ts: the four functions and the Set lines cut verbatim."""
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    (dst / 'src/shared').mkdir(parents=True)
    (dst / POLICY).write_text(lair_text(POLICY))
    gate = lair_text(GATE)
    parts = [
        "import { REQUEST_POLICY } from './src/shared/request-policy.ts';",
        block(lair_text(GUEST), 'export function transientHttpStatus('),
        block(lair_text(REACH), 'export function usable('),
        line(lair_text(PREP), 'export type PreparedKind ='),
        block(lair_text(PREP), 'export function preparedKind('),
        line(gate, 'export type Group ='),
        line(gate, 'const kindsWhere ='),
        line(gate, 'export const VIEW_KINDS ='),
        line(gate, 'export const READ_MARK_KINDS ='),
        block(gate, 'export function classifyAppRequestKind('),
    ]
    (dst / 'slices.ts').write_text('\n'.join(parts) + '\n')
    return dst


def lair_policy_kinds(lair):
    return re.findall(r"^  '([^']+)': \{ access:", (lair / POLICY).read_text(), re.M)


STATES = ['prepared', 'accepted', 'queued', 'dispatching', 'running', 'completed', 'held', 'persist-pending', 'unknown',
          'absent', 'content-mismatch', 'discarded']


NEW_VIEW_KINDS = ['role-policy-read', 'new-chat-default-read', 'engine-auto-update-state', 'auto-compact-read',
                  'recovery-read', 'list-effects', 'schedule-local-log', 'task-state-get', 'task-state-detail-get',
                  'task-dry-run-get', 'task-shot-get']
REMOVED_KINDS = ['set-tool-ask', 'set-auto-restart']


def near(word):
    """Near misses of one word: one byte short / long, case, spaces, a NUL, a lookalike."""
    out = [word[:-1], word + 'x', word + ' ', ' ' + word, word.upper(), word[:1].upper() + word[1:], word + '\0',
           word.replace('-', '_'), word[1:], word + word[-1:]]
    return [w for w in out if w != word]


def rand_text(r, words):
    k = r.random()
    if k < 0.4:
        return r.choice(words)
    if k < 0.7:
        return r.choice(near(r.choice(words)))
    if k < 0.85:                                       # two halves of two words
        a, b = r.choice(words), r.choice(words)
        return a[:r.randint(0, len(a))] + b[r.randint(0, len(b)):]
    return ''.join(r.choice('abcdeghiklmnoprstuvw-') for _ in range(r.randint(0, 28)))


def gen_cases(kinds):
    r = random.Random(args.seed)
    cases = []
    # transientHttpStatus: every status in -2..1100, the integer edges, then random
    for s in list(range(-2, 1101)) + [2**31 - 1, -2**31, 2**53 - 1, -(2**53 - 1)]:
        cases.append({'p': 'T', 'status': s})
    for _ in range(args.random):
        cases.append({'p': 'T', 'status': r.randint(-10**6, 10**6)})
    # usable: all 32 inputs
    for bits in range(32):
        cases.append({'p': 'U', 'ts': bool(bits & 1), 'cf': bool(bits & 2), 'tsFailed': bool(bits & 4),
                      'cfFailed': bool(bits & 8), 'tunnel': (bits >> 4) & 1})
    # preparedKind: every state, its near misses, odd strings, then random
    for s in STATES + ['', '보냄', 'sent', 'waiting', 'unclear', 'Prepared'] + [w for s in STATES for w in near(s)]:
        cases.append({'p': 'P', 'state': s})
    for _ in range(args.random):
        cases.append({'p': 'P', 'state': rand_text(r, STATES)})
    # classifyAppRequestKind: every policy kind, near misses of the view / read-mark ones, object keys, then random
    view, mark = TABLES['view'], TABLES['readMark']
    odd = ['', 'constructor', '__proto__', 'toString', 'hasOwnProperty', 'valueOf', 'pc-look', 'view', 'read-mark',
           'change', '보기', 'mark-seen\0', 'snapshot ']
    for s in kinds + odd + [w for k in view + mark for w in near(k)]:
        cases.append({'p': 'K', 'kind': s})
    for _ in range(args.random):
        cases.append({'p': 'K', 'kind': rand_text(r, kinds)})
    # kinds removed from the table since the last pin, and rarely generated text around the new kinds and states
    for s in [w for k in REMOVED_KINDS for w in [k] + near(k)]:
        cases.append({'p': 'K', 'kind': s})
    for ch in [chr(i) for i in range(32)] + ['"', '\\', '\u2028', '\u2029', '\ufeff']:
        for k in NEW_VIEW_KINDS:
            cases += [{'p': 'K', 'kind': k + ch}, {'p': 'K', 'kind': ch + k}]
        for state in ('prepared', 'accepted'):
            cases += [{'p': 'P', 'state': state + ch}, {'p': 'P', 'state': ch + state}]
    cases += [{'p': 'K', 'kind': ''}, {'p': 'P', 'state': ''}]
    return cases


def hx(s):
    return '-' if not s else s.encode().hex()


def harness_line(cs):
    if cs['p'] == 'T':
        return f"T {cs['status']}"
    if cs['p'] == 'U':
        return 'U ' + ' '.join(str(int(cs[k])) for k in ('ts', 'cf', 'tsFailed', 'cfFailed', 'tunnel'))
    if cs['p'] == 'P':
        return f"P {hx(cs['state'])}"
    return f"K {hx(cs['kind'])}"


def port_tables(path, lang):
    """The `names` arrays of view_kind and read_mark_kind in hand/reach.rs or root.pruv (declared size + names)."""
    text = path.read_text()
    out = {}
    for fn, key in (('view_kind', 'view'), ('read_mark_kind', 'readMark')):
        m = re.search(r'fn ' + fn + r'\(.*?let names: \[(?:&str|str); (\d+)\] = \[(.*?)\];', text, re.S)
        assert m, (path, fn)
        names = re.findall(r'"([^"]*)"', m.group(2))
        out[key] = (int(m.group(1)), names)
    return out


def check_tables(lair):
    """The port's tables against the TS sets: counts and names (and order: Set order is the table order)."""
    failed = False
    for path, lang in ((HERE / 'hand/reach.rs', 'hand'), (HERE / 'root.pruv', 'pruv')):
        tabs = port_tables(path, lang)
        for key in ('view', 'readMark'):
            n, names = tabs[key]
            want = TABLES[key]
            ok = n == len(names) == len(want) and names == want
            print(f'tables {lang} {key}: port {n} declared / {len(names)} names, TS {len(want)}: {"same" if ok else "DIFFERENT"}')
            if not ok:
                print('  missing', sorted(set(want) - set(names)), 'extra', sorted(set(names) - set(want)))
            failed |= not ok
    return failed


def build(backend, src, tag):
    out = WORK / tag
    out.mkdir(exist_ok=True)
    built = g.compile_pruv('rs', str(src), str(out), backend, FLAGS)
    if built['rc']:
        return None, built['errors'] or built['stderr']
    extra = []
    if built['ll']:
        extra, err = g.build_llvm_objects(built['ll'], 'reach', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', built['rs'])
                       .replace('@HAND@', str(HERE / 'hand' / 'reach.rs')))
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    return exe, None


def judged_cases():
    global TABLES
    lair = lair_copy()
    TABLES = json.loads(subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), 'tables'], capture_output=True,
                                       text=True, check=True).stdout)
    kinds = lair_policy_kinds(lair)
    cases = gen_cases(kinds)
    (WORK / 'cases.json').write_text(json.dumps(cases))
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.json')], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    expect = p.stdout.splitlines()
    assert len(expect) == len(cases)
    (WORK / 'cases.txt').write_text('\n'.join(harness_line(cs) for cs in cases) + '\n')
    print(f'policy kinds {len(kinds)}, VIEW_KINDS {len(TABLES["view"])}, READ_MARK_KINDS {len(TABLES["readMark"])}')
    return lair, cases, expect


def compare(exe, cases, expect, lanes=('hand', 'pruv')):
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=600)
    if p.returncode:
        return None, p.stderr[-500:]
    got = p.stdout.splitlines()
    diffs = []
    for cs, want, out in zip(cases, expect, got):
        h, s = out.split('|')
        res = {'hand': h, 'pruv': s}
        for lane in lanes:
            if res[lane] != want:
                diffs.append((lane, cs, want, res[lane]))
    return diffs, None


def run_cases(cases, expect):
    failed = False
    for _, backend in c.PAIRS:
        exe, err = build(backend, HERE / 'root.pruv', f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        diffs, err = compare(exe, cases, expect)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        by, kinds = {}, {}
        for _, cs, _, _ in diffs:
            by[cs['p']] = by.get(cs['p'], 0) + 1
        for cs in cases:
            kinds[cs['p']] = kinds.get(cs['p'], 0) + 1
        print(f'rs/{backend}: {len(cases)} cases {kinds}, {len(diffs)} unexplained differences {by}')
        for d in diffs[:10]:
            print('  DIFF', d)
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits of root.pruv)
MUTANTS = [
    ('transient_530', '  return status == 502 || status == 503 || status == 504 || status == 429 || (status >= 520 && status <= 524) || status == 530;',
     '  return status == 502 || status == 503 || status == 504 || status == 429 || (status >= 520 && status <= 524);'),
    ('transient_525', '  return status == 502 || status == 503 || status == 504 || status == 429 || (status >= 520 && status <= 524) || status == 530;',
     '  return status == 502 || status == 503 || status == 504 || status == 429 || (status >= 520 && status <= 525) || status == 530;'),
    ('usable_ignore_failed', '    Tunnel::Tailscale => { return enabled.tailscale && !failed.tailscale; }',
     '    Tunnel::Tailscale => { return enabled.tailscale; }'),
    ('usable_swap', '    Tunnel::Cloudflare => { return enabled.cloudflare && !failed.cloudflare; }',
     '    Tunnel::Cloudflare => { return enabled.tailscale && !failed.tailscale; }'),
    ('prepared_held_unclear', ' || same(state, "held")', ''),
    ('prepared_default_sent', '  return PreparedKind::Unclear;', '  return PreparedKind::Sent;'),
    ('same_len_skip', '  if len(a) != len(b) {\n    return false;\n  }\n  let mut k', '  let mut k'),
    ('view_name_typo', '"snapshot",', '"snapshots",'),
    ('view_skip_first', '"import-card-folder"];\n  let mut i: usize = 0;', '"import-card-folder"];\n  let mut i: usize = 1;'),
    ('view_drop_last', '"import-card-folder"];\n  let mut i: usize = 0;\n  while i < len(names)\n',
     '"import-card-folder"];\n  let mut i: usize = 0;\n  while i + 1 < len(names)\n'),
    ('read_mark_as_view', '    return Group::ReadMark;', '    return Group::View;'),
    ('read_mark_one_name', '["mark-seen", "mark-all-seen"]', '["mark-seen", "mark-seen"]'),
    ('read_mark_before_view', '  if view_kind(kind) {\n    return Group::View;\n  }\n  if read_mark_kind(kind) {\n    return Group::ReadMark;\n  }',
     '  if read_mark_kind(kind) {\n    return Group::View;\n  }\n  if view_kind(kind) {\n    return Group::ReadMark;\n  }'),
    ('view_drop_new_kind', '"task-shot-get"', '"task-dry-run-get"'),
    ('view_new_kind_order', '"role-policy-read", "new-chat-default-read"', '"new-chat-default-read", "role-policy-read"'),
    ('local_log_as_read_mark', '  if view_kind(kind) {\n    return Group::View;',
     '  if same(kind, "schedule-local-log") {\n    return Group::ReadMark;\n  }\n  if view_kind(kind) {\n    return Group::View;'),
]


def run_mutants(cases, expect):
    global FLAGS
    src = (HERE / 'root.pruv').read_text()
    mdir = WORK / 'mutants'
    mdir.mkdir(exist_ok=True)
    (mdir / 'pruv.json').write_text((HERE / 'pruv.json').read_text())
    results = []
    for name, old, new in MUTANTS:
        assert src.count(old) == 1, name
        (mdir / 'root.pruv').write_text(src.replace(old, new))
        saved, FLAGS = FLAGS, ['--manifest', str(mdir / 'pruv.json')]
        try:
            exe, err = build('rust', mdir / 'root.pruv', f'mut_{name}')
        finally:
            FLAGS = saved
        if err:
            code = err[0].get('code') if isinstance(err, list) and err else str(err)[:60]
            status = f'rejected ({code})'
        else:
            diffs, rerr = compare(exe, cases, expect, lanes=('pruv',))
            status = 'detected (runner failed)' if rerr else f'detected ({len(diffs)} cases)' if diffs else 'SURVIVED'
            if status == 'SURVIVED':
                tabs = port_tables(mdir / 'root.pruv', 'pruv')
                if any(tabs[key][1] != TABLES[key] for key in tabs):
                    status = 'detected (table check)'
        results.append({'mutant': name, 'status': status})
        print(f'mutant {name}: {status}', flush=True)
    (WORK / 'mutants.json').write_text(json.dumps(results, indent=1))
    return any(r['status'] == 'SURVIVED' for r in results)


# ---------------------------------------------------------------- perf
def max_rss(argv):
    """Peak resident set of one child, in KiB on Linux and bytes on macOS (compare within one machine)."""
    child = subprocess.Popen(argv, stdout=subprocess.DEVNULL)
    _, status, usage = os.wait4(child.pid, 0)
    child.returncode = os.waitstatus_to_exitcode(status)
    if child.returncode:
        raise RuntimeError(f'{argv}: exit {child.returncode}')
    return usage.ru_maxrss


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
            for l in p.stdout.splitlines():
                j = json.loads(l)
                j['max_rss'] = max_rss([str(exe), 'perf', str(args.rounds), n, j['lane']])
                rows[(j['lane'], j['n'])] = j
        print(f'\nrs/{backend} perf (median ns over {args.rounds} rounds; ratio = Pruv / hand; allocs per round)')
        for (lane, n), j in sorted(rows.items(), key=lambda kv: (kv[0][1], kv[0][0])):
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                print(f"  {lane[:-5]:<12} n={n:<8} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']}"
                      f" peak heap {j['peak_heap']}/{h['peak_heap']} max RSS {j['max_rss']}/{h['max_rss']}"
                      f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}")


TABLES = None
failed = False
if args.only in (None, 'cases', 'mutants'):
    lair, cases, expect = judged_cases()
    if args.only in (None, 'cases'):
        failed |= check_tables(lair)
        failed |= run_cases(cases, expect)
    if args.only in (None, 'mutants'):
        failed |= run_mutants(cases, expect)
if args.only in (None, 'perf'):
    run_perf()
sys.exit(1 if failed else 0)
