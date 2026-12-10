"""LMAP-XP runner: generated session rows (boundaries + fixed + random) judged by Node on the exact Lair dc75b4738 lines
of sessionSummary, hand Rust and Pruv compared on rs/rust and rs/llvm; mutants of root.pruv; a small perf smoke (M/L).
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--cells M,L] [--lair-copy DIR]"""
import sys
sys.dont_write_bytecode = True
import argparse, importlib.util, json, os, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = 'dc75b4738'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)
sys.path.insert(0, str(HERE.parents[2] / 'tests'))
import llvm_lto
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
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/sessrow.rs'

# The judged lines: (file, first line, text). Each is asserted equal to those lines of the file at LAIR_COMMIT, then they
# are joined into the judge's lair.ts (only types erased by Node; the import lines 2-4 are left out, hasOpenQuestion
# comes from its own excerpt). Kept here so a changed source is caught with --lair-copy.
EXCERPTS = [
    ('src/backend/sub-sessions.ts', 71, r'''/**
 * 마지막 요청에 Codex 비동기 질문이 있는가. 있으면 사람이 답할 일로 보고 보고하지 않는다(질문마다 답이 왔는지는 백엔드가 알 수 없어 보수적으로).
 * 사람이 답하면 새 요청이 생겨 마지막 요청이 바뀌므로 그 요청이 끝날 때 보고된다(docs/notes/codex-async-question-2026-10-14.md).
 */
export function hasOpenQuestion(turn: Turn | undefined): boolean {
  return (turn?.asyncQuestions?.length ?? 0) > 0;
}
'''),
    ('src/backend/session-summary.ts', 6, r'''/** 서비스가 미리 계산해 넘기는 값. 이 파일은 서비스·설정을 직접 읽지 않는다. */
export interface SummaryParts {
  /** this.commentTotalOf(session.id, commentTotals) */
  commentCount: number;
  /** this.vaultSync.foreignOwner(session) */
  syncForeign: string | undefined;
  /** this.effectiveApproval(session): 다음 요청에 적용될 값(session-approval.ts) */
  approval: ApprovalMode;
  /** this.lockedFields(session) */
  locked: { lockedReason: string | undefined; lockedReasonI18n?: WireText };
  /** session.temporary && this.ending.has(session.id) */
  ending: boolean;
  /** session.worktreeId 가 있을 때 this.worktrees.get(session.worktreeId)?.sourceRoot */
  sourceRoot: string | undefined;
  /** session.parent 가 있고 this.sessions.has(session.parent.sessionId) */
  parentLive: boolean;
  /** this.subSessionDeps.isRunning(session.id): 도는 요청이 있다(openQuestion 판정에 씀) */
  running: boolean;
  /** 이 대화에 적용될 자동 압축 기준(부모·프로젝트·전역을 거친 값, null=끔). 하위 대화가 부모 값을 상속해 보여 줄 때 쓴다. */
  effectiveAutoCompact: number | null;
}

/** 대화 목록 한 줄. 전체 상태와 원격 문 목록 읽기가 같이 쓴다. */
export function sessionSummary(session: Session, attention: AttentionItem[], canDeleteWithSchedule: (session: Session) => boolean, parts: SummaryParts): SessionSummary {
  const { commentCount, syncForeign } = parts;
  const queue = session.queue ?? [];
  // 폴더 대기는 앱이 깨워 시작하므로 멈춘 대기가 아니라 자동 실행 대기로 센다(docs/notes/worktree-2026-10-02.md D1).
  const queued = queue.filter(item => item.state !== 'held').length;
  const held = queue.length - queued;
  const status = session.turns.at(-1)?.status ?? 'idle';
  // 지금 살아 있는 작업 중 가장 이른 시작(ISO 문자열 그대로 비교). 승인 대기 요청은 사람을 기다리는 중이라 넣지 않는다.
  const earlier = (current: string | undefined, at: string) => (current === undefined || at < current ? at : current);
  let workingSince = status === 'running' || status === 'stopping' ? session.turns.at(-1)?.createdAt : undefined;
  let compacting = false;
  let summarizing = false;
  for (const item of session.compactions ?? []) {
    if (item.status !== 'running') continue;
    compacting = true;
    if (item.kind === 'summary') summarizing = true;
    workingSince = earlier(workingSince, item.createdAt);
  }
  let delegating = 0;
  let delegatingCommands = 0;
  for (const item of session.delegations ?? []) {
    if (item.status !== 'running') continue;
    delegating += 1;
    if (item.mode === 'command') delegatingCommands += 1;
    workingSince = earlier(workingSince, item.createdAt);
  }
  return { id: session.id, title: session.title, ...(session.temporary ? { temporary: true as const } : {}), ...(session.settingsAssistant ? { settingsAssistant: true as const } : {}), ...(session.temporary && parts.ending ? { ending: true as const } : {}), pinned: session.pinned ?? false, folderId: session.folderId,
    // 저장된 프로젝트 소속. 경로로 다시 짐작하지 않는다(docs/notes/sidebar-scope-2026-10-02.md S3·논쟁 2).
    ...(session.projectId !== undefined ? { projectId: session.projectId } : {}),
    ...(session.tagId ? { tagId: session.tagId } : {}),
    ...(session.noFolder ? { noFolder: true as const } : {}),
    projectPath: session.projectPath, engine: session.engine ?? 'codex', model: session.model, createdAt: session.createdAt, updatedAt: session.updatedAt,
    status, approval: parts.approval, ...parts.locked,
    // 작업트리 대화는 원본 프로젝트 소속으로 묶인다(docs/notes/worktree-2026-10-02.md D2)
    ...(session.chatFolder?.made && session.chatFolder.path && session.chatFolder.path === session.projectPath ? { chatFolderPath: session.chatFolder.path } : {}),
    ...(session.worktreeId ? { worktreeId: session.worktreeId, ...(parts.sourceRoot !== undefined ? { sourceRoot: parts.sourceRoot } : {}) } : {}),
    // 충돌 사본은 안 읽은 대화로 둬 열면 화면이 읽음 표시를 보내고 확인할 일에서 빠진다(7-1 고침 확인).
    ...(attention.some(item => item.kind === 'result' || item.kind === 'failed' || item.kind === 'unknown' || (item.kind === 'sync' && item.sync === 'conflict')) ? { unread: true } : {}),
    ...(attention.some(item => item.kind === 'question') ? { asking: true } : {}),
    ...(session.branch ? { branch: session.branch } : {}),
    ...(session.parent && parts.parentLive ? { parentId: session.parent.sessionId } : {}),
    ...(session.autoCompactTokens !== undefined ? { autoCompactTokens: session.autoCompactTokens } : {}),
    effectiveAutoCompactTokens: parts.effectiveAutoCompact as SessionSummary['effectiveAutoCompactTokens'],
    ...(hasOpenQuestion(session.turns.at(-1)) && !parts.running ? { openQuestion: true as const } : {}),
    ...(syncForeign !== undefined ? { syncForeign } : {}), ...(session.sync?.conflictOf ? { syncConflict: true as const } : {}),
    ...(session.sync?.conflictTitleI18n ? { conflictTitleI18n: session.sync.conflictTitleI18n } : {}),
    ...(session.scheduled ? { scheduled: { scheduleId: session.scheduled.scheduleId, name: session.scheduled.name, ...(canDeleteWithSchedule(session) ? { onlyScheduled: true as const } : {}) } } : {}),
    ...(session.approvalOverride ? { approvalOverride: session.approvalOverride } : {}),
    ...(session.runAs ? { runAs: { personId: session.runAs.personId, name: session.runAs.name } } : {}),
    ...(commentCount ? { commentCount } : {}),
    ...(queued ? { queued } : {}), ...(held ? { held } : {}), ...(compacting ? { compacting: true } : {}), ...(summarizing ? { summarizing: true } : {}),
    ...(workingSince !== undefined ? { workingSince } : {}),
    ...(delegating ? { delegating } : {}), ...(delegatingCommands ? { delegatingCommands } : {}), ...(session.importedFrom?.source === 'lair' ? { fromLair: true as const } : {}),
    ...(session.terminal ? { terminal: { state: session.terminal.state, started: session.terminal.started, doneAt: session.terminal.doneAt } } : {}) };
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
    (dst / 'lair.ts').write_text('\n'.join(text for _, _, text in EXCERPTS))
    print(f'source: {total} judged lines in {len(EXCERPTS)} excerpts match {LAIR_COMMIT} line by line')
    return dst


# ---------------------------------------------------------------- cases
# A case is one session row: queue states, turns (status, createdAt, asyncQuestions), compactions (status, kind,
# createdAt), delegations (status, mode, createdAt), attention (kind, sync), chatFolder, projectPath, parent, and parts
# (parentLive, running). Codes are README.md's tables; None is an absent field.
ISO = ['2026-12-05T01:02:03.000Z', '2026-12-05T01:02:03.001Z', '2026-12-05T01:02:03Z', '2026-12-04T23:59:59.999Z',
       '2026-12-05T01:02:03.000Z', '2025-01-01T00:00:00.000Z', '2026-12-05T01:02:03.000+09:00', '2026-12-05',
       '2026-12-05T01:02:03.0000Z', '']
# KD-1: UTF-8 byte (code-point) order vs JS UTF-16 order differ for a supplementary char against U+E000..U+FFFF
ODD = ['a', 'b', 'A', 'é', '가', '', '￿', 'ﬁ', '😀', '\U00010000', '\U0010ffff', '~', '\x7f', '\x00']


def r_stamp(r):
    x = r.random()
    if x < 0.55:
        return r.choice(ISO)
    if x < 0.85:
        s = r.choice(ISO[:4])
        k = r.randint(0, len(s))
        return s[:k] + ''.join(r.choice(ODD) for _ in range(r.randint(0, 2))) + s[k:k + r.randint(0, 3)]
    return ''.join(r.choice(ODD) for _ in range(r.randint(0, 3)))


def row(**kw):
    base = {'queue': None, 'turns': [], 'comps': None, 'delegs': None, 'attn': [], 'folder': None, 'project': '/p',
            'parent': False, 'live': False, 'running': False}
    return {**base, **kw}


def r_row(r):
    def lst(f, hi):
        return None if r.random() < 0.2 else [f() for _ in range(r.randint(0, hi))]
    turns = [{'status': r.choice([0, 1, 2, 3, 3, 4, 5, 6]), 'at': r_stamp(r),
              'q': None if r.random() < 0.5 else r.choice([0, 0, 1, 3])} for _ in range(r.randint(0, 3))]
    project = r.choice(['/p', '/p/', '', '/프로젝트', '/P', '/p😀'])
    folder = None if r.random() < 0.3 else {
        'made': r.random() < 0.7,
        'path': None if r.random() < 0.15 else r.choice([project, project, '', '/p', '/p/', '/q', project + 'x', project[:-1]])}
    return row(queue=lst(lambda: r.choice([0, 1, 1, 2]), 5), turns=turns,
               comps=lst(lambda: {'status': r.choice([0, 0, 1, 2, 3, 4]), 'kind': r.choice([0, 1]), 'at': r_stamp(r)}, 4),
               delegs=lst(lambda: {'status': r.choice([0, 0, 1, 2, 3, 4, 5, 6]), 'mode': r.choice([0, 1, 2, 2, 3, 4]),
                                   'at': r_stamp(r)}, 4),
               attn=[{'kind': r.choice(range(13)), 'sync': r.choice([None, None, 0, 1])} for _ in range(r.randint(0, 4))],
               folder=folder, project=project, parent=r.random() < 0.5, live=r.random() < 0.5, running=r.random() < 0.3)


CONTROL = [chr(k) for k in range(32)] + ['"', '\\', '\u2028', '\u2029']


def fixed_cases():
    """LMAPWXWY-T1: inputs the random generator rarely makes. A lone surrogate is not UTF-8: host-side, not made here."""
    cases = []
    run_c = lambda at, kind=0: {'status': 0, 'kind': kind, 'at': at}
    run_d = lambda at, mode=2: {'status': 0, 'mode': mode, 'at': at}
    for ch in CONTROL:
        cases += [row(turns=[{'status': 0, 'at': ch, 'q': None}], comps=[run_c(ISO[0])]),
                  row(turns=[{'status': 0, 'at': ISO[0] + ch, 'q': None}], delegs=[run_d(ISO[0])]),
                  row(comps=[run_c(ISO[0] + ch)], delegs=[run_d(ch)]),
                  row(folder={'made': True, 'path': '/p' + ch}, project='/p' + ch),
                  row(folder={'made': True, 'path': '/p' + ch}, project='/p'),
                  row(folder={'made': True, 'path': ch}, project=ch)]
    # every list empty, with each last status and with no turn
    empty = {'queue': [], 'comps': [], 'delegs': [], 'attn': []}
    cases += [row(**empty)]
    cases += [row(turns=[{'status': s, 'at': ISO[0], 'q': None}], **empty) for s in range(7)]
    # flag-only rows: every bool true with empty lists, every bool false
    on = {'folder': {'made': True, 'path': '/p'}, 'parent': True, 'live': True}
    cases += [row(turns=[{'status': 0, 'at': '', 'q': 1}], running=True, **on, **empty),
              row(turns=[{'status': 0, 'at': '', 'q': 1}], running=False, **on, **empty),
              row(folder={'made': False, 'path': None}, turns=[{'status': 3, 'at': '', 'q': 0}], **empty)]
    # equal stamps across last turn / compaction / delegation: the first wins
    t = {'status': 0, 'at': ISO[0], 'q': None}
    cases += [row(turns=[t], comps=[run_c(ISO[0])], delegs=[run_d(ISO[0])]),
              row(turns=[t], delegs=[run_d(ISO[0])]),
              row(comps=[run_c(ISO[0]), run_c(ISO[0])]),
              row(delegs=[run_d(ISO[0]), run_d(ISO[0])]),
              row(comps=[run_c(ISO[0])], delegs=[run_d(ISO[0])])]
    # a stopping last turn with an earlier / later running delegation
    cases += [row(turns=[{'status': 2, 'at': ISO[1], 'q': None}], delegs=[run_d(ISO[3], 0)]),
              row(turns=[{'status': 2, 'at': ISO[3], 'q': None}], delegs=[run_d(ISO[1], 0)]),
              row(turns=[{'status': 2, 'at': ISO[1], 'q': None}])]
    return cases


def gen_cases():
    r = random.Random(args.seed)
    cases = [row()]
    cases += [row(queue=q) for q in ([], [0], [1], [2], [1, 1], [0, 1, 2], [1, 0, 1, 1])]
    cases += [row(turns=[{'status': s, 'at': ISO[0], 'q': q}]) for s in range(7) for q in (None, 0, 2)]
    cases += [row(turns=[{'status': 0, 'at': ISO[0], 'q': 1}, {'status': 3, 'at': ISO[1], 'q': None}]),
              row(turns=[{'status': 3, 'at': ISO[0], 'q': None}, {'status': 2, 'at': ISO[1], 'q': 1}], running=True)]
    cases += [row(comps=[{'status': s, 'kind': k, 'at': ISO[1]}]) for s in range(5) for k in (0, 1)]
    cases += [row(delegs=[{'status': s, 'mode': m, 'at': ISO[1]}]) for s in range(7) for m in range(5)]
    # earliest-stamp order: every pair of sources, ties (first wins), prefixes, '' stamps
    for a in ISO:
        for b in ISO:
            cases.append(row(turns=[{'status': 0, 'at': a, 'q': None}], comps=[{'status': 0, 'kind': 0, 'at': b}]))
            cases.append(row(comps=[{'status': 0, 'kind': 1, 'at': a}, {'status': 1, 'kind': 0, 'at': ''},
                                    {'status': 0, 'kind': 0, 'at': b}],
                             delegs=[{'status': 0, 'mode': 2, 'at': b}, {'status': 0, 'mode': 0, 'at': a}]))
    for a in ODD:
        for b in ODD:
            cases.append(row(turns=[{'status': 2, 'at': 'x' + a, 'q': None}], delegs=[{'status': 0, 'mode': 1, 'at': 'x' + b}]))
    cases += [row(attn=[{'kind': k, 'sync': s}]) for k in range(13) for s in (None, 0, 1)]
    cases += [row(attn=[{'kind': 1, 'sync': None}, {'kind': 5, 'sync': None}, {'kind': 2, 'sync': None}]),
              row(attn=[{'kind': 5, 'sync': None}, {'kind': 1, 'sync': None}, {'kind': 10, 'sync': 0}])]
    for made in (False, True):
        for path in (None, '', '/p', '/p/', '/q', '/pp', '/프로젝트'):
            for project in ('/p', '', '/프로젝트'):
                cases.append(row(folder={'made': made, 'path': path}, project=project))
    cases += [row(parent=p, live=l) for p in (False, True) for l in (False, True)]
    cases += [row(turns=[{'status': 3, 'at': ISO[0], 'q': q}], running=run_) for q in (None, 0, 1) for run_ in (False, True)]
    fixed = fixed_cases()
    print(f'cases: {len(cases)} boundary + {len(fixed)} fixed + {args.random} random')
    cases += fixed
    cases += [r_row(r) for _ in range(args.random)]
    return cases


def hx(s):
    return s.encode('utf-8').hex() or '~'


def ints(v):
    return ','.join(str(x) for x in v) if v else '-'


def strs(v):
    return ','.join(hx(x) for x in v) if v else 'E'


def harness_line(cs):
    """the host's read of the session: [] for absent lists, held flags, the last turn's status / stamp / questions"""
    q, cm, dl, last = cs['queue'] or [], cs['comps'] or [], cs['delegs'] or [], (cs['turns'] or [None])[-1]
    f = cs['folder']
    return ' '.join([
        'S', ints([int(x == 1) for x in q]), ints([x['status'] for x in cm]), ints([x['kind'] for x in cm]),
        strs([x['at'] for x in cm]), ints([x['status'] for x in dl]), ints([x['mode'] for x in dl]),
        strs([x['at'] for x in dl]), str(7 if last is None else last['status']), hx('' if last is None else last['at']),
        ints([x['kind'] for x in cs['attn']]), ints([int(x['sync'] == 0) for x in cs['attn']]),
        str(int(f is not None and f['made'])), hx('' if f is None or f['path'] is None else f['path']), hx(cs['project']),
        str(int(cs['parent'])), str(int(cs['live'])), str(int(last is not None)),
        str(0 if last is None or last['q'] is None else last['q']), str(int(cs['running']))])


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
        extra = llvm_lto.bench_link_args(os.environ.get('CLANG') or os.environ.get('PRUV_CLANG') or 'clang', sol['ll'], HERE.parents[2] / 'pruvc/runtime.c', rustc=g.RUSTC)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs']).replace('@HAND@', str(HAND)))
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-3000:])
    return exe, None


def judged_cases():
    """expect = the spec judge's line (code-point stamp order); kd1 = cases where the TS line (UTF-16 order) differs"""
    cases = gen_cases()
    (WORK / 'cases.json').write_text(json.dumps(cases))
    lair = lair_copy()
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.json')], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    lines = p.stdout.split('\n')[:-1]
    assert len(lines) == len(cases), (len(lines), len(cases))
    ts, expect = zip(*(l.split('\t') for l in lines))
    kd1 = [k for k in range(len(cases)) if ts[k] != expect[k]]
    for k in kd1:   # only the stamp may differ, and only with a supplementary char in some stamp
        assert ts[k].split('|')[:6] == expect[k].split('|')[:6] and ts[k].split('|')[7] == expect[k].split('|')[7], k
        assert any(ord(ch) > 0xffff for ch in json.dumps(cases[k], ensure_ascii=False)), k
    (WORK / 'cases.txt').write_text('\n'.join(harness_line(cs) for cs in cases) + '\n')
    return cases, list(expect), kd1


def compare(exe, cases, expect, lanes=('hand', 'pruv')):
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=1200)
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
                diffs.append((lane, cs, want, res[lane]))
    return diffs, None


def run_cases(cases, expect, kd1):
    failed = False
    print(f'judge: {len(cases)} cases, {len(kd1)} KD-1 (UTF-16 vs code-point stamp order; compared to the spec judge)')
    for _, backend in LANES:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        diffs, err = compare(exe, cases, expect)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        by = {}
        for lane, _, _, _ in diffs:
            by[lane] = by.get(lane, 0) + 1
        print(f'rs/{backend}: {len(cases)} cases, {len(diffs)} unexplained differences {by}')
        for lane, cs, want, got in diffs[:10]:
            print('  DIFF', lane, str(cs)[:300], '\n    want', want[:200], '\n    got ', got[:200])
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits of root.pruv)
MUTANTS = [
    ('held_flag', '    if queue_held[k] {\n', '    if !queue_held[k] {\n'),
    ('held_as_queued', 'queued: len(queue_held) - held, held: held', 'queued: len(queue_held), held: held'),
    ('summary_not_running', '      if vec_get::<Comp>(comps, c).summary {\n        summarizing = true;\n      }\n    }\n',
     '    }\n    if vec_get::<Comp>(comps, c).summary {\n      summarizing = true;\n    }\n'),
    ('command_every_mode', '      if vec_get::<Deleg>(delegs, d).mode == DelegMode::Command {',
     '      if vec_get::<Deleg>(delegs, d).mode == vec_get::<Deleg>(delegs, d).mode {'),
    ('stopping_dropped', '      if status == TurnStatus::Running || status == TurnStatus::Stopping {',
     '      if status == TurnStatus::Running {'),
    ('tie_to_later', 'return str_cmp(a, b) < 0;', 'return str_cmp(a, b) <= 0;'),
    ('turn_order_swapped', 'return stamp_before(at, last_created_at);', 'return stamp_before(last_created_at, at);'),
    ('deleg_vs_comp', 'return stamp_before(at, vec_get::<Comp>(comps, b.index).created_at);', 'return true;'),
    ('folder_path_differs', '&& string_eq(chat_folder_path, project_path),', '&& !string_eq(chat_folder_path, project_path),'),
    ('empty_folder', 'chat_folder_made && len(chat_folder_path) > 0 && string_eq', 'chat_folder_made && string_eq'),
    ('unread_no_unknown', '|| item.kind == AttnKind::Unknown\n', '\n'),
    ('conflict_ignored', '|| (item.kind == AttnKind::Sync && item.conflict) {', '|| item.kind == AttnKind::Sync {'),
    ('early_stop_drops_asking', 'return Marks { unread: true, asking: true };', 'return Marks { unread: true, asking: false };'),
    ('open_running', 'open_question: has_open_question(has_turn, async_questions) && !running,',
     'open_question: has_open_question(has_turn, async_questions),'),
    ('parent_dead', 'parent: has_parent && parent_live,', 'parent: has_parent,'),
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
        print(f'\nrs/{backend} perf smoke (median ns per call over {args.rounds} rounds; ratio = Pruv / hand; allocs per round)')
        for (lane, n), j in rows.items():
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                print(f"  {lane[:-5]:<6} {n:<3} calls {j['calls']:<8} pruv {j['per_call_ns']:>12} hand {h['per_call_ns']:>12} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']} "
                      f"peak heap {j['peak_heap']}/{h['peak_heap']}"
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
    cases, expect, kd1 = judged_cases()
    if args.only in (None, 'cases'):
        failed |= run_cases(cases, expect, kd1)
    if args.only in (None, 'mutants'):
        failed |= run_mutants(cases, expect)
if args.only in (None, 'perf'):
    run_perf()
sys.exit(1 if failed else 0)
