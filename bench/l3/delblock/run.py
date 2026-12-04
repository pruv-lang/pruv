"""LMAP-DT runner: generated cases (boundaries + random) judged by Node on the exact Lair 74dc1179 lines, hand Rust and
Pruv compared on rs/rust and rs/llvm; mutants of root.pruv; a small perf smoke (M/L) against hand.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import sys
sys.dont_write_bytecode = True
import argparse, importlib.util, json, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path('/Users/spica4345/Projects/lair')
LAIR_COMMIT = '74dc1179'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)
LANES = c.PAIRS   # rs/rust and rs/llvm

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=4000)
ap.add_argument('--rounds', type=int, default=5)
ap.add_argument('--cells', default='M,L')
ap.add_argument('--lair-copy', help='a folder holding the two source files (src/...) at LAIR_COMMIT')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/delblock.rs'

# Glue (not judged): the i18n key builder `wire` and the error type `WireError` are host side (not ported); stubs let
# the deleteBlocker lines run and let the judge read the key back.
GLUE = ('const wire = (key: string, args?: unknown) => ({ key, args });\n'
        'export class WireError { wire: { key: string }; text: string; constructor(wire: { key: string }, text: string) '
        '{ this.wire = wire; this.text = text; } }\n')
# The judged lines: (file, first line, text). Each is asserted equal to those lines of the file at LAIR_COMMIT, then they
# are joined after GLUE into the judge's lair.ts (only types erased by Node).
EXCERPTS = [
    ('src/backend/requests/common.ts', 13, r'''export const RUNNING = new Set<TurnStatus>(['running', 'waiting-approval', 'stopping']);
'''),
    ('src/backend/session-delete-block.ts', 6, r'''export function deleteBlocker(session: Session, state: { backingUp: boolean; importing: boolean; preparing: boolean; active: boolean; delegationRunning: () => boolean; pendingResult: () => boolean }): WireError | undefined {
  if (state.backingUp) return new WireError(wire('wireRequests.deleteBlock.backup'), '기록 백업이 끝난 뒤 다시 지워 줘.');
  if (state.importing) return new WireError(wire('wireRequests.deleteBlock.importing'), '운영 Lair 기록을 가져오는 중이야. 끝난 뒤 다시 지워 줘.');
  if (state.preparing) return new WireError(wire('wireRequests.deleteBlock.preparing'), '첨부나 전송을 준비하고 있어. 끝난 뒤 다시 지워 줘.');
  const running = session.compactions?.find(item => item.status === 'running');
  if (running) {
    if (running.restart) return new WireError(wire('wireRequests.deleteBlock.restartSummary'), '새로 시작할 요약을 만드는 중이야. 끝난 뒤 다시 지워 줘.');
    if (running.kind === 'summary') return new WireError(wire('wireRequests.deleteBlock.handoffSummary'), '넘길 요약을 만드는 중이야. 끝난 뒤 다시 지워 줘.');
    return new WireError(wire('wireRequests.deleteBlock.compacting'), '문맥을 줄이는 중이야. 끝난 뒤 다시 지워 줘.');
  }
  if (state.active || session.turns.some(turn => RUNNING.has(turn.status))) return new WireError(wire('wireRequests.deleteBlock.running'), '진행 중인 요청을 멈춘 뒤 지울 수 있어.');
  if ((session.delegations ?? []).some(item => item.status === 'running')
    || state.delegationRunning()) return new WireError(wire('wireRequests.deleteBlock.delegation'), '뒤에서 도는 위임을 멈춘 뒤 지울 수 있어.');
  if (state.pendingResult()) return new WireError(wire('wireRequests.deleteBlock.pendingResult'), '저장하지 못한 결과가 있어. 저장을 다시 시도한 뒤 지워 줘.');
  return undefined;
}

/** 복사해 둔 첨부만 남긴다. 원본을 가리키는 첨부는 원래 자리에 그대로 있다(같은 노트 4번). */
export function keptFilesOf(session: Session): Attachment[] {
  const files = new Map<string, Attachment>();
  const keep = (list: Attachment[] | undefined) => {
    for (const file of list ?? []) if (file.mode === 'copy' && !files.has(file.id.toLowerCase())) files.set(file.id.toLowerCase(), file);
  };
  for (const turn of session.turns) keep(turn.attachments);
  for (const item of session.queue ?? []) keep(item.attachments);
  keep(session.pendingAttachments);
  keep(session.excludedScenes);
  return [...files.values()];
}
'''),
]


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
    total = 0
    for path, first, text in EXCERPTS:
        want = text.split('\n')[:-1]
        got = source_text(path).split('\n')[first - 1:first - 1 + len(want)]
        for k, (w, h) in enumerate(zip(want, got)):
            assert w == h, f'{path}:{first + k} differs from the judged line\n  judged {w}\n  source {h}'
        assert len(got) == len(want), path
        total += len(want)
    (dst / 'lair.ts').write_text(GLUE + '\n'.join(text for _, _, text in EXCERPTS))
    print(f'source: {total} judged lines in {len(EXCERPTS)} excerpts match {LAIR_COMMIT} line by line')
    return dst


# ---------------------------------------------------------------- cases
# ids: case variants (one key), non-ASCII whose toLowerCase differs from the ASCII fold (KD-1), empty
IDS = ['abc', 'ABC', 'aBc', 'abd', '', 'a', 'A', 'Z', 'z', '@', '[', '`', '{', 'file-1.PNG', 'FILE-1.png',
       'Ä', 'ä', 'İ', 'i̇', 'i', 'I', 'K', 'k', 'ẞ', 'ß', 'Σ', 'σ', 'ς', 'ÀB', 'àb', 'Àb', '한글A', '한글a', '😀X', '😀x']


def r_att(r, n):
    return [[r.choice(IDS) if r.random() < 0.7 else ''.join(r.choice('aAbB.-é') for _ in range(r.randint(0, 4))),
             int(r.random() < 0.7)] for _ in range(n)]


def r_list(r, n):
    return None if r.random() < 0.15 else r_att(r, r.randint(0, n))


def r_kept(r):
    return {'p': 'F', 'turns': [r_list(r, 4) for _ in range(r.randint(0, 4))],
            'queue': None if r.random() < 0.3 else [r_list(r, 3) for _ in range(r.randint(0, 3))],
            'pending': r_list(r, 3), 'excluded': r_list(r, 3)}


def blk(flags=(0, 0, 0), comps=None, active=0, turns=(), delegs=None, host=0, pending=0):
    return {'p': 'D', 'backup': flags[0], 'importing': flags[1], 'preparing': flags[2], 'comps': comps, 'active': active,
            'turns': list(turns), 'delegs': delegs, 'host': host, 'pending': pending}


def r_block(r):
    f = lambda q: int(r.random() < q)
    comps = None if r.random() < 0.2 else [[r.choice([0, 1, 1, 2, 3, 4]), f(0.4), f(0.4)] for _ in range(r.randint(0, 5))]
    delegs = None if r.random() < 0.2 else [r.choice([0, 1, 2, 3, 4, 5, 6]) for _ in range(r.randint(0, 4))]
    return blk((f(0.1), f(0.1), f(0.1)), comps, f(0.2), [r.choice([0, 1, 2, 3, 3, 4, 5, 6]) for _ in range(r.randint(0, 5))],
               delegs, f(0.3), f(0.4))


def gen_cases():
    r = random.Random(args.seed)
    cases = []
    # deleteBlocker: every flag combination x compaction shapes x turn / delegation shapes
    comp_shapes = [None, [], [[1, 1, 1]], [[0, 0, 0]], [[0, 1, 0]], [[0, 0, 1]], [[0, 1, 1]],
                   [[1, 1, 1], [0, 0, 1], [0, 1, 0]], [[2, 1, 1], [3, 0, 0], [4, 1, 1], [0, 0, 0]]]
    for b in range(8):
        flags = ((b >> 2) & 1, (b >> 1) & 1, b & 1)
        for comps in comp_shapes:
            cases.append(blk(flags, comps, 1, [0], [0], 1, 1))
            cases.append(blk(flags, comps))
    for st in range(7):
        for active in (0, 1):
            cases.append(blk(turns=[3, st], active=active, delegs=[0], host=1, pending=1))
            cases.append(blk(turns=[st], active=active))
    for delegs in (None, [], [0], [1, 2, 3, 4, 5, 6], [6, 5, 0], [1, 1]):
        for host in (0, 1):
            for pending in (0, 1):
                cases.append(blk(turns=[3, 4, 5, 6], delegs=delegs, host=host, pending=pending))
    # keptFilesOf: each source alone, absent / empty lists, repeats across sources, case-only repeats, KD-1 ids
    one = [['abc', 1]]
    for src in range(4):
        cs = {'p': 'F', 'turns': [], 'queue': None, 'pending': None, 'excluded': None}
        key = ('turns', 'queue', 'pending', 'excluded')[src]
        cs[key] = [one] if key in ('turns', 'queue') else one
        cases.append(cs)
    cases.append({'p': 'F', 'turns': [], 'queue': None, 'pending': None, 'excluded': None})
    cases.append({'p': 'F', 'turns': [None, []], 'queue': [None, []], 'pending': [], 'excluded': []})
    cases.append({'p': 'F', 'turns': [[['ABC', 0], ['abc', 1]], [['aBc', 1]]], 'queue': [[['AbC', 1]]],
                  'pending': [['abc', 1]], 'excluded': [['x', 1], ['X', 1]]})
    cases.append({'p': 'F', 'turns': [[['x', 0], ['y', 0]]], 'queue': [[['x', 0]]], 'pending': [['y', 1]], 'excluded': [['x', 1]]})
    for a, b in [('Ä', 'ä'), ('İ', 'i̇'), ('K', 'k'), ('ẞ', 'ß'), ('Σ', 'σ'), ('Σ', 'ς'), ('İ', 'i'), ('I', 'i'), ('', ''),
                 ('ÀB', 'àb'), ('한글A', '한글a'), ('😀X', '😀x'), ('@', '`'), ('[', '{')]:
        cases.append({'p': 'F', 'turns': [[[a, 1]]], 'queue': None, 'pending': [[b, 1]], 'excluded': None})
    for _ in range(args.random):
        cases.append(r_block(r) if r.random() < 0.4 else r_kept(r))
    return cases


def cs_codes(v):
    return ','.join(str(x) for x in v) if v else '-'


def flat_atts(cs):
    out = []
    for lst in cs['turns']:
        out += lst or []
    for lst in cs['queue'] or []:
        out += lst or []
    out += cs['pending'] or []
    out += cs['excluded'] or []
    return out


def harness_line(cs):
    if cs['p'] == 'D':
        comps = cs['comps'] or []
        return ' '.join(str(x) for x in ['D', cs['backup'], cs['importing'], cs['preparing'], cs_codes([k[0] for k in comps]),
                                          cs_codes([k[1] for k in comps]), cs_codes([k[2] for k in comps]), cs['active'],
                                          cs_codes(cs['turns']), cs_codes(cs['delegs'] or []), cs['host'], cs['pending']])
    atts = flat_atts(cs)
    if not atts:
        return 'F - -'
    return 'F ' + ','.join(a[0].encode().hex() or '_' for a in atts) + ' ' + cs_codes([a[1] for a in atts])


def manifest(root):
    root = Path(root)
    if root == ROOT:
        return MANIFEST
    m = root.parent / 'pruv.json'
    m.write_text(json.dumps({**json.loads(MANIFEST.read_text()), 'root': root.name}))
    return m


def build(backend, tag, root=None):
    """root: optional mutant root.pruv. Returns (exe, err)."""
    root = Path(root or ROOT)
    out = WORK / tag
    out.mkdir(exist_ok=True)
    sol = g.compile_pruv('rs', str(root), str(out), backend, ['--manifest', str(manifest(root))])
    if sol['rc']:
        return None, sol['errors'] or sol['stderr']
    extra = []
    if sol['ll']:
        extra, err = g.build_llvm_objects(sol['ll'], 'delblock', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs']).replace('@HAND@', str(HAND)))
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-3000:])
    return exe, None


def judged_cases():
    """expect: (lair, spec) per case. KD-1: `F` cases where Lair's Unicode toLowerCase and the ASCII fold disagree."""
    cases = gen_cases()
    (WORK / 'cases.json').write_text(json.dumps(cases))
    lair = lair_copy()
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.json')], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    expect = [tuple(line.split('\t')) for line in p.stdout.split('\n')[:-1]]
    assert len(expect) == len(cases), (len(expect), len(cases))
    kd = sum(1 for cs, (l, s) in zip(cases, expect) if l != s)
    assert all(cs['p'] == 'F' for cs, (l, s) in zip(cases, expect) if l != s)
    print(f'judge: {len(cases)} cases, {kd} where Lair differs from the spec (all KD-1, `F` with non-ASCII case pairs)')
    (WORK / 'cases.txt').write_text('\n'.join(harness_line(cs) for cs in cases) + '\n')
    return cases, expect


def compare(exe, cases, expect, lanes=('hand', 'pruv')):
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=1200)
    if p.returncode:
        return None, p.stderr[-500:]
    got = p.stdout.split('\n')[:-1]
    assert len(got) == len(cases)
    diffs = []
    for cs, (_, want), line in zip(cases, expect, got):
        h, s = line.split('\t')
        res = {'hand': h, 'pruv': s}
        for lane in lanes:
            if res[lane] != want:
                diffs.append((lane, cs, want, res[lane]))
    return diffs, None


def run_cases(cases, expect):
    failed = False
    for _, backend in LANES:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        diffs, err = compare(exe, cases, expect)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        by, per = {}, {}
        for lane, cs, _, _ in diffs:
            by[f"{lane}:{cs['p']}"] = by.get(f"{lane}:{cs['p']}", 0) + 1
        for cs in cases:
            per[cs['p']] = per.get(cs['p'], 0) + 1
        print(f'rs/{backend}: {len(cases)} cases {per}, {len(diffs)} unexplained differences {by} (vs the spec column)')
        for lane, cs, want, got in diffs[:10]:
            print('  DIFF', lane, str(cs)[:300], '\n    want', want[:200], '\n    got ', got[:200])
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits of root.pruv)
MUTANTS = [
    ('running_no_stopping', 'return status == turn_running() || status == turn_waiting_approval() || status == turn_stopping();',
     'return status == turn_running() || status == turn_waiting_approval();'),
    ('flag_order', 'if importing != 0 {\n    return block_importing();', 'if importing != 0 {\n    return block_preparing();'),
    ('comp_completed_too', 'if comp_status[k] == compaction_running() {', 'if comp_status[k] <= 1 {'),
    ('restart_before_kind', '    if comp_restart[r] != 0 {\n      return block_restart_summary();\n    }\n    if comp_kind[r] == kind_summary() {\n      return block_handoff_summary();\n    }',
     '    if comp_kind[r] == kind_summary() {\n      return block_handoff_summary();\n    }\n    if comp_restart[r] != 0 {\n      return block_restart_summary();\n    }'),
    ('kind_first_comp', 'if comp_kind[r] == kind_summary() {', 'if comp_kind[0] == kind_summary() {'),
    ('active_ignored', 'if active != 0 || any_turn_running(turn_status) {', 'if any_turn_running(turn_status) {'),
    ('host_ignored', 'if any_delegation_running(deleg_status) || deleg_running_host != 0 {', 'if any_delegation_running(deleg_status) {'),
    ('pending_ignored', 'if pending_result != 0 {\n    return block_pending_result();', 'if pending_result != 0 {\n    return block_none();'),
    ('keep_reference', '    if copy[i] != 0 {\n      buf = lower_into', '    if copy[i] >= 0 {\n      buf = lower_into'),
    ('no_dedupe', '      if !set_contains::<String>(seen, buf) {', '      if true {'),
    ('no_fold', '    if c >= 65 && c <= 90 {', '    if c >= 65 && c <= 64 {'),
    ('fold_range', '    if c >= 65 && c <= 90 {', '    if c >= 65 && c <= 89 {'),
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
            code = err[0].get('code') if isinstance(err, list) and err else str(err)[:60]
            status = f'rejected ({code})'
        else:
            diffs, rerr = compare(exe, cases, expect, lanes=('pruv',))
            status = 'detected (runner failed)' if rerr else f'detected ({len(diffs)} cases)' if diffs else 'SURVIVED'
        results.append({'mutant': name, 'status': status})
        print(f'mutant {name}: {status}', flush=True)
    (WORK / 'mutants.json').write_text(json.dumps(results, indent=1))
    return any(r['status'] == 'SURVIVED' for r in results)


# ---------------------------------------------------------------- perf (smoke only; counted numbers are REMEAS-n's)
def run_perf():
    for _, backend in LANES:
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
        print(f'\nrs/{backend} perf smoke, loaded (median ns per call over {args.rounds} rounds; ratio = Pruv / hand; allocs per round)')
        for (lane, n), j in rows.items():
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                print(f"  {lane[:-5]:<6} {n:<3} calls {j['calls']:<8} pruv {j['per_call_ns']:>12} hand {h['per_call_ns']:>12} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']}"
                      f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}")


def check_structure():
    """the fn names of root.pruv and the hand, in file order (same pieces, same order)"""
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
