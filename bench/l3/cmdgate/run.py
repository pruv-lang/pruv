"""Compare the Lair command gates and engine label codes with Rust and Pruv."""
import sys
sys.dont_write_bytecode = True

import argparse
import hashlib
import importlib.util
import json
import random
import re
import subprocess
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
LAIR = Path('/Users/spica4345/Projects/lair')
LAIR_COMMIT = '8bd72631'
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/cmdgate.rs'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec)
spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['structure', 'cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=400)
ap.add_argument('--rounds', type=int, default=5)
ap.add_argument('--cells', default='M,L')
ap.add_argument('--lair-copy', type=Path, help='folder holding the original src/ files at 8bd72631')
args = ap.parse_args()
if args.random < 0:
    ap.error('--random must be nonnegative')
if args.rounds <= 0 or any(cell not in ('M', 'L') for cell in args.cells.split(',')):
    ap.error('--rounds must be positive and --cells must contain M or L')

WHOLE = ('src/shared/commands.ts', 348, 'd0b6009b71ae9a3f82177085ccee84f595c91451d94422a4edb33afb7720f2ca')
# Exact source lines, with upstream non-ASCII comments escaped.
EXCERPTS = {
    'gates.ts': ('src/renderer/command-handlers.ts', {
        75: "const WEB_ONLY_BOARD_COMMANDS: ReadonlySet<CommandId> = new Set<CommandId>(['board-capture-lair-area', 'board-capture-lair-screen', 'board-record-web']);",
        93: "export function commandUsableHere(id: CommandId): boolean {",
        94: "  const info = COMMAND_INFO[id];",
        95: "  if (isWebClient() && !info.web) return false;",
        96: "  // \uc6f9 \uc804\uc6a9 \ucea1\ucc98\ubcf4\ub4dc \uba85\ub839\uc740 \ub370\uc2a4\ud06c\ud1b1 \uc124\uc815 \ud45c\u00b7\ud314\ub808\ud2b8\uc5d0 \ub450\uc9c0 \uc54a\ub294\ub2e4(\ucc98\ub9ac\ud45c visible \uc740 \uc774 \ud45c\ub97c \uac70\ub974\uc9c0 \uc54a\ub294\ub2e4).",
        97: "  if (!isWebClient() && WEB_ONLY_BOARD_COMMANDS.has(id)) return false;",
        98: "  const mode = window.lair?.remote?.mode === 'remote' ? 'remote' : 'local';",
        99: "  // \uc190\ub2d8 \ubaa8\ub4dc\uc5d0\uc11c \uc228\uae30\ub294 \uba85\ub839\uc740 \uc571 \uba54\ub274\uc640 \uac19\uc740 \ud45c \uce78(guestHidden)\uc744 \uc77d\ub294\ub2e4.",
        100: "  if (mode === 'remote' && info.guestHidden === true) return false;",
        101: "  const here = menuCommandIds(mode);",
        102: "  if (info.runs === 'main') return here.has(id);",
        103: "  return here.has(id) || !menuCommandIds(mode === 'remote' ? 'local' : 'remote').has(id);",
        104: "}",
        111: "export function needsWorkspace(id: CommandId): boolean {",
        112: "  // \ud314\ub808\ud2b8 \uc5f4\uae30\u00b7\ub2eb\uae30\ub294 \uc124\uc815 \ubcf4\uae30 \uc704\uc5d0\uc11c\ub3c4 \uc124\uc815\uc744 \ub5a0\ub098\uc9c0 \uc54a\uace0 \ud314\ub808\ud2b8\ub9cc \uc5f0\ub2e4.",
        113: "  // \ud1b5\ud569 \ub9c8\uc774\ud06c\ub294 \uc9c0\uae08 \ud654\uba74\uc758 \ucd08\uc810 \uce78\uc5d0\uc11c \ubc14\ub85c \ucc98\ub9ac\ud55c\ub2e4(\uc124\uc815\uc744 \ub5a0\ub098\uc9c0 \uc54a\ub294\ub2e4).",
        114: "  if (id === 'close-tab' || id === 'command-palette' || id === 'dictation') return false;",
        115: "  const group = COMMAND_INFO[id].group;",
        116: "  if (group === 'go' || group === 'chat' || group === 'project' || group === 'pane') return true;",
        117: "  return id === 'split' || id === 'split-down' || id === 'close-pane' || id === 'collapse-panes' || id === 'equalize-panes' || id === 'file-library' || id === 'file-library-workspace' || id === 'file-library-session' || id === 'file-library-all' || id === 'file-library-filter' || id === 'attention' || id === 'schedule' || id === 'notepad' || id === 'board' || id === 'board-capture-window' || id === 'board-record-web' || id === 'board-capture-browser' || id === 'board-capture-browser-area' || id === 'board-record-area' || id === 'board-record-window' || id === 'board-record-display' || id === 'board-new' || id === 'board-add-text' || id === 'files-folder-view' || id === 'files-package-view';",
        118: "}",
    }),
    'labels.ts': ('src/renderer/engine-label.ts', {
        8: "export function engineDisplayName(id: string): string {",
        9: "  return isRetiredEngine(id) ? t('engines.retiredName', { name: ENGINE_LABELS[id as EngineId] }) : ENGINE_LABELS[id as EngineId];",
        10: "}",
        13: "export function originName(id: string): string {",
        14: "  return (ENGINE_IDS as readonly string[]).includes(id) || isRetiredEngine(id) ? engineDisplayName(id) : id === LAIR_ORIGIN ? t('engines.origin.lair') : id;",
        15: "}",
        18: "export function engineInstallBusy(info: EngineInfo | undefined): boolean {",
        19: "  const install = info?.install;",
        20: "  return Boolean(install) && !(install!.action === 'update' && install!.phase === 'waiting');",
        21: "}",
    }),
    'engines.ts': ('src/shared/contracts.ts', {
        472: "export const ENGINE_IDS: readonly EngineId[] = ['codex', 'claude', 'agy', 'grok', 'opencode', 'kiro', 'qwen', 'gemini', 'copilot', 'cursor'];",
        475: "export const RETIRED_ENGINE_IDS: readonly RetiredEngineId[] = [];",
        478: "export const RETIRED_ENGINE_LABELS: Record<RetiredEngineId, string> = { none: '' };",
        480: "export const ENGINE_LABELS: Record<EngineId, string> = { codex: 'Codex', claude: 'Claude', grok: 'Grok', agy: 'Antigravity', opencode: 'OpenCode', kiro: 'Kiro', qwen: 'Qwen Code', gemini: 'Gemini CLI', copilot: 'GitHub Copilot', cursor: 'Cursor', ...RETIRED_ENGINE_LABELS } as Record<EngineId, string>;",
        482: "export const LAIR_ORIGIN = 'lair';",
    }),
    'retired.ts': ('src/logic/engines.ts', {
        4: "export function isRetiredEngine(id: unknown): id is RetiredEngineId {",
        5: "  return typeof id === 'string' && (RETIRED_ENGINE_IDS as readonly string[]).includes(id);",
        6: "}",
    }),
}

STUB_LINE = (5, "import { CAPTURE_DEFAULT_KEYS } from './keybindings';",
             "const CAPTURE_DEFAULT_KEYS = { capture: 'capture-key', record: 'record-key' };")


def source_text(path):
    if args.lair_copy:
        return (args.lair_copy / path).read_bytes().decode('utf-8')
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{path}'], capture_output=True,
                          check=True).stdout.decode('utf-8')


def lair_copy():
    dst = WORK / 'lair'
    dst.mkdir()
    path, n, sha = WHOLE
    s = source_text(path)
    assert s.count('\n') == n and s.endswith('\n'), (path, s.count('\n'))
    assert hashlib.sha256(s.encode()).hexdigest() == sha, (path, hashlib.sha256(s.encode()).hexdigest())
    lines = s.split('\n')
    ln, old, new = STUB_LINE
    assert lines[ln - 1] == old, (path, ln, lines[ln - 1])
    lines[ln - 1] = new
    (dst / 'commands.ts').write_text('\n'.join(lines), encoding='utf-8')
    for dest, (excerpt_path, expected) in EXCERPTS.items():
        source = source_text(excerpt_path).split('\n')
        for line_number, line in expected.items():
            assert source[line_number - 1] == line, (excerpt_path, line_number, source[line_number - 1])
        (dst / dest).write_text(''.join(source[k - 1] + '\n' for k in expected), encoding='utf-8')
    print(f'source: {LAIR_COMMIT} {path} {n} lines (sha256 {sha}), line {ln} stubbed')
    return dst


def hx(s):
    return s.encode('utf-8').hex() or '-'


def near(s, r):
    """one byte off: each position changed, dropped; one added at each end and inside; case flips; spacing"""
    out = []
    for i in range(len(s)):
        out.append(s[:i] + chr(ord(s[i]) ^ 1) + s[i + 1:])
        out.append(s[:i] + s[i + 1:])
    out += [s + 'x', 'x' + s, s + ' ', ' ' + s, s + '\0', s.upper(), s[:1].upper() + s[1:], s + '\u00e9', s[:-1] + '\u00e9']
    out += [s[:k] for k in range(1, len(s))]                  # prefix-only
    i = r.randrange(len(s) + 1)
    out.append(s[:i] + r.choice('-.az19') + s[i:])
    return out


INHERITED = ('toString', '__proto__', 'constructor', 'hasOwnProperty', 'valueOf', 'isPrototypeOf',
             'propertyIsEnumerable', 'toLocaleString', '__defineGetter__', '__lookupGetter__',
             '__defineSetter__', '__lookupSetter__')


def cases_text():
    r = random.Random(args.seed)
    combos = [(w, m) for w in range(2) for m in range(2)]
    cases = [f'T {i}' for i in range(182)]
    cases += [f'{op} {i} {w} {m}' for op in ('U', 'W') for i in range(182) for w, m in combos]
    cases += [f'A {w} {m}' for w, m in combos]
    engine_line = EXCERPTS['engines.ts'][1][472]
    known = re.findall(r"'([^']+)'", engine_line) + ['none', 'lair']
    names = known + list(INHERITED) + ['', ' ', '\u00e9', '\ud55c\uae00', '\U0001f600', '\0', 'length', 'prototype']
    names.extend(n for name in known for n in near(name, r))
    alphabet = 'abcdefghijklmnopqrstuvwxyz-._ AZ09\u00e9\U0001f600\0'
    names.extend(''.join(r.choice(alphabet) for _ in range(r.randrange(31))) for _ in range(args.random))
    cases += [f'{op} {hx(name)}' for name in dict.fromkeys(names) for op in ('E', 'O')]
    actions = ['', 'install', 'update', *near('update', r)]
    phases = ['receiving', 'installing', 'checking', 'waiting', '', *near('waiting', r)]
    cases += [f'B {has} {hx(a)} {hx(p)}' for has in range(2)
              for a in dict.fromkeys(actions) for p in dict.fromkeys(phases)]
    return cases


GATE_STUBS = """import { COMMAND_INFO, menuCommandIds } from './commands.ts';
const mode = globalThis.cmdgateMode = { web: false, remote: false };
const isWebClient = () => mode.web;
const window = { lair: { remote: { get mode() { return mode.remote ? 'remote' : 'local'; } } } };
"""
LABEL_STUBS = """import { ENGINE_IDS, ENGINE_LABELS, LAIR_ORIGIN } from './engines.ts';
import { isRetiredEngine } from './judge-retired.ts';
const t = (key, params) => JSON.stringify(params ? [key, params.name] : [key]);
"""


def judged_cases():
    lair = lair_copy()
    for dest, excerpt, prefix in [
        ('judge-gates.ts', 'gates.ts', GATE_STUBS),
        ('judge-labels.ts', 'labels.ts', LABEL_STUBS),
        ('judge-retired.ts', 'retired.ts', "import { RETIRED_ENGINE_IDS } from './engines.ts';\n"),
    ]:
        (lair / dest).write_text(prefix + (lair / excerpt).read_text(encoding='utf-8'), encoding='utf-8')
    cases = cases_text()
    path = WORK / 'cases.txt'
    path.write_text('\n'.join(cases) + '\n')
    p = subprocess.run(['node', HERE / 'judge.mjs', lair, path], capture_output=True, text=True, timeout=120)
    if p.returncode:
        raise RuntimeError(p.stderr)
    rows = p.stdout.splitlines()
    assert len(rows) == len(cases), (len(rows), len(cases))
    print(f'Node judge: {len(cases)} cases; {p.stderr.strip()}', flush=True)
    return path, cases, rows


OUTIMPL = ('impl Text for sol::pruv_owned::PruvOwned<u8> { fn text(&self) -> &[u8] { self.as_slice() } }\n'
           'impl Codes for sol::pruv_owned::PruvOwned<i64> { fn codes(&self) -> &[i64] { self.as_slice() } }')


def build(backend, out, root=ROOT, manifest=MANIFEST):
    out.mkdir()
    result = g.compile_pruv('rs', str(root), str(out), backend, ['--manifest', str(manifest)])
    if result['rc']:
        return None, result['errors'] or result['stderr']
    extra = []
    if result['ll']:
        extra, err = g.build_llvm_objects(result['ll'], 'cmdgate', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text()
                       .replace('@SOL@', str(result['rs'])).replace('@HAND@', str(HAND))
                       .replace('@OUTIMPL@', OUTIMPL if result['ll'] else ''))
    exe = out / 'runner'
    run([g.RUSTC, '-O', '--edition', '2021', harness, '-o', exe, *extra])
    return exe, None


def compare(exe, fixtures, lanes=(0, 1)):
    path, cases, expected = fixtures
    rows = run([exe, 'cases', path]).splitlines()
    assert len(rows) == len(cases), (len(rows), len(cases))
    diffs = []
    for case, want, row in zip(cases, expected, rows):
        hand, pruv = row.split('\t')
        for lane in lanes:
            got = (hand, pruv)[lane]
            if got != want:
                diffs.append((('hand', 'Pruv')[lane], case, want, got))
    return diffs


MUTANTS = [
    ('web_gate', 'if web && !command_web(i)', 'if !web && !command_web(i)'),
    ('board_gate', 'if !web && (i == 104 || i == 105 || i == 106)', 'if !web && (i == 104 || i == 105)'),
    ('guest_gate', 'if remote && command_guest_hidden(i)', 'if !remote && command_guest_hidden(i)'),
    ('main_gate', 'if command_runs(i) == 1', 'if command_runs(i) == 0'),
    ('other_menu', 'let other: Vec<i64> = menu_command_ids(1 - mode);', 'let other: Vec<i64> = menu_command_ids(mode);'),
    ('short_walk', 'while i < command_count()', 'while i < command_count() - 1'),
    ('workspace_group', 'group == 0 || group == 1 || group == 4 || group == 2', 'group == 0 || group == 1 || group == 2'),
    ('workspace_list', 'i == 122 || i == 123;\n}', 'i == 123;\n}'),
    ('none_label', 'return -2;\n  }\n  return -1;', 'return -1;\n  }\n  return -1;'),
    ('busy_wait', 'string_eq(phase, "waiting")', 'string_eq(phase, "checking")'),
]


def mutants(fixtures):
    source = ROOT.read_text()
    survived = 0
    for name, old, new in MUTANTS:
        assert source.count(old) == 1, (name, source.count(old))
        directory = WORK / name
        directory.mkdir()
        root = directory / ROOT.name
        manifest = directory / MANIFEST.name
        root.write_text(source.replace(old, new))
        manifest.write_text(MANIFEST.read_text())
        exe, err = build('rust', directory / 'out', root, manifest)
        if err:
            if not isinstance(err, list) or not all(item.get('stage') == 'verify' for item in err):
                raise RuntimeError(f'{name}: unexpected compilation failure: {err}')
            print(f'{name}: killed by verification ({err[0]["code"]})', flush=True)
            continue
        diffs = compare(exe, fixtures, lanes=(1,))
        print(f'{name}: {f"killed by {len(diffs)} cases" if diffs else "SURVIVED"}', flush=True)
        survived += not diffs
    print(f'mutants: {len(MUTANTS) - survived}/{len(MUTANTS)} killed')
    return survived != 0


def main():
    global WORK, g, run
    pattern = re.compile(r'^(?:pub )?fn (\w+)', re.M)
    pruv, hand = (pattern.findall(path.read_text()) for path in (ROOT, HAND))
    if pruv != hand:
        print(f'structure mismatch: Pruv {pruv}; hand {hand}')
        return 1
    print(f'structure: {len(pruv)} functions in the same order', flush=True)
    if args.only == 'structure':
        return 0
    failed = False
    with tempfile.TemporaryDirectory(prefix='work-', dir=HERE) as directory:
        WORK = Path(directory)
        g, run = c.configure(WORK)
        fixtures = judged_cases() if args.only != 'perf' else None
        if args.only != 'mutants':
            for _, backend in c.PAIRS:
                try:
                    exe, err = build(backend, WORK / backend)
                    if err:
                        raise RuntimeError(err)
                    if fixtures:
                        diffs = compare(exe, fixtures)
                        print(f'rs/{backend}: {len(fixtures[1])} cases, {len(diffs)} unexplained differences')
                        for diff in diffs[:10]:
                            print('  DIFF', *diff)
                        failed |= bool(diffs)
                    if args.only in (None, 'perf'):
                        print(f'rs/{backend} smoke perf, median of {args.rounds} rounds')
                        for cell in args.cells.split(','):
                            print(run([exe, 'perf', args.rounds, cell]), end='')
                except RuntimeError as exc:
                    print(f'rs/{backend}: {exc}', file=sys.stderr)
                    failed = True
        if args.only in (None, 'mutants'):
            failed |= mutants(fixtures)
    return int(failed)


if __name__ == '__main__':
    sys.exit(main())
