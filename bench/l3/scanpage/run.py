#!/usr/bin/env python3
"""LMAP-UI runner: generated cases (boundaries + random) judged by Node on the exact Lair 18e452470 lines of
src/backend/migrate/work-scan.ts (ScanBudget, insideRoot, inspectFolder, toRow, WorkScan.page / mainPage as whole functions;
the add merge lines and the publish lines inside small wrappers) and src/backend/migrate/work-checkup.ts (addTo, mergeEntry,
verdictOf, scopeDirs, listed, claudeRulesMode, opencodeMcp, extraAccounts, fileView, mcpOtherView, factsOf as whole functions);
hand Rust and Pruv compared on rs/rust and rs/llvm; mutants of root.pruv; structure check; smoke perf cells with allocs and peak.
usage: run.py [--only cases|mutants|structure|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import argparse, hashlib, json, os, random, re, shutil, statistics, subprocess, sys
from collections import Counter
from pathlib import Path

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
WORK = HERE / 'work'
sys.path.insert(0, str(ROOT / 'tests'))
from llvm_lto import bench_link_args

LAIR = os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair'))
COMMIT = '18e452470'
SCAN = 'src/backend/migrate/work-scan.ts'
CHECKUP = 'src/backend/migrate/work-checkup.ts'
MCP_TYPES = 'src/shared/mcp-types.ts'
RULE_FILES = 'src/backend/migrate/engine-rule-files.ts'
CHECKUP_IO = 'src/backend/migrate/checkup-io.ts'

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'structure', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=3000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--lair-copy', help='a folder holding the five src files above at the pinned commit (lanes without the Lair repo)')
args = ap.parse_args()

# stand-ins for the imports the copied lines use. Paths: node:path is posix on the machines the judge runs on.
PREAMBLE = r'''import { posix } from 'node:path';
import { createHash } from 'node:crypto';
const { basename, isAbsolute, relative, resolve, join, dirname } = posix;
const sep = '/';
const g: any = globalThis;
const stat = async (folder: string) => { if (g.__present) return {}; throw new Error('ENOENT'); };
const readGitInfo = async (folder: string) => ({});
const homedir = () => g.__home;
const deps: any = { mcpServers: () => [] };
const importSources = (d: any) => { if (g.__fail) throw new Error('sources'); return g.__sources; };
type WorkScanBudget = any; type WorkScanView = any; type WorkScanMainView = any; type WorkScanRow = any; type WorkScanMainRow = any;
type WorkScanOther = any; type WorkScanRepo = any; type Line = any; type Inspected = any; type EngineImportEngine = any; type Entry = any;
type Probe = any; type EngineStates = any; type CheckupFileVerdict = any; type ClaudeRulesMode = any; type SettingsRead = any;
type McpSourceFile = any; type CheckupMcpLine = any; type CheckupMcpOther = any; type CheckupRuleFile = any; type Collected = any;
type Judged = any; type CheckupRulesFacts = any; type EngineRuleFiles = any; type CheckupEngineRules = any;
'''
# The only change to the lines: TS parameter properties are not erasable (Node strips types only), so the ScanBudget
# constructor is spelled out with the same three fields.
CTOR = ('  constructor(private readonly signal: AbortSignal, private readonly onPause: () => void, private readonly onResume: () => void) {}',
        '  signal: AbortSignal; onPause: () => void; onResume: () => void;\n'
        '  constructor(signal: AbortSignal, onPause: () => void, onResume: () => void) { this.signal = signal; this.onPause = onPause; this.onResume = onResume; }')


def lair_text(src):
    if args.lair_copy:
        return (Path(args.lair_copy) / src).read_text()
    return subprocess.run(['git', '-C', LAIR, 'show', f'{COMMIT}:{src}'], capture_output=True, text=True, check=True).stdout


def lair_copy():
    def tools(src):
        lines = lair_text(src).split('\n')

        def at(prefix):
            hits = [i for i, l in enumerate(lines) if l.strip().startswith(prefix)]
            assert len(hits) == 1, (src, prefix, hits)
            return hits[0]

        def block(prefix, end='}'):    # from the line that starts with prefix to the first line that is exactly `end`
            i = at(prefix)
            j = lines.index(end, i)
            return '\n'.join(lines[i:j + 1])

        def exact(prefix, count=1, back=0):
            i = at(prefix) - back
            return '\n'.join(l.strip() for l in lines[i:i + count])
        return block, exact

    block, exact = tools(SCAN)
    budget = block('class ScanBudget implements WorkScanBudget {')
    assert budget.count(CTOR[0]) == 1
    budget = budget.replace(CTOR[0], CTOR[1])
    add = exact('const slot = line.engines.get(entry.engine)', 7)
    assert add.split('\n')[-1].startswith('if (entry.lastMs !== undefined'), add
    publish = exact('if (!row.other && !row.broad) this.remember(line.folder);', 5, back=1)
    assert publish.startswith('const row = toRow(line);') and publish.endswith('this.log.push(line.id);'), publish
    scan = '\n\n'.join([exact('export const WORK_SCAN_BUDGET =').replace('export ', ''), exact('const READ_ROWS_MAX ='), exact('const MAIN_ROWS_MAX ='),
                        budget, block('function insideRoot('), block('async function inspectFolder('), block('function toRow('),
                        'const methods = {\n' + block('page(offset: number): WorkScanView {', '  }') + ',\n' + block('mainPage(offset: number): WorkScanMainView {', '  }') + '\n};',
                        f'function addLines(line: any, entry: any): void {{\n{add}\n}}', f'function publishLines(line: any): void {{\n{publish}\n}}'])
    block, exact = tools(CHECKUP)
    checkup = '\n\n'.join([exact('const AGENTS_MD_PLUGINS ='), exact('const AGENTS_MD_DEFAULT ='), exact('const AGENTS_MD_MANAGED_ONLY ='), exact('const MCP_NAMES_LIMIT ='),
                           block('function addTo('), block('function mergeEntry('), block('function verdictOf('), block('const scopeDirs = (table', '  };'),
                           block('const listed = (project', '  };'), block('function claudeRulesMode(', '  }'), block('function opencodeMcp(', '  }'),
                           block('function extraAccounts(', '  }'), block('function fileView(', '  }'), block('function mcpOtherView(', '  }'),
                           block('function factsOf(', '  }')])
    block, exact = tools(MCP_TYPES)
    sources = block('export const MCP_SOURCES = {', '} as const satisfies Record<string, { scope: \'user\' | \'project\' }>;').replace('export ', '', 1)
    lines = lair_text(RULE_FILES).split('\n')
    k = lines.index('  codex: {')
    files = lines[k + 2].strip()
    assert files.startswith("files: ['AGENTS.override.md'"), files
    block, exact = tools(CHECKUP_IO)
    io = exact('export const isRecord =').replace('export ', '') + '\n' + exact('export const keyOf =').replace('export ', '')
    body = '\n\n'.join([io, sources, f'const ENGINE_RULE_FILES = {{ codex: {{ {files} }} }};', scan, checkup]) + '''

export { WORK_SCAN_BUDGET, ScanBudget, insideRoot, inspectFolder, toRow, methods, addLines, publishLines, addTo, mergeEntry, verdictOf, scopeDirs,
  listed, claudeRulesMode, opencodeMcp, extraAccounts, fileView, mcpOtherView, factsOf, MCP_SOURCES };
'''
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir(parents=True)
    (dst / 'blocks_ts.ts').write_text(PREAMBLE + body)
    (dst / 'body.sha').write_text(hashlib.sha256(body.encode()).hexdigest())
    return dst


# ---------------------------------------------------------------- cases
def hx(s):
    return 'x' + s.encode('utf-8').hex()


def fl(x):
    return '1' if x else '0'


def on(x):
    return '-' if x is None else str(x)


def oh(x):
    return '-' if x is None else hx(x)


OTHERS = ['temporary', 'missing', 'automated', 'unknown']
ENGINES = ['claude', 'codex', 'grok', 'opencode', 'qwen']
STATES = ['reads', 'default', 'shadowed', 'unknown', 'unread']
WALKS = ['root', 'git', 'folder']
KINDS = ['claude-user', 'claude-project', 'codex-user', 'cursor-user', 'cursor-project', 'windsurf-user', 'devin-user', 'devin-project', 'gemini-user',
         'gemini-project', 'copilot-user', 'copilot-project', 'vscode-user', 'vscode-project', 'cline-user', 'roo-user', 'roo-project', 'claude-desktop',
         'opencode-user', 'opencode-project', 'qwen-user', 'qwen-project', 'kiro-user', 'kiro-project', 'agy-user', 'agy-project']
PROBS = ['broken', 'too-large']
RULES = ['AGENTS.md', 'AGENTS.override.md', 'CLAUDE.md', '.claude/CLAUDE.md', 'CLAUDE.local.md', 'QWEN.md', 'GEMINI.md', '.github/copilot-instructions.md']
SEGS = ['a', 'b', 'ab', 'a b', '..b', '.x', '...', 'b..', '한', '😀', 'home', 'me']
MAX_MS = 253402300799999    # 9999-12-31T23:59:59.999Z: ISO text order is ms order up to here


def rand_path(r, depth=None):
    d = r.randint(0, 4) if depth is None else depth
    return '/' + '/'.join(r.choice(SEGS) for _ in range(d))


def rand_name(r):
    return r.choice(['', '/', '//', 'a', 'a/', 'a//', '/a', '/a/', '/a/b', '/a/b/', 'a/b', '.', '..', '/한/😀', '/x y/z ', '\\a\\b', '/a/./b', 'C:\\w'])


def gen_cases():
    r = random.Random(args.seed)
    cs = []
    add = cs.append
    big = 2 ** 40
    # ---- ScanBudget spend / renew / release
    for left in (-big, -1, 0, 1, 6, 7, 8, 200000, big):
        for t in (False, True):
            for g in (False, True):
                for count in (0, 1, 7, 8, -1, big):
                    add(dict(k='B', left=left, t=t, g=g, count=count))
                add(dict(k='N', left=left, t=t, g=g))
                add(dict(k='E', left=left, t=t, g=g))
    # ---- insideRoot / temporary roots
    fixed = ['/', '/a', '/a/b', '/ab', '/a/b/c', '/a/..b', '/a/.b', '/a b', '/한', '/한/😀', '/tmp', '/private/tmp', '/var/folders/x']
    for root in fixed:
        for path in fixed:
            add(dict(k='I', root=root, path=path))
    for roots in ([], ['/tmp'], ['/tmp', '/private/tmp', '/var/folders'], ['/'], ['/a', '/ab']):
        for path in fixed:
            add(dict(k='T', roots=roots, path=path))
    for a in (False, True):
        for t in (False, True):
            for p in (False, True):
                add(dict(k='O', a=a, t=t, p=p))
    # ---- toRow other / name
    for o in [None, 0, 1, 2, 3]:
        for lair in (0, 1, 2 ** 52):
            for human in (0, 1, 2 ** 52):
                add(dict(k='W', o=o, lair=lair, human=human))
    for f in ['', '/', '//', 'a', 'a/', 'a//', '/a', '/a/', '/a/b', '/a/b//', 'a/b', '.', '..', '/..', '/한/😀', '/x y/z ', '\\a\\b', 'C:\\w', '/a/.', 'a/./']:
        add(dict(k='M', f=f))
    # ---- add / publish
    for slots in ([], [(0, 1, False)], [(1, 3, True), (0, 2, False)], [(4, 0, False), (2, 5, True), (3, 1, False)]):
        for e in range(5):
            for approx in (False, True):
                for last, elast in ((None, None), (None, 5), (5, None), (5, 5), (5, 6), (6, 5), (0, 0)):
                    add(dict(k='A', slots=slots, lair=2, human=0, last=last, e=dict(engine=e, count=4, approx=approx, lair=1, human=3, last=elast)))
    for o in [None, 0, 1, 2, 3]:
        for broad in (False, True):
            for log_at, consumed in ((None, 0), (None, 5), (0, 0), (4, 5), (5, 5), (6, 5), (0, 1)):
                add(dict(k='P', o=o, broad=broad, at=log_at, c=consumed))
    # ---- page / mainPage window
    for n in (0, 1, 199, 200, 201, 400, 401, 1000):
        for off in (-big, -1, 0, 1, 199, 200, 201, n - 1, n, n + 1, big):
            for c in (0, 150, 200, 1000):
                add(dict(k='G', n=n, off=off, c=c))
    for n in (0, 1, 39, 40, 41, 80, 81, 300):
        for off in (-big, -1, 0, 1, 39, 40, 41, n - 1, n, n + 1, big):
            add(dict(k='X', n=n, off=off))
    # ---- mainPage order
    for n in (0, 1, 2, 5, 41, 90):
        for mode in range(4):
            ids = r.sample(range(1, 4 * n + 2), n)
            keys = []
            for i in ids:
                last = [None, 0, 1, MAX_MS, 1700000000000 + r.randint(0, 3) * 1000][r.randint(0, 4)] if mode else None
                if mode == 3:
                    last = r.choice([None, 1700000000000, 1700000000001])
                keys.append((i, last, r.random() < 0.85, r.random() < 0.2))
            add(dict(k='K', keys=keys))
    # ---- addTo
    for lst, items in (([], []), ([], ['a']), (['a'], ['a', 'b', 'a']), (['a', 'b'], ['c', 'b', '', 'c']), ([''], ['', '']), (['한'], ['😀', '한'])):
        add(dict(k='D', lst=lst, items=items))
    # ---- mergeEntry sequences
    def rand_found(rr):
        return dict(link=rr.random() < 0.3, size=rr.choice([None, 0, 1, 99, 2 ** 40]), problem=rr.choice([None, None, 0, 1]),
                    id=rr.choice([None, '', '1:1', '1:2', '2:1']))

    def rand_op(rr):
        return dict(dir=rr.choice(['/w', '/w/a', '/']), folder=rr.choice([None, None, '', '.github', '.cursor/rules']), rel=rr.choice(RULES + ['']),
                    path=rand_path(rr, 2), found=rand_found(rr))
    for t in range(60):
        add(dict(k='J', ops=[rand_op(r) for _ in range(r.randint(0, 10))]))
    add(dict(k='J', ops=[dict(dir='/w', folder=None, rel='AGENTS.md', path='/w/AGENTS.md', found=dict(link=False, size=None, problem=None, id='1:1')),
                         dict(dir='/w', folder=None, rel='CLAUDE.md', path='/w/CLAUDE.md', found=dict(link=True, size=3, problem=None, id='1:1')),
                         dict(dir='/w', folder=None, rel='AGENTS.md', path='/w/x', found=dict(link=True, size=3, problem=None, id='1:1'))]))
    # ---- verdictOf / scopeDirs
    for n in range(0, 4):
        for _ in range(25 if n else 1):
            add(dict(k='V', st=[(r.randint(0, 4), r.randint(0, 4)) for _ in range(n)]))
    for w in range(3):
        for chain in (0, 1, 2, 5, 64):
            for git in (None, 0, 1, 4, 63, 64, 100):
                add(dict(k='S', w=w, chain=chain, git=git))
    # ---- listed
    for _ in range(60):
        pool = ['1:1', '1:2', '2:2', '3:9']
        add(dict(k='L', p=[r.choice([None] + pool) for _ in range(r.randint(0, 6))], u=[r.choice([None] + pool) for _ in range(r.randint(0, 4))]))
    # ---- claudeRulesMode: settings missing / failed / read with the two plugin facts in several JSON spellings
    add(dict(k='C', st=0, pl=[(0, False), (0, False)], json=None))
    add(dict(k='C', st=1, pl=[(0, False), (0, False)], json=None))
    for f0 in range(4):
        for f1 in range(4):
            for d0 in (False, True):
                for d1 in (False, True):
                    for _ in range(3):
                        add(dict(k='C', st=2, pl=[(f0, d0), (f1, d1)], json=settings_json(r, [(f0, d0), (f1, d1)])))
    # ---- extraAccounts
    for _ in range(60):
        line = r.sample(range(5), r.randint(0, 5))
        withs = r.sample(range(5), r.randint(0, 5))
        add(dict(k='Y', line=line, withs=withs, failed=r.random() < 0.15))
    # ---- fileView / mcpOtherView display
    homes = ['/', '/home/me', '/home/me/', '/Users/me', '/home']
    homes = [h for h in homes if h == '/' or not h.endswith('/')]
    places = ['/', '/home', '/home/me', '/home/me/a', '/home/me/a/b', '/home/mex', '/home/me/..b', '/home/me/.claude/CLAUDE.md', '/w', '/w/a', '/w/a/b',
              '/w/ab', '/wa', '/한/😀', '/a b/c']
    for user in (False, True):
        for home in homes:
            for folder in ('/', '/w', '/w/a', '/home/me/a'):
                for path in places:
                    add(dict(k='Q', user=user, home=home, folder=folder, path=path))
    # ---- opencodeMcp / mcpOtherView order
    for _ in range(80):
        add(mcp_case(r, 'H'))
        add(mcp_case(r, 'R'))
    # ---- factsOf: the Codex first-file pick skips broken and empty files (fixed), then random
    def fe(d, rel, size, problem=None):
        return dict(dir=d, folder=None, id=None, rels=[rel], path=d + '/' + rel, link=False, size=size, problem=problem)
    for first in ('AGENTS.override.md', 'AGENTS.md'):
        for size, problem in ((0, None), (None, None), (5, 0), (5, 1), (7, None)):
            for second in ([], [fe('/w', 'AGENTS.md', 10)], [fe('/w', first, 20)], [fe('/w', 'AGENTS.override.md', 30)]):
                add(dict(k='F', entries=[fe('/w', first, size, problem)] + second, folder='/w/p', codex=True, cd=['/w/p', '/w'], opencode=False, od=[]))
    for _ in range(150):
        add(facts_case(r))
    # ---- random
    for _ in range(args.random):
        x = r.random()
        if x < 0.08:
            add(dict(k='B', left=r.randint(-30, 30), t=r.random() < 0.3, g=r.random() < 0.3, count=r.randint(0, 40)))
        elif x < 0.14:
            add(dict(k='I', root=rand_path(r), path=rand_path(r)))
        elif x < 0.18:
            add(dict(k='T', roots=[rand_path(r) for _ in range(r.randint(0, 4))], path=rand_path(r)))
        elif x < 0.22:
            add(dict(k='M', f=rand_name(r) + r.choice(['', '/', 'x', '/y'])))
        elif x < 0.30:
            slots = [(e, r.randint(0, 9), r.random() < 0.3) for e in r.sample(range(5), r.randint(0, 5))]
            add(dict(k='A', slots=slots, lair=r.randint(0, 5), human=r.randint(0, 5), last=r.choice([None, r.randint(0, 9)]),
                     e=dict(engine=r.randint(0, 4), count=r.randint(0, 9), approx=r.random() < 0.3, lair=r.randint(0, 3), human=r.randint(0, 3), last=r.choice([None, r.randint(0, 9)]))))
        elif x < 0.36:
            n = r.randint(0, 900)
            add(dict(k='G', n=n, off=r.randint(-5, n + 5), c=r.randint(0, n + 5)))
        elif x < 0.40:
            n = r.randint(0, 200)
            add(dict(k='X', n=n, off=r.randint(-5, n + 5)))
        elif x < 0.46:
            n = r.randint(0, 60)
            add(dict(k='K', keys=[(i, r.choice([None, 1700000000000 + r.randint(0, 5), r.randint(0, MAX_MS)]), r.random() < 0.85, r.random() < 0.2) for i in r.sample(range(1, 500), n)]))
        elif x < 0.50:
            pool = ['a', 'b', '', '한', 'AGENTS.md']
            add(dict(k='D', lst=list(dict.fromkeys(r.choice(pool) for _ in range(r.randint(0, 3)))), items=[r.choice(pool) for _ in range(r.randint(0, 5))]))
        elif x < 0.60:
            add(dict(k='J', ops=[rand_op(r) for _ in range(r.randint(0, 12))]))
        elif x < 0.64:
            add(dict(k='V', st=[(r.randint(0, 4), r.randint(0, 4)) for _ in range(r.randint(0, 8))]))
        elif x < 0.70:
            add(dict(k='Q', user=r.random() < 0.5, home=r.choice(homes + [rand_path(r)]), folder=rand_path(r), path=rand_path(r)))
        elif x < 0.78:
            add(mcp_case(r, r.choice('HR')))
        elif x < 0.90:
            add(facts_case(r))
        elif x < 0.94:
            pl = [(r.randint(0, 3), r.random() < 0.3) for _ in range(2)]
            add(dict(k='C', st=2, pl=pl, json=settings_json(r, pl)))
        else:
            add(dict(k='Y', line=r.sample(range(5), r.randint(0, 5)), withs=r.sample(range(5), r.randint(0, 5)), failed=r.random() < 0.15))
    return cs


PLUGIN_IDS = ['cc-plugin-agents-md@builtin', 'agents-md@builtin']


def settings_json(r, plugins):
    """a settings.json object whose two AGENTS_MD_PLUGINS facts are `plugins` (Files index, disabled), spelled in varied ways"""
    configs, enabled = {}, {}
    for pid, (files, disabled) in zip(PLUGIN_IDS, plugins):
        if files == 0:
            shape = r.randint(0, 3)
            if shape == 1:
                configs[pid] = {}
            elif shape == 2:
                configs[pid] = {'options': {'other': 1}}
            elif shape == 3:
                configs[pid] = {'options': 'x'}
        else:
            value = {1: 'managed-only', 2: 'claude-md-or-agents-md', 3: r.choice(['agents-md', None, 1, 'Managed-Only', '', ['managed-only']])}[files]
            configs[pid] = {'options': {'instructionFiles': value}}
        if disabled:
            enabled[pid] = False
        elif r.random() < 0.5:
            enabled[pid] = r.choice([True, 'false', 0, None])
    json_ = {}
    if configs or r.random() < 0.3:
        json_['pluginConfigs'] = configs if configs or r.random() < 0.5 else []
    if enabled or r.random() < 0.3:
        json_['enabledPlugins'] = enabled if enabled or r.random() < 0.5 else 'x'
    if r.random() < 0.3:
        json_['pluginConfigs:x'] = {}
    return json_


def mcp_case(r, k):
    files = []
    entries = []
    for i in range(r.randint(0, 6)):
        kind = r.choice([18, 19, 18, 19] + list(range(26)))
        count = r.choice([0, 0, 1, 2, 3, 9])
        files.append((kind, r.random() < 0.15, count))
        for _ in range(count):
            live = r.random() < 0.7
            raw = r.choice([{'command': 'x'}, {'url': 'u', 'enabled': True}, {'command': 'c', 'url': 'u'}]) if live else r.choice(
                [{'enabled': False, 'command': 'x'}, 'str', {}, {'command': 1}, None, ['x'], {'url': 2, 'enabled': 'yes'}])
            entries.append((i, r.choice(['a', 'b', 'c', 'srv', '한']), live, raw))
    return dict(k=k, files=files, entries=entries)


def facts_case(r):
    folder = r.choice(['/w/p', '/w', '/'])
    dirs = ['/w/p', '/w', '/', '/x']
    entries = []
    for _ in range(r.randint(0, 9)):
        entries.append(dict(dir=r.choice(dirs + [folder, folder]), folder=r.choice([None, None, None, '.github']), id=r.choice([None, '1:1', '1:2']),
                            rels=list(dict.fromkeys(r.choice(RULES) for _ in range(r.randint(1, 3)))), path=rand_path(r, 2), link=r.random() < 0.2,
                            size=r.choice([None, 0, 1, 10, 4096]), problem=r.choice([None, None, None, 0, 1])))
    return dict(k='F', entries=entries, folder=folder, codex=r.random() < 0.6, cd=r.sample(dirs, r.randint(0, 4)), opencode=r.random() < 0.6,
                od=r.sample(dirs, r.randint(0, 4)))


def entry_line(e):
    return ' '.join([hx(e['dir']), oh(e['folder']), oh(e['id']), str(len(e['rels'])), *map(hx, e['rels']), hx(e['path']), fl(e['link']), on(e['size']), on(e['problem'])])


def harness_line(c):
    k = c['k']
    if k == 'B':
        return f"B {c['left']} {fl(c['t'])} {fl(c['g'])} {c['count']}"
    if k in ('N', 'E'):
        return f"{k} {c['left']} {fl(c['t'])} {fl(c['g'])}"
    if k == 'I':
        return f"I {hx(c['root'])} {hx(c['path'])}"
    if k == 'T':
        return f"T {len(c['roots'])} {' '.join(map(hx, c['roots']))} {hx(c['path'])}"
    if k == 'O':
        return f"O {fl(c['a'])} {fl(c['t'])} {fl(c['p'])}"
    if k == 'W':
        return f"W {on(c['o'])} {c['lair']} {c['human']}"
    if k == 'M':
        return f"M {hx(c['f'])}"
    if k == 'A':
        e = c['e']
        slots = ' '.join(f'{a} {b} {fl(x)}' for a, b, x in c['slots'])
        return f"A {len(c['slots'])} {slots} {c['lair']} {c['human']} {on(c['last'])} {e['engine']} {e['count']} {fl(e['approx'])} {e['lair']} {e['human']} {on(e['last'])}"
    if k == 'P':
        return f"P {on(c['o'])} {fl(c['broad'])} {on(c['at'])} {c['c']}"
    if k == 'G':
        return f"G {c['n']} {c['off']} {c['c']}"
    if k == 'X':
        return f"X {c['n']} {c['off']}"
    if k == 'K':
        return f"K {len(c['keys'])} " + ' '.join(f'{i} {on(l)} {fl(a)} {fl(o)}' for i, l, a, o in c['keys'])
    if k == 'D':
        return f"D {len(c['lst'])} {' '.join(map(hx, c['lst']))} {len(c['items'])} {' '.join(map(hx, c['items']))}"
    if k == 'J':
        ops = []
        for o in c['ops']:
            f = o['found']
            ops.append(f"{hx(o['dir'])} {oh(o['folder'])} {hx(o['rel'])} {hx(o['path'])} {fl(f['link'])} {on(f['size'])} {on(f['problem'])} {oh(f['id'])}")
        return f"J {len(ops)} " + ' '.join(ops)
    if k == 'V':
        return f"V {len(c['st'])} " + ' '.join(f'{e} {s}' for e, s in c['st'])
    if k == 'S':
        return f"S {c['w']} {c['chain']} {on(c['git'])}"
    if k == 'L':
        return f"L {len(c['p'])} {' '.join(map(oh, c['p']))} {len(c['u'])} {' '.join(map(oh, c['u']))}"
    if k == 'C':
        return f"C {c['st']} {len(c['pl'])} " + ' '.join(f'{f} {fl(d)}' for f, d in c['pl'])
    if k == 'Y':
        return f"Y {len(c['line'])} {' '.join(map(str, c['line']))} {len(c['withs'])} {' '.join(map(str, c['withs']))} {fl(c['failed'])}"
    if k == 'Q':
        return f"Q {fl(c['user'])} {hx(c['home'])} {hx(c['folder'])} {hx(c['path'])}"
    if k in ('H', 'R'):
        files = f"{len(c['files'])} " + ' '.join(f'{kd} {fl(p)} {n}' for kd, p, n in c['files'])
        if k == 'R':
            return f'R {files}'
        return f"H {files} {len(c['entries'])} " + ' '.join(f'{i} {hx(n)} {fl(l)}' for i, n, l, _ in c['entries'])
    if k == 'F':
        return (f"F {len(c['entries'])} " + ' '.join(entry_line(e) for e in c['entries']) + f" {hx(c['folder'])} {fl(c['codex'])} {len(c['cd'])} "
                f"{' '.join(map(hx, c['cd']))} {fl(c['opencode'])} {len(c['od'])} {' '.join(map(hx, c['od']))}")
    raise ValueError(k)


def judge_case(c):
    c = dict(c)
    if c['k'] in ('H', 'R'):
        c['kinds'] = KINDS
    return c


# ---------------------------------------------------------------- build / run
def command(a, **kw):
    return subprocess.run(a, text=True, capture_output=True, timeout=900, **kw)


def checked(a, **kw):
    p = command(a, **kw)
    if p.returncode:
        raise RuntimeError(f'{a[0]} failed ({p.returncode})\n{p.stdout[-3000:]}\n{p.stderr[-3000:]}')
    return p.stdout


def build(backend, tag, source=None):
    out = WORK / tag
    out.mkdir(exist_ok=True)
    root, manifest = HERE / 'root.pruv', HERE / 'pruv.json'
    if source is not None:
        root = out / 'root.pruv'
        root.write_text(source)
        manifest = out / 'pruv.json'
        manifest.write_text((HERE / 'pruv.json').read_text())
    generated = out / 'sol.rs'
    pruvc = os.environ.get('PRUVC_RS', str(ROOT / 'pruvc-rs/target/release/pruvc'))
    a = [pruvc, str(root), '--manifest', str(manifest), '--backend', backend]
    extra = []
    rustc = os.environ.get('RUSTC', shutil.which('rustc') or str(Path.home() / '.cargo/bin/rustc'))
    if backend == 'llvm':
        ll = out / 'sol.ll'
        checked(a + ['--emit', 'll', '-o', str(ll), '--rust-bindings', str(generated)])
        clang = os.environ.get('CLANG', shutil.which('clang') or 'clang')
        extra = ['--cfg', 'llvm', *bench_link_args(clang, ll, ROOT / 'pruvc/runtime.c', rustc=rustc)]
    else:
        checked(a + ['--emit', 'rs', '-o', str(generated)])
    main = out / 'main.rs'
    main.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', str(generated)).replace('@HAND@', str(HERE / 'hand/scanpage.rs')))
    exe = out / 'runner'
    checked([rustc, '-O', '--edition', '2021', str(main), '-o', str(exe), *extra])
    return exe


def judged_cases():
    cases = gen_cases()
    lair = lair_copy()
    (WORK / 'cases.json').write_text(json.dumps([judge_case(c) for c in cases]))
    p = command(['node', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.json')])
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    expect = p.stdout.split('\n')[:-1]
    assert len(expect) == len(cases), (len(expect), len(cases))
    for cs, e in zip(cases, expect):
        cs['line'] = harness_line(cs)
        cs['want'] = e
    return cases


def output(exe, lane, lines, n=1):
    text = checked([str(exe), lane, str(n)], input=''.join(l + '\n' for l in lines))
    rows = [l.split('\t') for l in text.splitlines()]
    if len(rows) != len(lines):
        raise RuntimeError(f'{lane}: {len(rows)} answers for {len(lines)} cases')
    return rows


def diffs(exe, lane, cases):
    rows = output(exe, lane, [c['line'] for c in cases])
    return [(i, c['k'], c['want'][:90], r[0][:90]) for i, (c, r) in enumerate(zip(cases, rows)) if c['want'] != r[0]]


MUTANTS = {
    'spend_ge': ('if left >= 0 && !b.time_up {', 'if left > 0 && !b.time_up {'),
    'spend_time': ('if left >= 0 && !b.time_up {', 'if left >= 0 {'),
    'spend_pause': ('wait: true, pause: !b.gate };', 'wait: true, pause: true };'),
    'spend_gate': ('budget: Budget { left: left, time_up: b.time_up, gate: true }', 'budget: Budget { left: left, time_up: b.time_up, gate: b.gate }'),
    'renew_left': ('left: 200000, time_up: false', 'left: 200001, time_up: false'),
    'renew_time': ('left: 200000, time_up: false, gate: false', 'left: 200000, time_up: b.time_up, gate: false'),
    'release_woke': ('budget: Budget { left: b.left, time_up: b.time_up, gate: false }, woke: b.gate', 'budget: Budget { left: b.left, time_up: b.time_up, gate: false }, woke: false'),
    'inside_slash_root': ('if string_eq(root, path) || string_eq(root, "/") {', 'if string_eq(root, path) {'),
    'inside_sep': ('if len(path) <= n || path[n] != 47 {', 'if len(path) <= n {'),
    'inside_cmp': ('    if path[i] != root[i] {\n      return false;', '    if path[i] != root[i] && i + 1 < n {\n      return false;'),
    'temp_any': ('    if inside_root(vec_get::<String>(roots, i), path) {\n      return true;\n    }\n    i = i + 1;', '    if inside_root(vec_get::<String>(roots, i), path) {\n      return true;\n    }\n    i = i + 2;'),
    'inspect_order': ('  if in_temp {\n    return Some(Other::Temporary);', '  if in_temp && present {\n    return Some(Other::Temporary);'),
    'row_auto': ('if lair == 0 && human == 0 { return Some(Other::Automated); }', 'if lair == 0 || human == 0 { return Some(Other::Automated); }'),
    'name_trail': ('  if i > 0 {\n    end = i;\n  }', '  if i > 1 {\n    end = i;\n  }'),
    'name_empty': ('  if end == 0 {\n    return folder;\n  }', '  if end == 0 {\n    return subview(folder, 0, 0);\n  }'),
    'add_approx': ('slot.approx = slot.approx || entry.approx;', 'slot.approx = entry.approx;'),
    'add_count': ('slot.count = slot.count + entry.count;', 'slot.count = entry.count;'),
    'add_last_gt': ('Some(old) => { later = ms > old; },', 'Some(old) => { later = ms >= old || ms == 0; },'),
    'add_last_none': ('      let mut later: bool = true;', '      let mut later: bool = false;'),
    'add_human': ('cur.human = cur.human + entry.human;', 'cur.human = cur.human + entry.lair;'),
    'publish_broad': ('None => true }) && !broad;', 'None => true });'),
    'publish_at': ('Some(at) => { append = at < consumed; },', 'Some(at) => { append = at <= consumed; },'),
    'page_max': ('  if log_len - at > 200 {\n    end = at + 200;', '  if log_len - at > 199 {\n    end = at + 199;'),
    'page_consumed': ('  if end > consumed {\n    used = end;', '  if end > consumed + 1 {\n    used = end;'),
    'page_off': ('  } else if offset >= i64(log_len) {\n    at = log_len;', '  } else if offset > i64(log_len) {\n    at = log_len - 1;'),
    'recent_desc': ('          if x > y { return -1; }\n          if x < y { return 1; }', '          if x < y { return -1; }\n          if x > y { return 1; }'),
    'recent_none': ('        None => { return -1; },', '        None => { return 1; },'),
    'recent_id': ('  if a.id < b.id { return -1; }\n  if a.id > b.id { return 1; }', '  if a.id > b.id { return -1; }\n  if a.id < b.id { return 1; }'),
    'order_folded': ('        folded = folded + 1;\n      } else {', '        folded = folded + 1;\n        kept = vec_push::<Ranked>(move kept, Ranked { at: i, id: 0, last_ms: None });\n      } else {'),
    'order_inspected': ('    if vec_get::<MainKey>(rows, i).inspected {', '    if true {'),
    'window_max': ('  if total - at > 40 {\n    end = at + 40;', '  if total - at > 41 {\n    end = at + 41;'),
    'addto_dup': ('    if !has_text(out, vec_get::<String>(items, i)) {', '    if true {'),
    'merge_folder': ('    None => { return !has; },', '    None => { return true; },'),
    'merge_id_empty': ('    Some(t) => { return keep_text(true, t); },', '    Some(t) => { return Some(string_from(t)); },'),
    'merge_folder_empty': ('  if has && len(t) > 0 {', '  if has {'),
    'merge_rel_once': ('        if !named_in(vec_get::<Entry>(list, k), rel) {', '        if true {'),
    'merge_dir': ('  if !string_eq(e.dir, dir) {\n    return false;\n  }\n  match e.id {', '  match e.id {'),
    'verdict_default': ('if s == FState::Reads || s == FState::Default {', 'if s == FState::Reads {'),
    'verdict_only': ('    if ok == len(states) { return Verdict::Used; }', '    if ok >= 1 { return Verdict::Used; }'),
    'verdict_order': ('  if shadowed {\n    return Verdict::Shadowed;', '  if shadowed && !unknown {\n    return Verdict::Shadowed;'),
    'scope_git': ('        want = g + 1;', '        want = g;'),
    'scope_cap': ('        if g >= chain_len { return chain_len; }', '        if g >= chain_len { return g; }'),
    'listed_id': ('      Some(id) => { mine = id_in(id, user); },', '      Some(id) => { mine = false; },'),
    'mode_managed': ('    if f == Files::ManagedOnly {\n      return Mode::AllUnknown;', '    if f == Files::ManagedOnly {\n      changed = true;'),
    'mode_disabled': ('    if vec_get::<Plugin>(plugins, i).disabled {\n      changed = true;', '    if vec_get::<Plugin>(plugins, i).disabled && i == 0 {\n      changed = true;'),
    'mode_failed': ('  if settings == Settings::Failed {\n    return Mode::AllUnknown;', '  if settings == Settings::Failed {\n    return Mode::Plain;'),
    'extra_failed': ('  if failed {\n    return move kept;\n  }', ''),
    'rel_sep': ('      if to[1 + i] == 47 {', '      if to[1 + i] == 46 {'),
    'rel_up': ('        out = string_push_str(move out, "/..");', '        out = string_push_str(move out, "/.");'),
    'rel_root': ('      if i == 0 {\n        out = string_push_str(move out, subview(to, 1, len(to)));', '      if i == 1 {\n        out = string_push_str(move out, subview(to, 1, len(to)));'),
    'climbs_exact': ('(len(t) == at + 2 || t[at + 2] == 47)', '(len(t) > at + 2 && t[at + 2] == 47 && len(t) == at + 2)'),
    'display_home': ('    if len(part) > 2 && !climbs(part, 2) {', '    if !climbs(part, 2) {'),
    'mcp_problem': ('    if opencode_kind(vec_get::<McpFile>(files, i).kind) && vec_get::<McpFile>(files, i).problem {', '    if vec_get::<McpFile>(files, i).problem {'),
    'mcp_last_wins': ('      if k == len(entries) {\n        servers = servers + 1;', '      if true {\n        servers = servers + 1;'),
    'mcp_live': ('    if mine_at(files, entries, j) && vec_get::<McpEntry>(entries, j).live {', '    if mine_at(files, entries, j) {'),
    'other_claude': ('      if k != Kind::ClaudeProject && (', '      if ('),
    'other_empty': ('(vec_get::<McpFile>(files, i).count > 0 || vec_get::<McpFile>(files, i).problem)', '(vec_get::<McpFile>(files, i).count > 0)'),
    'other_scope': ('    || kind == Kind::QwenProject || kind == Kind::KiroProject || kind == Kind::AgyProject {', '    || kind == Kind::QwenProject || kind == Kind::KiroProject {'),
    'facts_first': ('        if (match agents_at { Some(_) => false, None => true }) && top_named', '        if top_named'),
    'facts_qwen': ('folder, "QWEN.md");', 'folder, "GEMINI.md");'),
    'facts_claude_above': ('      } else if claude_named(vec_get::<Entry>(entries, i)) {', '      } else if named_in(vec_get::<Entry>(entries, i), "CLAUDE.md") {'),
    'codex_order': ('codex_dirs, d), "AGENTS.override.md");', 'codex_dirs, d), "AGENTS.md");'),
    'codex_skip': ('      if !string_eq(vec_get::<String>(codex_dirs, d), folder) {', '      if true {'),
    'codex_broken': ('    Some(p) => { if p == Prob::Broken { return false; } },', '    Some(p) => { },'),
    'codex_size0': ('    Some(s) => { if s == 0 { return false; } },', '    Some(s) => { },'),
    'oc_order': ('    if above_of(entries, folder, opencode_dirs, "AGENTS.md") {\n      opencode_above = Some(Above::Agents);', '    if above_of(entries, folder, opencode_dirs, "CLAUDE.md") {\n      opencode_above = Some(Above::Agents);'),
    'oc_dirs': ('      && has_text(dirs, vec_get::<Entry>(entries, k).dir) && named_in', '      && named_in'),
}


def run_mutants(cases):
    src = (HERE / 'root.pruv').read_text()
    failed = False
    killed = 0
    tried = 0
    pick = os.environ.get('MUTANTS_ONLY')    # comma list: rerun a few after an edit
    for name, (before, after) in MUTANTS.items():
        assert src.count(before) == 1, (name, src.count(before))
        if pick and name not in pick.split(','):
            continue
        tried += 1
        try:
            exe = build('rust', f'mut_{name}', src.replace(before, after))
        except RuntimeError as err:
            print(f'mutant {name}: rejected ({str(err)[-80:]!r})')
            killed += 1
            continue
        try:
            hits = len(diffs(exe, 'pruv', cases))
            how = 'detected (%d cases)' % hits if hits else 'SURVIVED'
        except RuntimeError as err:    # a contract panic in the runner is a kill too
            hits = 1
            how = 'detected (runner panic: %s)' % re.sub(r'\s+', ' ', err.args[0].split('panicked at')[-1])[:110]
        print(f'mutant {name}: {how}', flush=True)
        killed += hits > 0
        failed |= hits == 0
        shutil.rmtree(WORK / f'mut_{name}', ignore_errors=True)
    print(f'mutants: {killed}/{tried} killed')
    return failed


# Pruv-only shapes (README): merge_entry takes `has_folder, folder` for `Option<&str>`; EngineOf wraps Vec<Engine> elements
ALLOWED = {('merge_entry', 'has_folder')}


def structure():
    def shapes(file):
        src = (HERE / file).read_text()
        fns = []
        for vis, name, params in re.findall(r'^(pub )?fn (\w+)(?:<[^>]*>)?\(([^)]*)\)', src, re.M):
            if vis:
                fns.append((name, [x for x in re.findall(r'(?:^|,)\s*(?:(?:mut|take|inout) )?(\w+)\s*:', params) if (name, x) not in ALLOWED]))
        types = []
        for kind, name, body in re.findall(r'^pub (enum|struct) (\w+)\s*\{(.*?)\}\s*$', src, re.M | re.S):
            if kind == 'struct':
                fields = re.findall(r'(?:pub )?(\w+)\s*:', body)
            else:
                fields = [v.split('(')[0].split('{')[0].strip() for v in re.split(r',(?![^({]*[)}])', body) if v.strip()]
            types.append((kind, name, fields))
        return fns, sorted(types)
    h, p = shapes('hand/scanpage.rs'), shapes('root.pruv')
    p = (p[0], [t for t in p[1] if t[1] != 'EngineOf'])
    print(f'structure: {len(p[0])} entries, {len(p[1])} types; entry shape/order diff = {int(h != p)}')
    if h != p:
        for a, b2 in zip(h[0] + h[1], p[0] + p[1]):
            if a != b2:
                print('  hand', a, '\n  pruv', b2)
                break
        else:
            print('  lengths', len(h[0]), len(p[0]), len(h[1]), len(p[1]))
    return h != p


# ---------------------------------------------------------------- perf (smoke)
def perf_cells():
    cells = [('spend_M', 'Z spend 200000', 5), ('page_M', 'Z page 20000', 2000), ('page_L', 'Z page 200000', 200),
             ('inside_root_M', 'Z inside 20000', 20), ('merge_entry_M', 'Z merge 2000', 5), ('merge_entry_L', 'Z merge 20000', 1),
             ('verdict_of_M', 'Z verdict 2000', 50), ('main_order_M', 'Z main_order 2000', 20), ('add_M', 'Z add 2000', 100),
             ('display_of_M', 'Z display 2000', 20), ('row_other_tiny', 'Z row_other 1', 200000), ('inspect_order_tiny', 'Z inspect 1', 200000)]
    return [(name, {'line': line}, n) for name, line, n in cells]


def smoke(binaries, rounds):
    rows = []
    for backend, exe in binaries.items():
        for name, cs, n in perf_cells():
            samples = {'hand': [], 'pruv': []}
            for i in range(rounds):
                for lane in (('hand', 'pruv') if i % 2 == 0 else ('pruv', 'hand')):
                    ans, *nums = output(exe, lane, [cs['line']], n)[0]
                    samples[lane].append((ans, list(map(int, nums))))
            if len({a for lane in samples.values() for a, _ in lane}) != 1:
                raise RuntimeError(f'smoke answers differ {backend}/{name}')
            for metric, h, p in zip(('ns', 'allocs', 'peak_bytes'), *[map(statistics.median, zip(*[x for _, x in samples[l]])) for l in ('hand', 'pruv')]):
                ratio = p / h if h else (float('inf') if p else 1)
                rows.append(dict(backend=backend, cell=name, metric=metric, hand=h, pruv=p, ratio=ratio if ratio != float('inf') else 'inf'))
                print(f'smoke {backend}/{name} {metric}: {p}/{h} = {ratio:.4f}x', flush=True)
    (WORK / 'smoke.json').write_text(json.dumps(rows, indent=1) + '\n')


def main():
    WORK.mkdir(exist_ok=True)
    (WORK / 'tmp').mkdir(exist_ok=True)
    os.environ['TMPDIR'] = str(WORK / 'tmp')
    failed = False
    if args.only in (None, 'structure'):
        failed |= structure()
    if args.only == 'structure':
        return failed
    cases = judged_cases() if args.only != 'perf' else []
    if cases:
        print(f'judged: {len(cases)} cases {dict(Counter(c["k"] for c in cases))}', flush=True)
    binaries = {}
    for backend in (('rust',) if args.only == 'mutants' else ('rust', 'llvm')):
        try:
            binaries[backend] = build(backend, backend)
        except RuntimeError as err:
            print(f'rs/{backend}: {err}', flush=True)
            failed = True
            continue
        if args.only in (None, 'cases'):
            for lane in ('hand', 'pruv'):
                d = diffs(binaries[backend], lane, cases)
                print(f'rs/{backend}/{lane}: {len(cases)} cases, {len(d)} unexplained differences', d[:6], flush=True)
                failed |= bool(d)
    if args.only in (None, 'mutants') and 'rust' in binaries:
        failed |= run_mutants(cases)
    if args.only in (None, 'perf') and binaries:
        smoke(binaries, args.rounds)
    return failed


if __name__ == '__main__':
    sys.exit(main())
