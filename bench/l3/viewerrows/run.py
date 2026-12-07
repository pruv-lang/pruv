"""Check Lair viewer rows against hand Rust and Pruv on the Rust and LLVM backends."""
import argparse
from collections import Counter
import importlib.util
from itertools import product
import json
import os
from pathlib import Path
import random
import re
import subprocess
import sys
from tempfile import TemporaryDirectory

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
LAIR = Path.home() / 'Projects/lair'
COMMIT = '8bd72631'
SOURCE = 'src/renderer/panels/viewer.ts'
ROOT = HERE / 'root.pruv'
MANIFEST = HERE / 'pruv.json'
HAND = HERE / 'hand/viewerrows.rs'
CELLS = ('M', 'L', 'editor_row')
EXCERPTS = [
    (462, """function viewerInfoOf(tab: FileTab | undefined): ViewerTabInfo | null {
  if (!tab) return null;
  const info: ViewerTabInfo = { key: tab.key, active: preview.tabs[preview.active] === tab, count: preview.tabs.length };
  if (tab.temp) info.temp = true;
  if (tab.tool || tab.source) return info;
  info.name = tab.name;
  const context = tab.context;
  if (canJumpToMessage(context)) info.jump = () => jumpToMessage(context);
  const project = tab.project;
  if (info.active && preview.editor && preview.editorTab === tab && preview.editor.writable() && preview.editor.dirty()) info.editorSave = true;
  if (info.active && preview.target && !project) info.save = { busy: saveBlocked() };
  if (project) {
    info.file = {
      folder: project.folder,
      path: project.rel,
      abs: joinFolder(project.folder, project.rel),
      source: 'files',
      target: tab.target ?? { workspacePath: joinFolder(project.folder, project.rel) },
      line: () => (preview.tabs[preview.active] === tab ? preview.editor?.line() ?? project.line : project.line),
      attach: { block: attachBlockReason(project), busy: app.backendUnavailable || app.restarting },
    };
  } else if (outsideMoreShown(tab) && tab.path) {
    info.file = { folder: '', path: tab.path, abs: tab.path, source: 'path', target: tab.target, line: () => undefined };
  }
  return info;
}

/** 탭 줄의 index 번째 탭. 없으면 null. */
export function viewerTabInfo(index: number): ViewerTabInfo | null {
  return app.panel === 'file' ? viewerInfoOf(preview.tabs[index]) : null;
}

/** 앞에 둔 파일 탭(미리보기 본문 메뉴가 쓴다). 글 보기·탭 없음이면 null. */
export function shownViewerInfo(): ViewerTabInfo | null {
  return app.panel === 'file' && preview.active >= 0 ? viewerInfoOf(preview.tabs[preview.active]) : null;
}

/** 지금 열린 파일 보기 탭 수(AI 화면 명령이 패널을 바꾸기 전에 탭이 사라지는지 본다). */
export function viewerTabCount(): number { return preview.tabs.length; }

/** AI 화면 명령이 읽는 파일 보기 탭 한 줄. label 은 프로젝트 파일이면 작업 폴더 기준 경로, 아니면 탭 이름이다. */
export interface ViewerTabRow { key: string; kind: 'file' | 'tool' | 'source' | 'preview'; label: string; active: boolean; dirty: boolean; temp: boolean }

const kindOfTab = (tab: FileTab): ViewerTabRow['kind'] => (tab.tool ? 'tool' : tab.source ? 'source' : tab.project ? 'file' : 'preview');
const labelOfTab = (tab: FileTab): string => (tab.tool ? toolLabel(tab) : tab.project?.rel ?? tab.path ?? tab.name);

/** 파일 보기 탭 목록(메모리 상태만 읽는다). */
export function viewerTabRows(): ViewerTabRow[] {
  return preview.tabs.map((tab, index) => ({
    key: tab.key,
    kind: kindOfTab(tab),
    label: labelOfTab(tab),
    active: index === preview.active,
    dirty: tab.dirty === true,
    temp: tab.temp === true,
  }));
}

"""),
    (533, """function editorRowOf(tab: FileTab, active: boolean): ActiveEditorRow {
  const doc = active ? currentDoc() : undefined;
  // 뒤 탭은 읽어 그릴 때 탭에 남긴 실제 보기(docView)를 쓴다. 한 번도 읽지 않은 탭(되살린 뒤 탭 등)만 showProjectText 와 같은 textDoc 판정으로 추정한다.
  const guess = !active && !tab.docView && tab.project && projectOpensAsText(tab.project.rel) ? textDoc(-1, tab.name, '') : undefined;
  if (guess && (guess.markdown || guess.html) && tab.mode) guess.mode = tab.mode;
  const known = doc ? { mode: doc.mode, modes: docModesOf(doc) } : !active && tab.docView ? tab.docView : guess ? { mode: guess.mode, modes: docModesOf(guess) } : undefined;
  const project = tab.project;
  return {
    key: tab.key, kind: kindOfTab(tab), label: labelOfTab(tab), ...(project ? { folder: project.folder, rel: project.rel, abs: tab.path ?? joinFolder(project.folder, project.rel) } : {}),
    mode: known?.mode ?? 'code', modes: known ? [...known.modes] : [], temp: tab.temp === true, dirty: tab.dirty === true,
    active, locked: projectTabLocked(tab),
    editor: active && preview.editor && preview.editorTab === tab ? preview.editor : null,
  };
}
"""),
]

MUTANTS = [
    ('source_not_early', 'if tab.tool || tab.source {', 'if tab.tool {'),
    ('save_background', 'save_code(active && view.preview_target && !tab.project, view.save_blocked),\n        file: file,',
     'save_code(view.preview_target && !tab.project, view.save_blocked),\n        file: file,'),
    ('target_no_fallback', 'if file == 1 { return 2; }', 'if file == 1 { return 0; }'),
    ('line_background', 'if is_front && has_editor_line {', 'if has_editor_line {'),
    ('source_over_tool', 'if tool { return 1; }\n    if source { return 2; }',
     'if source { return 2; }\n    if tool { return 1; }'),
    ('rows_all_inactive', 'active: index == active_index,', 'active: false,'),
    ('background_ignores_view', 'if !f.active && f.has_doc_view { return 2; }',
     'if f.active && f.has_doc_view { return 2; }'),
    ('html_no_mode_override', 'if (f.guess_markdown || f.guess_html) && f.has_tab_mode {',
     'if f.guess_markdown && f.has_tab_mode {'),
]


def module_at(path):
    spec = importlib.util.spec_from_file_location(path.stem, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def checked(cmd, **kwargs):
    p = subprocess.run([str(x) for x in cmd], text=True, capture_output=True, timeout=1800, **kwargs)
    if p.returncode:
        raise RuntimeError(f'{cmd[0]} exit {p.returncode}\n{(p.stderr or p.stdout)[-3000:]}')
    return p.stdout


def lair_copy(directory, work):
    if directory:
        source = (directory / SOURCE).read_text(encoding='utf-8')
    else:
        source = checked(['git', '-C', LAIR, 'show', f'{COMMIT}:{SOURCE}'])
    source = source.splitlines()
    for first, excerpt in EXCERPTS:
        lines = excerpt.splitlines()
        for number, want in enumerate(lines, first):
            got = source[number - 1] if number <= len(source) else None
            if want != got:
                raise RuntimeError(f'{SOURCE}:{number}\n  judged {want!r}\n  source {got!r}')
    (work / 'lair.ts').write_text('\n'.join(text for _, text in EXCERPTS) + '\nexport { editorRowOf };\n',
                                  encoding='utf-8')
    print(f'source: {sum(len(text.splitlines()) for _, text in EXCERPTS)} exact Lair lines at {COMMIT}')


def structure():
    def names(path):
        return re.findall(r'^(?:pub )?fn (\w+)\(', path.read_text(), re.M)

    hand, pruv = names(HAND), names(ROOT)
    if hand != pruv or not hand:
        raise RuntimeError(f'structure mismatch: hand={hand}, Pruv={pruv}')
    print(f'structure: {len(hand)} functions in identical order (diff 0)')


def gen_cases(seed, count):
    rng = random.Random(seed)

    # Every tab/view mask in both front and background contexts. The fake binds
    # editor_is_tab separately for each of viewerTabInfo and shownViewerInfo.
    for tab, view, active in product(range(256), range(256), (0, 1)):
        yield ('I', 1, 0, active, 2, tab, view, (tab ^ view) & 1)
    for panel, size, active, index in product(range(2), (0, 1, 3), (-1, 0, 2, 3), (-1, 0, 1, 3)):
        yield ('I', panel, index, active, size, 248, 255, 0)
    for size in (0, 1, 3):
        yield ('I', 1, size, size, size, 0, 0, 0)
    for front, editor, has_line, project in product(range(2), repeat=4):
        for e, p in ((0, 19), (23, 0), (-1, -2)):
            yield ('L', front, has_line, e, project, p, editor)
    for active in (-1, 0, 64, 127, 128):
        yield ('R', active, *range(128))
        yield ('R', active)
    yield ('R', 9999, *(k % 128 for k in range(10000)))

    # Sweep all editor flags with independent seeded mode codes and pin
    # every mode combination at each reachable source of modes.
    for mask in range(65536):
        yield ('E', mask, *(rng.randrange(3) for _ in range(4)), rng.randrange(2))
    for mask in (0, 3, 4, 24, 24 | 128, 24 | 32 | 128, 24 | 64 | 128, 24 | 32 | 64 | 128):
        for modes in product(range(3), repeat=4):
            yield ('E', mask | 1024, *modes, 1)

    for _ in range(count):
        size = rng.randrange(21)
        yield ('I', rng.randrange(2), rng.randint(-1, size), rng.randint(-1, size), size,
               rng.randrange(256), rng.randrange(256), rng.randrange(2))
        yield ('R', rng.randint(-1, size), *(rng.randrange(128) for _ in range(size)))


def judged_cases(args, work):
    lair_copy(args.lair_copy, work)
    cases = list(gen_cases(args.seed, args.random))
    data = work / 'cases.json'
    data.write_text(json.dumps(cases), encoding='utf-8')
    expect = checked(['node', HERE / 'judge.mjs', work, data]).splitlines()
    if len(expect) != len(cases):
        raise RuntimeError(f'Node produced {len(expect)} outputs for {len(cases)} cases')
    payload = work / 'cases.txt'
    payload.write_text(''.join(' '.join(map(str, c)) + '\n' for c in cases), encoding='utf-8')
    print(f'node exit 0: {len(cases)} cases {dict(Counter(c[0] for c in cases))}')
    return cases, payload, expect


def build(g, backend, work, root=ROOT):
    work.mkdir(exist_ok=True)
    manifest = MANIFEST
    if root != ROOT:
        manifest = root.parent / 'pruv.json'
        manifest.write_text(MANIFEST.read_text())
    result = g.compile_pruv('rs', str(root), str(work), backend, ['--manifest', str(manifest)], wall=60)
    if result['rc']:
        return None, result
    extra = []
    if result['ll']:
        extra, err = g.build_llvm_objects(result['ll'], 'viewerrows', str(work))
        if err:
            raise RuntimeError(err)
        extra += ['--cfg', 'pruv_llvm']
    harness = work / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', result['rs']).replace('@HAND@', str(HAND)))
    runner = work / 'runner'
    checked([g.RUSTC, '-O', '--edition', '2021', harness, '-o', runner, *extra], cwd=work)
    return runner, None


def compare(runner, cases, payload, expect, lanes):
    got = checked([runner, 'cases', payload]).splitlines()
    if len(got) != len(expect):
        raise RuntimeError(f'harness produced {len(got)} outputs for {len(expect)} cases')
    differences = Counter()
    for case, want, actual in zip(cases, expect, got):
        hand, pruv = actual.split('\t')
        for lane, value in [('hand', hand), ('pruv', pruv)]:
            if lane in lanes and value != want:
                if not differences[lane]:
                    print(f'  {lane}: {case!r}\n    expected {want}\n    got      {value}')
                differences[lane] += 1
    return differences


def run_mutants(g, work, data):
    source = ROOT.read_text()
    killed = 0
    for name, old, new in MUTANTS:
        if source.count(old) != 1:
            raise RuntimeError(f'{name}: mutation must match exactly once')
        out = work / name
        out.mkdir()
        root = out / 'root.pruv'
        root.write_text(source.replace(old, new, 1))
        runner, err = build(g, 'rust', out, root)
        if err:
            errors = err['errors']
            verified = bool(errors) and all(e.get('stage') == 'verify' for e in errors)
            verdict = 'killed by verifier' if verified else 'invalid mutant'
            print(f'{name}: {verdict}, compiler exit {err["rc"]}: {errors or err["stderr"]}')
            killed += verified
        else:
            diffs = compare(runner, *data, lanes=('pruv',))
            print(f'{name}: {"killed by judge" if diffs else "survived"}, {diffs["pruv"]} mismatches')
            killed += bool(diffs)
    print(f'mutants: {killed}/{len(MUTANTS)} killed')
    return killed == len(MUTANTS)


def perf_report(runner, backend, cells, args):
    reps = {}
    for cell in cells:
        for k in range(args.k):
            # hand and Pruv alternate, the first lane flips every repetition (one process per lane so RSS is per lane)
            for lane in (('hand', 'pruv') if k % 2 == 0 else ('pruv', 'hand')):
                out = checked([runner, 'perf', args.rounds, cell, lane])
                for line in out.splitlines():
                    j = json.loads(line)
                    reps.setdefault((j['lane'], j['n']), []).append(j)
    rows = {}
    for key, js in reps.items():
        by_t = sorted(js, key=lambda j: j.get('median_ns', j.get('max_rss_raw', 0)))
        rows[key] = dict(by_t[len(by_t) // 2])
        if 'max_rss_raw' in rows[key]:
            rows[key]['max_rss_raw'] = max(j['max_rss_raw'] for j in js)
    print(f'rs/{backend}: perf median over K={args.k} alternating repetitions of {args.rounds} rounds (ratio = Pruv / hand; allocs per round; peak heap bytes; RSS raw)')
    for (lane, n), j in rows.items():
        if lane != 'pruv' and lane != 'rss_pruv':
            continue
        h = rows[('rss_hand' if lane == 'rss_pruv' else 'hand', n)]
        if lane == 'rss_pruv':
            print(f"  rss {n:<12} pruv {j['max_rss_raw']:>12} hand {h['max_rss_raw']:>12} ratio {j['max_rss_raw'] / max(h['max_rss_raw'], 1):6.3f}")
        else:
            print(f"  {n:<12} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} "
                  f"allocs {j['allocs_per_round']}/{h['allocs_per_round']} heap {j['peak_heap_bytes']}/{h['peak_heap_bytes']}"
                  f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}")


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument('--only', choices=('cases', 'mutants', 'perf'))
    ap.add_argument('--lair-copy', type=Path, help=f'folder holding {SOURCE} at {COMMIT}')
    ap.add_argument('--seed', type=int, default=1)
    ap.add_argument('--random', type=int, default=1000, help='number of random info and row cases each')
    ap.add_argument('--rounds', type=int, default=5)
    ap.add_argument('--k', type=int, default=3, help='perf repetitions (alternating hand/Pruv processes)')
    ap.add_argument('--cells', default=','.join(CELLS), help='comma-separated M,L,editor_row')
    args = ap.parse_args()
    cells = args.cells.split(',')
    if args.rounds < 1 or args.random < 0 or any(cell not in CELLS for cell in cells):
        ap.error('require positive rounds, nonnegative random count, and cells M,L,editor_row')

    structure()
    with TemporaryDirectory(dir=HERE, prefix='.viewerrows-') as directory:
        work = Path(directory)
        cargo_target = work / 'cargo-target'
        cargo_target.mkdir()
        os.environ.update(TMPDIR=directory, CARGO_TARGET_DIR=str(cargo_target))
        common = module_at(HERE.parent / 'supervisor/common.py')
        g, _ = common.configure(work)
        data = judged_cases(args, work) if args.only != 'perf' else None
        success = True
        rust_baseline = False
        for _, backend in common.PAIRS:
            if args.only == 'mutants' and backend != 'rust':
                continue
            try:
                runner, err = build(g, backend, work / backend)
                if err:
                    print(f'rs/{backend}: compiler exit {err["rc"]}: {err["errors"] or err["stderr"]}')
                    success = False
                    continue
                print(f'rs/{backend}: compiler and rustc exit 0')
                if data:
                    diffs = compare(runner, *data, lanes=('hand', 'pruv'))
                    print(f'rs/{backend}: harness exit 0, {len(data[0])} cases per lane, {sum(diffs.values())} differences')
                    success &= not diffs
                    if backend == 'rust':
                        rust_baseline = not diffs
                if args.only in (None, 'perf'):
                    perf_report(runner, backend, cells, args)
            except RuntimeError as exc:
                print(f'rs/{backend}: {exc}', file=sys.stderr)
                success = False
        if args.only in (None, 'mutants'):
            if not rust_baseline:
                print('mutants skipped: rs/rust baseline did not pass')
                success = False
            else:
                success &= run_mutants(g, work, data)
        return int(not success)


if __name__ == '__main__':
    try:
        sys.exit(main())
    except (OSError, RuntimeError, subprocess.TimeoutExpired) as exc:
        sys.exit(str(exc))
