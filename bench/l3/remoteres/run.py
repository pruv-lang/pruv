"""LMAP-OW remote-result differential judge, proof mutants, and performance smoke."""
import argparse
import importlib.util
import json
import random
import re
import subprocess
import sys
from pathlib import Path

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
ROOT = HERE / 'root.pruv'
HAND = HERE / 'hand/remoteres.rs'
LAIR = Path('/Users/spica4345/Projects/lair')
COMMIT = 'ebf521df'
SOURCE = 'src/backend/remote-result.ts'
OUTIMPL = 'impl Ints for sol::pruv_owned::PruvOwned<i64> { fn ints(&self) -> &[i64] { self.as_slice() } }'
ENGINE_IDS = ['codex', 'claude', 'agy', 'grok', 'opencode', 'kiro', 'qwen', 'gemini', 'copilot', 'cursor']

# The two imports (2–3) are replaced by the runtime prelude. Node erases the types.
EXCERPTS = [(1, r'''// 원격 기기로 돌려주는 응답에서 임시 대화와 Codex 격리 복구 명령을 거르는 함수들(service.ts 에서 꺼냄).
'''), (4, r'''
/** 다른 컴퓨터로 가는 엔진 상태에서 Codex 격리 복구 명령(sandbox.commands)을 뺀 복사본. 원본은 바꾸지 않고, 뺄 것이 없으면 그대로 돌려준다. */
export function withoutSandboxCommands<T extends { engine?: EngineInfo; engines?: Record<EngineId, EngineInfo> }>(state: T): T {
  const strip = (info: EngineInfo | undefined): EngineInfo | undefined => {
    if (!info?.sandbox || !('commands' in info.sandbox)) return info;
    const { commands: _commands, ...sandbox } = info.sandbox;
    return { ...info, sandbox };
  };
  let next = state;
  if (state.engines && typeof state.engines === 'object' && !Array.isArray(state.engines)) {
    const engines = Object.fromEntries(Object.entries(state.engines).map(([id, info]) => [id, strip(info)])) as Record<EngineId, EngineInfo>;
    next = { ...next, engines };
  }
  if (state.engine && typeof state.engine === 'object') next = { ...next, engine: strip(state.engine) };
  return next;
}

/**
 * 폰에 보내는 엔진 목록(remote-meta)에서 꺼진 엔진을 뺀다(docs/notes/engine-switch-2026-11-06.md 설계 5번). 폰 와이어 형식은 그대로고 목록이 짧아질 뿐이다.
 * 목록은 '새로 고를 수 있는 엔진'이라 켜진 엔진만 싣는다. 폰은 기존 대화의 엔진 이름을 폰 계약의 엔진 id 로 표시할 수 있다.
 */
export function phoneEngines(engines: Record<EngineId, EngineInfo>, enabled: EngineEnabled): Record<EngineId, EngineInfo> {
  // 설치·업데이트가 도는 엔진은 꺼졌어도 남겨 폰이 그 작업을 취소할 수 있게 한다(engine.updateCancel 이 이 목록에서 작업 번호를 찾는다).
  return Object.fromEntries(ENGINE_IDS.filter(id => enabled[id] || engines[id]?.install).map(id => [id, engines[id]])) as Record<EngineId, EngineInfo>;
}

/**
 * 원격에 돌려주는 값이 화면 상태면 임시 대화를 통째로 뺀다: 대화 목록·선택한 대화 본문·초안·확인할 일·그 대화 작업 폴더 상태.
 * 소식 수·실행 중 수는 화면이 이 목록과 확인할 일에서 세므로 따로 빼지 않아도 된다. 화면 상태가 아닌 값은 그대로 둔다.
 */
export function forRemote(result: AppRequestResult, deps: { isTemporary(id: string): boolean; sessions(): Iterable<Session> }): AppRequestResult {
  let state = result as Partial<Snapshot> | null;
  if (!state || typeof state !== 'object' || Array.isArray(state)) return result;
  state = withoutSandboxCommands(state);
  // 기계 자원 보기 자세히 결과: 임시 대화의 줄(대화 줄·위임 줄)은 제목·번호가 새지 않게 뺀다. rows 가 없으면 그대로다.
  const resourceRows = (state as { rows?: unknown }).rows;
  if (Array.isArray(resourceRows)) {
    const kept = resourceRows.filter((row: { sessionId?: unknown } | null) => { const id = row?.sessionId; return typeof id !== 'string' || !deps.isTemporary(id); });
    if (kept.length !== resourceRows.length) state = { ...state, rows: kept } as Partial<Snapshot>;
  }
  const firstLink = state.firstRun?.firstRequest;
  if (firstLink && deps.isTemporary(firstLink.sessionId)) state = { ...state, firstRun: { ...state.firstRun!, firstRequest: null } };
  const hasList = Array.isArray(state.sessions);
  const hiddenSelected = Boolean(state.session?.temporary);
  if (!hasList && !hiddenSelected) return state === result ? result : state as AppRequestResult;
  const next = { ...state } as Partial<Snapshot> & Record<string, unknown>;
  if (hiddenSelected) {
    next.session = null; next.draft = null;
    for (const key of ['olderTurns', 'directDelegations', 'usage', 'sessionLockReason', 'sessionRelocatable', 'handoffPlan', 'steerable', 'sessionRun']) delete next[key];
  }
  if (hasList) {
    const hidden = new Set(state.sessions!.filter(row => row.temporary).map(row => row.id));
    const keptPaths = new Set<string>(state.sessions!.filter(row => !row.temporary).map(row => row.projectPath));
    next.sessions = state.sessions!.filter(row => !row.temporary);
    if (Array.isArray(state.attention)) next.attention = state.attention.filter(item => !hidden.has(item.sessionId));
    // 임시 대화만 쓰는 작업 폴더의 상태는 뺀다. 프로젝트·정리 폴더·앱 작업 폴더가 가리키는 것은 남긴다.
    if (state.folderStatus && hidden.size) {
      const shared = new Set<string>([state.workspace?.path ?? '', ...(state.projects ?? []).map(project => project.path),
        ...(state.folders ?? []).flatMap(folder => folder.path ? [folder.path] : []), ...keptPaths]);
      const tempOnly = [...deps.sessions()].filter(session => session.temporary).map(session => session.projectPath).filter(path => !shared.has(path));
      if (tempOnly.length) next.folderStatus = Object.fromEntries(Object.entries(state.folderStatus).filter(([path]) => !tempOnly.includes(path)));
    }
  }
  return next as AppRequestResult;
}
''')]


def lair_copy(directory):
    orig = ((directory / SOURCE).read_text(encoding='utf-8') if directory else
            subprocess.run(['git', '-C', str(LAIR), 'show', f'{COMMIT}:{SOURCE}'],
                           check=True, capture_output=True, encoding='utf-8').stdout)
    source_lines = orig.split('\n')
    for start, excerpt in EXCERPTS:
        for i, line in enumerate(excerpt.split('\n')[:-1], start):
            if i > len(source_lines) or line != source_lines[i - 1]:
                raise ValueError(f'{SOURCE}:{i} differs from {COMMIT}')
    dst = WORK / 'lair'
    dst.mkdir(exist_ok=True)
    prelude = f'const ENGINE_IDS = {json.dumps(ENGINE_IDS)};\n'
    (dst / 'lair.ts').write_text(prelude + ''.join(t for _, t in EXCERPTS), encoding='utf-8')
    return dst


def session(id_, path, temporary):
    return {'id': id_, 'projectPath': path, 'temporary': temporary}


def fixture(**fields):
    return {
        'rows': [], 'all': [], 'resource': [], 'attention': [], 'first': None,
        'selected': False, 'workspace': None, 'projects': [], 'folders': [], 'status': [],
        'enabled': [False] * len(ENGINE_IDS), 'install': [False] * len(ENGINE_IDS), 'sandbox': [0, 0],
        **fields,
    }


def gen_cases(seed, size):
    visible = session('visible', '/kept', False)
    hidden = session('hidden', '/hidden', True)
    mounted = [
        session(f'mount-{i}', path, True)
        for i, path in enumerate(['/root', '/project', '/folder', '/kept', '/hidden', '', '/한😀', '/한😀'])
    ]
    cases = [
        fixture(rows=rows, selected=selected, all=[hidden], first='hidden',
                resource=['hidden', 'visible', None, 4, {}, False], attention=['hidden', 'visible'],
                status=['/hidden'], sandbox=[2, 1])
        for rows in (None, [], [visible, hidden])
        for selected in (False, True)
    ]
    cases += [
        fixture(rows=[hidden, visible, session('another', '/kept', False)], all=[hidden, *mounted],
                attention=['hidden', 'visible', 'hidden', 'unknown'], first='visible',
                workspace='/root', projects=['/project', '/project'], folders=['', '/folder'],
                status=['/root', '/project', '/folder', '/kept', '/hidden', '', '/한😀', '/한', '2', '1'],
                enabled=[True, False, False, True] + [False] * 6,
                install=[False, True, False, True] + [False] * 6, sandbox=[1, 2]),
        fixture(rows=[hidden], all=[hidden, session('empty', '', True)], status=['', '/hidden']),
        fixture(rows=[hidden], all=[], status=['', '/hidden']),
        fixture(rows=[visible], all=[hidden], status=['/hidden']),
        fixture(),
    ]
    rng = random.Random(seed)
    paths = ['', '/root', '/root/', '/ROOT', '/project', '/폴더', '/😀', '/é', '/e\u0301', '2', '__proto__']
    ids = ['', 'a', 'b', '가', '😀', 'missing']
    for _ in range(size):
        all_sessions = [session(id_, rng.choice(paths), bool(rng.getrandbits(1))) for id_ in ids[:-1]]
        cases.append(fixture(
            rows=None if rng.random() < .25 else rng.sample(all_sessions, rng.randrange(len(ids))),
            all=all_sessions, resource=rng.choices(ids + [None, 2, {}, False], k=rng.randrange(9)),
            attention=rng.choices(ids, k=rng.randrange(9)), first=rng.choice(ids + [None]),
            selected=bool(rng.getrandbits(1)), workspace=rng.choice(paths + [None]),
            projects=rng.choices(paths, k=rng.randrange(5)), folders=rng.choices(paths, k=rng.randrange(5)),
            status=rng.choices(paths, k=rng.randrange(12)),
            enabled=[bool(rng.getrandbits(1)) for _ in ENGINE_IDS],
            install=[bool(rng.getrandbits(1)) for _ in ENGINE_IDS],
            sandbox=[rng.randrange(3), rng.randrange(3)],
        ))
    return cases


def check_structure():
    pattern = re.compile(r'^(?:pub )?fn (\w+)', re.M)
    pruv, hand = (pattern.findall(path.read_text()) for path in (ROOT, HAND))
    if pruv != hand or not pruv:
        raise ValueError(f'function order differs: {pruv} != {hand}')
    print(f'structure diff 0 ({len(pruv)} functions)')


def judge(args):
    fixtures = gen_cases(args.seed, args.random)
    source = WORK / 'cases.json'
    source.write_text(json.dumps(fixtures), encoding='utf-8')
    output = subprocess.check_output(
        ['node', str(HERE / 'judge.mjs'), str(lair_copy(args.lair_copy)), str(source)],
        encoding='utf-8', timeout=120,
    ).splitlines()
    if len(output) != len(fixtures):
        raise ValueError('judge returned the wrong number of cases')
    wire, expected = zip(*(line.split('\t') for line in output))
    (WORK / 'cases.txt').write_text('\n'.join(wire) + '\n', encoding='utf-8')
    return expected


MUTANTS = [
    ('negate_temporary', 'if temporary[i] == 0 {', 'if temporary[i] != 0 {'),
    ('drop_hidden', 'if len(hidden) == 0 || !set_contains::<ref str>(excluded, vec_get::<String>(items, i)) {',
     'if true {'),
    ('missing_workspace', 'let _added: bool = set_insert::<ref str>(inout excluded, vec_get::<String>(shared, j));',
     'if j > 0 { let _added: bool = set_insert::<ref str>(inout excluded, vec_get::<String>(shared, j)); }'),
    ('index_off_by_one', 'if temporary[i] == 0 {\n      out = vec_push::<i64>(move out, i);',
     'if temporary[i] == 0 {\n      out = vec_push::<i64>(move out, i + 1);'),
    ('enabled_install_mixup', 'return enabled || has_install;', 'return enabled || enabled;'),
]


class Rejected(Exception):
    pass


def build(g, compiler, backend, label, root=ROOT):
    out = WORK / label
    out.mkdir(parents=True, exist_ok=True)
    manifest = out / 'pruv.json'
    manifest.write_text((HERE / 'pruv.json').read_text())
    local_root = out / 'root.pruv'
    local_root.write_text(root.read_text())
    result = g.compile_pruv(compiler, str(local_root), str(out), backend, ['--manifest', str(manifest)])
    if result['rc']:
        if result['rc'] > 0 and any(error.get('code') for error in result['errors']):
            raise Rejected(result['errors'])
        raise RuntimeError(result['stderr'])
    extra = []
    if result['ll']:
        extra, error = g.build_llvm_objects(result['ll'], 'remoteres', str(out))
        if error:
            raise RuntimeError(error)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', result['rs']).replace('@HAND@', str(HAND))
                      .replace('@OUTIMPL@', OUTIMPL if result['ll'] else ''))
    executable = out / 'runner'
    subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(executable), *extra], check=True)
    return executable


def differences(exe, expected, mutant=False):
    proc = subprocess.run([exe, 'cases', WORK / 'cases.txt'], capture_output=True,
                          encoding='utf-8', timeout=120)
    if proc.returncode:
        if mutant and 'index out of bounds' in proc.stderr:
            return [(len(proc.stdout.splitlines()), 'pruv', 'valid index', 'index out of bounds')]
        raise RuntimeError(proc.stderr)
    lines = proc.stdout.splitlines()
    if len(lines) != len(expected):
        raise ValueError('harness returned the wrong number of cases')
    diffs = []
    for i, (line, want) in enumerate(zip(lines, expected)):
        hand, pruv = line.split('\t')
        for lane, got in (('hand', hand), ('pruv', pruv)):
            if got != want:
                if mutant and lane == 'hand':
                    raise ValueError(f'hand changed on mutant case {i}')
                diffs.append((i, lane, want, got))
    return diffs


def run_mutants(g, compiler, backend, expected):
    original = ROOT.read_text()
    survived = False
    for name, old, new in MUTANTS:
        if original.count(old) != 1:
            raise ValueError(f'{name}: target is not unique')
        label = f'{compiler}_{backend}/mutants/{name}'
        source = WORK / label / 'mutation.pruv'
        source.parent.mkdir(parents=True, exist_ok=True)
        source.write_text(original.replace(old, new))
        try:
            exe = build(g, compiler, backend, label, source)
        except Rejected as error:
            print(f'{name}: rejected ({error.args[0][0].get("code")})')
            continue
        killed = bool(differences(exe, expected, mutant=True))
        print(f'{name}: {"killed" if killed else "SURVIVED"}')
        survived |= not killed
    return survived


def run_perf(exe, rounds, cells):
    failed = False
    for cell in cells:
        output = subprocess.check_output([exe, 'perf', str(rounds), cell], encoding='utf-8', timeout=600)
        rows = {row['lane']: row for row in map(json.loads, output.splitlines())}
        for lane, pruv in rows.items():
            if lane.endswith('_pruv'):
                hand = rows[lane[:-5] + '_hand']
                ratio = pruv['median_ns'] / max(1, hand['median_ns'])
                matches = pruv['check'] == hand['check']
                failed |= not matches
                print(f'{cell:4} {lane[:-5]:16} {hand["per_call_ns"]:10.2f} ns hand  '
                      f'{pruv["per_call_ns"]:10.2f} ns pruv  ratio {ratio:.3f}  '
                      f'allocs/round {hand["allocs_per_round"]}/{pruv["allocs_per_round"]}'
                      f'{" CHECK MISMATCH" if not matches else ""}')
    return failed


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--only', choices=['cases', 'mutants', 'perf'])
    parser.add_argument('--seed', type=int, default=1)
    parser.add_argument('--random', type=int, default=4000)
    parser.add_argument('--rounds', type=int, default=5)
    parser.add_argument('--cells', default='M,L,tiny')
    parser.add_argument('--lair-copy', type=Path)
    args = parser.parse_args()
    cells = args.cells.split(',')
    if args.random < 0 or args.rounds < 1 or any(cell not in {'M', 'L', 'tiny'} for cell in cells):
        parser.error('use --random >= 0, --rounds >= 1 and --cells selected from M,L,tiny')
    check_structure()
    WORK.mkdir(exist_ok=True)
    expected = judge(args) if args.only != 'perf' else None
    spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
    common = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(common)
    g, _ = common.configure(WORK)
    failed = False
    for compiler, backend in common.PAIRS:
        print(f'{compiler}/{backend}', flush=True)
        try:
            exe = build(g, compiler, backend, f'{compiler}_{backend}')
            if expected is not None:
                diffs = differences(exe, expected)
                print(f'{len(expected)} cases, {len(diffs)} unexplained differences')
                for diff in diffs[:10]:
                    print(diff)
                failed |= bool(diffs)
                if not diffs and args.only in (None, 'mutants'):
                    failed |= run_mutants(g, compiler, backend, expected)
            if args.only in (None, 'perf'):
                failed |= run_perf(exe, args.rounds, cells)
        except (Rejected, RuntimeError, ValueError, OSError, subprocess.SubprocessError) as error:
            print(f'{compiler}/{backend}: {error}', file=sys.stderr)
            failed = True
    return int(failed)


if __name__ == '__main__':
    sys.exit(main())
