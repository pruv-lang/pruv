"""LMAP-DF runner: generated cases (boundaries + random) judged by Node on the Lair source at 0db0d8f2, hand Rust and
Pruv compared on rs/rust and rs/llvm (every entry runs on both); mutants of root.pruv; perf cells (M/L) against hand.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import sys
sys.dont_write_bytecode = True
import argparse, importlib.util, json, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path('/Users/spica4345/Projects/lair')
LAIR_COMMIT = '0db0d8f2'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=4000)
ap.add_argument('--rounds', type=int, default=21)
ap.add_argument('--cells', default='10000,1000000', help='perf cells: calls per round (M, L)')
ap.add_argument('--lair-copy', help='a folder holding the five src/ files at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/threadslot.rs'

# The exact source lines judged, in lair.ts order; each piece (path set) asserted once against the file at LAIR_COMMIT.
# Glue (path None) is not Lair source: the engine-text.ts table around the two `names` lines is 1200 lines of other
# texts, and wire / wireKo (src/shared/i18n/wire) build the screen text; the stubs keep the key and params as given so
# the judge reads which key modeBlockTitle picked and what it passed. Types sit in type positions only and are stripped.
CONTRACTS = 'src/shared/contracts.ts'
ENGINES = 'src/logic/engines.ts'
TEXT = 'src/shared/engine-text.ts'
RECORDS = 'src/logic/records.ts'
NAMES = 'src/backend/engine-names.ts'
PIECES = [
    (CONTRACTS, "export const ENGINE_IDS: readonly EngineId[] = ['codex', 'claude', 'agy', 'grok', 'opencode', 'kiro', 'qwen', 'gemini', 'copilot', 'cursor'];"),
    (CONTRACTS, 'export const RETIRED_ENGINE_IDS: readonly RetiredEngineId[] = [];'),
    (CONTRACTS, "export const RETIRED_ENGINE_LABELS: Record<RetiredEngineId, string> = { none: '' };"),
    (CONTRACTS, "export const ENGINE_LABELS: Record<EngineId, string> = { codex: 'Codex', claude: 'Claude', grok: 'Grok', agy: 'Antigravity', opencode: 'OpenCode', kiro: 'Kiro', qwen: 'Qwen Code', gemini: 'Gemini CLI', copilot: 'GitHub Copilot', cursor: 'Cursor', ...RETIRED_ENGINE_LABELS } as Record<EngineId, string>;"),
    (CONTRACTS, "export const LAIR_ORIGIN = 'lair';"),
    (ENGINES, '''export function isRetiredEngine(id: unknown): id is RetiredEngineId {
  return typeof id === 'string' && (RETIRED_ENGINE_IDS as readonly string[]).includes(id);
}'''),
    (TEXT, '''export function engineText<T>(entry: EngineTextEntry<T>, language: EngineLanguage): T {
  const value = entry[language] ?? entry.ko ?? entry.keep;
  if (value === undefined) throw new Error('엔진 글 항목에 값이 없어.');
  return value;
}'''),
    (None, 'const MODE_NAMES_KO = {}, MODE_NAMES_EN = {};\nexport const ENGINE_TEXT = { names: {'),
    (TEXT, '''    ko: { mode: MODE_NAMES_KO, lairOrigin: '운영 Lair', retired: (name: string) => `${name}(지원 끝)` },
    en: { mode: MODE_NAMES_EN, lairOrigin: 'Lair (production)', retired: (name: string) => `${name} (retired)` },'''),
    (None, '} };\nconst wire = (key, params) => ({ key, params });\nconst wireKo = w => w.key;'),
    (RECORDS, 'export function copiedTurn(turn: { copiedFrom?: unknown; imported?: unknown }): boolean { return Boolean(turn.copiedFrom || turn.imported); }'),
    (RECORDS, '''export function threadSlot(engine: EngineId, account?: string): string {
  return account ? `${engine}:${account}` : engine;
}'''),
    (RECORDS, '''export function summarizesThread(engine: EngineId): boolean {
  return engine === 'claude';
}'''),
    (NAMES, '''const MODE_BLOCK_KEYS = {
  research: {
    tool: 'wireWork.activity.modeBlocked.research',
    checkDelegation: 'wireWork.activity.modeBlocked.research.checkDelegation',
    writeDelegation: 'wireWork.activity.modeBlocked.research.writeDelegation',
    commandDelegation: 'wireWork.activity.modeBlocked.research.commandDelegation',
    fileChange: 'wireWork.activity.modeBlocked.research.fileChange',
    commandRun: 'wireWork.activity.modeBlocked.research.commandRun',
    mcpTool: 'wireWork.activity.modeBlocked.research.mcpTool',
  },
  plan: {
    tool: 'wireWork.activity.modeBlocked.plan',
    checkDelegation: 'wireWork.activity.modeBlocked.plan.checkDelegation',
    writeDelegation: 'wireWork.activity.modeBlocked.plan.writeDelegation',
    commandDelegation: 'wireWork.activity.modeBlocked.plan.commandDelegation',
    fileChange: 'wireWork.activity.modeBlocked.plan.fileChange',
    commandRun: 'wireWork.activity.modeBlocked.plan.commandRun',
    mcpTool: 'wireWork.activity.modeBlocked.plan.mcpTool',
  },
} as const;
/** 모드 제한으로 막은 진행 기록의 제목. 도구 이름이 비어 있으면(빈 글자·undefined) 종류 글을 쓴다. 가리기 함수는 인자로 받는다. */
export function modeBlockTitle(mode: 'research' | 'plan', tool: string | undefined, kind: ModeBlockKind | undefined, redact: (text: string) => string): { title: string; titleI18n: WireText } {
  const keys = MODE_BLOCK_KEYS[mode];
  const titleI18n = tool ? wire(keys.tool, { tool: redact(tool) }) : kind ? wire(keys[kind]) : wire(keys.tool, { tool: '' });
  return { title: wireKo(titleI18n), titleI18n };
}
/** 엔진이나 가져온 출처의 이름. 은퇴 엔진(옛 기록에만 남음)은 지원 끝 표시를 붙인다. 모르는 값은 그대로 둔다. */
export function originLabel(id: string, language: InstructionLanguage): string {
  const N = engineText(ENGINE_TEXT.names, language);
  return (ENGINE_IDS as readonly string[]).includes(id) ? ENGINE_LABELS[id as EngineId] : isRetiredEngine(id) ? N.retired(RETIRED_ENGINE_LABELS[id]) : id === LAIR_ORIGIN ? N.lairOrigin : id;
}'''),
]


def source_text(path):
    if args.lair_copy:
        return (Path(args.lair_copy) / path).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{path}'], capture_output=True, text=True,
                          check=True).stdout


def lair_copy():
    """lair.ts: the judged lines as of LAIR_COMMIT plus the glue (no spec.ts: the port has no known difference)"""
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    texts = {}
    for path, w in PIECES:
        if path is None:
            continue
        if path not in texts:
            texts[path] = source_text(path).split('\n')
        lines = texts[path]
        n = w.count('\n') + 1
        hits = sum(1 for i in range(len(lines)) if '\n'.join(lines[i:i + n]) == w)
        assert hits == 1, (path, w[:60], hits)
    src = [w for p, w in PIECES if p]
    print(f'source: {sum(w.count(chr(10)) + 1 for w in src)} lines in {len(src)} pieces match {LAIR_COMMIT} once each '
          f'(+ {len(PIECES) - len(src)} glue)')
    (dst / 'lair.ts').write_text('\n'.join(w for _, w in PIECES) + '\n')
    return dst


# ---------------------------------------------------------------- cases
ENGINE_IDS = ['codex', 'claude', 'agy', 'grok', 'opencode', 'kiro', 'qwen', 'gemini', 'copilot', 'cursor']


def hx(s):
    return s.encode('utf-8').hex()


def hd(s):
    return hx(s) or '-'


# turn fields (judge.mjs FIELD): a absent, u undefined, n null, e '', s a text, 0, 1, o an object, f false, t true
FIELDS = ['a', 'u', 'n', 'e', 's', '0', '1', 'o', 'f', 't']
TRUTHY = {'s', '1', 'o', 't'}
# accounts: None (undefined), '', default-style ids, ':' inside, spaces, non-ASCII, a long one
ACCOUNTS = [None, '', 'acc_0b5c1d0c4a557dc4', 'default', 'work', ':', 'a:b', ' ', '0', '계정', 'é', 'x' * 300]
# origin ids: every engine id, 'lair', the RetiredEngineId placeholder 'none', '', near misses, non-ASCII, long
O_IDS = ENGINE_IDS + ['lair', 'none', '', 'Lair', 'LAIR', 'lair ', ' lair', 'lai', 'lairs', 'Codex', 'CLAUDE', 'ag',
                      'agyy', 'codex ', 'cursor-agent', 'claude-code', 'gemini-cli', 'opencod', 'copilot\t', 'kiro\x00',
                      '코덱스', '운영 Lair', 'Antigravity', 'Lair (production)', 'undefined', 'null', '0', 'x' * 9, 'q']
R_NAMES = ['', 'Gemini CLI', 'Codex', '코덱스', 'a b', ' (retired)', '(지원 끝)', 'x' * 200]
ALPHA = 'abcdeilorxyz:_- 가é0'


def r_text(r, n_max=12):
    return ''.join(r.choice(ALPHA) for _ in range(r.randint(0, n_max)))


def t_case(a, b):
    return {'p': 'T', 'copiedFrom': a, 'imported': b}


def s_case(engine, account):
    return {'p': 'S', 'engine': engine, 'account': '~' if account is None else hd(account)}


def m_case(mode, tool, kind):
    return {'p': 'M', 'mode': mode, 'tool': '~' if tool is None else hd(tool), 'kind': kind}


TOOLS = [None, '', 'shell', 'apply_patch', 'mcp__x__y', ' ', '도구', '<b>']


def pins():
    out = [{'p': 'C'}]
    out += [t_case(a, b) for a in FIELDS for b in FIELDS]
    out += [s_case(e, a) for e in range(10) for a in ACCOUNTS]
    out += [{'p': 'Z', 'engine': e} for e in range(10)]
    out += [m_case(md, t, k) for md in (0, 1) for t in TOOLS for k in range(-1, 6)]
    out += [{'p': 'O', 'language': lg, 'id': hd(i)} for lg in (0, 1) for i in O_IDS]
    out += [{'p': 'R', 'language': lg, 'name': hd(nm)} for lg in (0, 1) for nm in R_NAMES]
    return out


def gen_cases():
    r = random.Random(args.seed)
    cases = pins()
    for _ in range(args.random):
        k = r.random()
        if k < 0.1:
            cases.append(t_case(r.choice(FIELDS), r.choice(FIELDS)))
        elif k < 0.35:
            cases.append(s_case(r.randrange(10), r.choice(ACCOUNTS + [r_text(r)] * 4)))
        elif k < 0.4:
            cases.append({'p': 'Z', 'engine': r.randrange(10)})
        elif k < 0.6:
            cases.append(m_case(r.randrange(2), r.choice(TOOLS + [r_text(r)] * 2), r.randrange(-1, 6)))
        elif k < 0.9:
            i = r.choice(O_IDS + [r_text(r)] * 6)
            if r.random() < 0.2 and i:
                a = r.randrange(len(i))
                i = i[a:r.randint(a + 1, len(i))]
            cases.append({'p': 'O', 'language': r.randrange(2), 'id': hd(i)})
        else:
            cases.append({'p': 'R', 'language': r.randrange(2), 'name': hd(r.choice(R_NAMES + [r_text(r)] * 3))})
    return cases


def harness_line(cs):
    p = cs['p']
    if p == 'C':
        return 'C'
    if p == 'T':
        # the host reads the truthiness of each `unknown` field
        return f"T {int(cs['copiedFrom'] in TRUTHY)} {int(cs['imported'] in TRUTHY)}"
    if p == 'S':
        return f"S {cs['engine']} {cs['account']}"
    if p == 'Z':
        return f"Z {cs['engine']}"
    if p == 'M':
        return f"M {cs['mode']} {cs['tool']} {cs['kind']}"
    if p == 'O':
        return f"O {cs['language']} {cs['id']}"
    if p == 'R':
        return f"R {cs['language']} {cs['name']}"
    raise ValueError(p)


def manifest(root):
    """pruvc wants the manifest's root to be the input file, so a copied root.pruv gets its own pruv.json."""
    root = Path(root)
    if root == ROOT:
        return MANIFEST
    mf = root.parent / 'pruv.json'
    mf.write_text(json.dumps({**json.loads(MANIFEST.read_text()), 'root': root.name}))
    return mf


OUTIMPL = 'impl Text for sol::pruv_owned::PruvOwned<u8> { fn utf8(&self) -> &[u8] { self.as_slice() } }'


def build(backend, tag, root=None):
    """root: optional mutant root.pruv. Returns (exe, err)."""
    root = root or ROOT
    out = WORK / tag
    out.mkdir(exist_ok=True)
    sol = g.compile_pruv('rs', str(root), str(out), backend, ['--manifest', str(manifest(root))])
    if sol['rc']:
        return None, sol['errors'] or sol['stderr']
    extra = []
    if sol['ll']:
        extra, err = g.build_llvm_objects(sol['ll'], 'threadslot', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs']).replace('@HAND@', str(HAND))
                       .replace('@OUTIMPL@', OUTIMPL if sol['ll'] else ''))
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
    expect = p.stdout.split('\n')[:-1]
    assert len(expect) == len(cases), (len(expect), len(cases))
    (WORK / 'cases.txt').write_text('\n'.join(harness_line(cs) for cs in cases) + '\n')
    return cases, expect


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


def run_cases(cases, expect):
    failed = False
    for _, backend in c.PAIRS:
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
        print(f'rs/{backend}: {len(cases)} cases {per}, {len(diffs)} unexplained differences {by}')
        for lane, cs, want, got in diffs[:10]:
            print('  DIFF', lane, str(cs)[:300], '\n    want', want[:200], '\n    got ', got[:200])
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits of root.pruv)
MUTANTS = [
    ('id_name', '"copilot", "cursor"];\n  return string_from(names[k]);', '"copilot", "cursr"];\n  return string_from(names[k]);'),
    ('label_table', '"GitHub Copilot", "Cursor"];', '"GitHub Copilot", "Cursor "];'),
    ('origin_table', '"copilot", "cursor"];\n  let mut k', '"copilot", "cursr"];\n  let mut k'),
    ('slot_colon', 's = string_push_char(move s, 58);', 's = string_push_char(move s, 59);'),
    ('slot_empty', 'if len(a) > 0 {\n        s = string_push_char', 'if len(a) >= 0 {\n        s = string_push_char'),
    ('claude_code', 'const CLAUDE: i64 = 1;', 'const CLAUDE: i64 = 2;'),
    ('copied_or', 'return has_copied_from || has_imported;', 'return has_copied_from && has_imported;'),
    ('keys_per_mode', 'const KEYS_PER_MODE: i64 = 7;', 'const KEYS_PER_MODE: i64 = 6;'),
    ('key_table', '"wireWork.activity.modeBlocked.plan.fileChange",', '"wireWork.activity.modeBlocked.plan.commandRun",'),
    ('kind_plus_one', 'return base + 1 + kind;', 'return base + kind;'),
    ('tool_empty', 'if len(t) > 0 {\n        return base;', 'if len(t) >= 0 {\n        return base;'),
    ('lair_literal', 'string_eq(id, "lair")', 'string_eq(id, "Lair")'),
    ('origin_language', 'if language == 0 {\n      return string_from("운영 Lair");', 'if language == 1 {\n      return string_from("운영 Lair");'),
    ('origin_en_text', 'return string_from("Lair (production)");', 'return string_from("Lair (Production)");'),
    ('retired_suffix', 's = string_push_str(move s, " (retired)");', 's = string_push_str(move s, " (Retired)");'),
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


# ---------------------------------------------------------------- perf
def run_perf():
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); continue
        rows = {}
        for calls in args.cells.split(','):
            p = subprocess.run([str(exe), 'perf', str(args.rounds), calls], capture_output=True, text=True, timeout=1800)
            if p.returncode:
                print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); break
            for line in p.stdout.splitlines():
                j = json.loads(line)
                rows[(j['lane'], j['n'])] = j
        print(f'\nrs/{backend} perf (hand and Pruv alternating, median ns per call over {args.rounds} rounds; '
              f'ratio = Pruv / hand; allocs per round)')
        for (lane, n), j in rows.items():
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                print(f"  {lane[:-5]:<13} n={n:<8} pruv {j['per_call_ns']:>8} hand {h['per_call_ns']:>8} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']}"
                      f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}")


def check_structure():
    """the fn names of root.pruv and the hand, in file order (same pieces, same order)"""
    pat = re.compile(r'^(?:pub )?fn (\w+)', re.M)
    pv, hd_ = pat.findall(ROOT.read_text()), pat.findall(HAND.read_text())
    print(f'structure: {len(pv)} fns in root.pruv, {len(hd_)} in hand, '
          + ('same names in the same order' if pv == hd_ else f'DIFFER {pv} != {hd_}'))
    return pv != hd_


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
