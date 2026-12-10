"""LMAP-BZ runner: generated cases (boundaries + random) judged by Node on the Lair source at 653ace14
(src/backend/skill-catalog.ts lines 22-23 and 31-40), hand Rust and Pruv compared on rs/rust and rs/llvm; mutants of
root.pruv; a structure check; perf cells against hand (is_official_skill_source M = 100 paths, L = 100,000 paths;
pick_catalog_entry M = 5 x 5, L = 1,000 x 1,000). Every entry takes i64 / bool / `str` / `Vec<String>` and returns
bool / i64, so every case runs on both back ends.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--cells M,L] [--lair-copy DIR]
          [--no-verify] [--mutants a:b]"""
import os
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, json, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = '653ace14'
CATALOG = 'src/backend/skill-catalog.ts'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=4000)
ap.add_argument('--rounds', type=int, default=11)
ap.add_argument('--cells', default='M,L', help='perf cells')
ap.add_argument('--lair-copy', help=f'a folder holding {CATALOG} at LAIR_COMMIT (lanes without the Lair repo)')
ap.add_argument('--mutants', help='a slice a:b of MUTANTS')
ap.add_argument('--no-verify', action='store_true', help='pass --no-verify to pruvc')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/skillsource.rs'

# The judged lines at LAIR_COMMIT: (first line, last line, sha256 prefix of the lines joined by '\n' plus a final '\n',
# the first line's text). Each range is asserted by number, text and hash, so a different file cannot pass.
SOURCE_LINES = 41
RANGES = [
    (22, 23, 'f643985c8fcb9027', '  if (!list?.length) return undefined;'),
    (31, 40, '0a871fe8d8795894', 'export function isOfficialSkillSource(engine: string, kind: string, path?: string): boolean {'),
]


def source_text(f):
    if args.lair_copy:
        return (Path(args.lair_copy) / f).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{f}'], capture_output=True, text=True,
                          check=True).stdout


def lair_copy():
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    lines = source_text(CATALOG).split('\n')
    assert len(lines) == SOURCE_LINES, len(lines)
    parts, count = [], 0
    for a, b, h, first in RANGES:
        w = '\n'.join(lines[a - 1:b])
        assert lines[a - 1] == first, (a, lines[a - 1][:60])
        assert hashlib.sha256((w + '\n').encode()).hexdigest()[:16] == h, (a, b)
        parts.append(w)
        count += b - a + 1
    print(f'source: {count} lines in {len(RANGES)} ranges of {CATALOG} match {LAIR_COMMIT} (number, first line, hash)')
    # l22-23 bind `list` (the byHash hit) and `names`; the glue builds `list` from the entry names and returns the index
    s = ('export function pickGlue(names: readonly string[], entryNames: string[]): number | undefined {\n'
         '  const list = entryNames.map(name => ({ name }));\n'
         + parts[0] + '\n'
         '  return list.indexOf(entry);\n}\n\n'
         + parts[1] + '\n')
    (dst / 'lair.ts').write_text(s)
    return dst


# ---------------------------------------------------------------- cases
def hx(s):
    return s.encode('utf-8').hex() or '-'


ENGINES = ['claude', 'codex', 'grok', 'agy', '', 'Claude', 'CODEX', 'gemini', 'kiro', 'cursor', 'grok ', ' agy', 'opencode']
KINDS = ['plugin', 'system', '', 'user', 'project', 'Plugin', 'SYSTEM', 'builtin', 'plugins', 'system ']
FOLDERS = [
    '/plugins/cache/claude-plugins-official/', '/plugins/marketplaces/claude-plugins-official/',
    '\\plugins\\cache\\claude-plugins-official\\', '/plugins\\marketplaces/claude-plugins-official\\',
    '/plugins/cache/claude-plugins-official', 'plugins/cache/claude-plugins-official/', '/plugins/cache/claude-plugins-officia/',
    '/plugins/Cache/claude-plugins-official/', '/plugins/market/claude-plugins-official/', '/plugin/cache/claude-plugins-official/',
    '/plugins/cache/x/claude-plugins-official/', '/plugins/plugins/cache/claude-plugins-official/',
    '/plugins//cache/claude-plugins-official/', '/plugins/cache/claude-plugins-official-x/',
    '/plugins/marketplaces/claude-plugins-officials/',
    '/skills/.system/', '\\skills\\.system\\', '/skills/.system', 'skills/.system/', '/skills/.System/', '/skill/.system/',
    '/skills/system/', '/skills//.system/', '/skills/.system/x',
    '/bundled/skills/', '\\bundled\\skills\\', '/bundled/skill/', 'bundled/skills/', '/Bundled/skills/', '/bundled/skills',
    '/.grok/', '\\.grok\\', '/.grok', '.grok/', '/grok/', '/.Grok/', '/engine-homes/grok/', '\\engine-homes\\grok\\',
    '/engine-homes/grok', '/engine-homes/grokx/', '/engine-home/grok/', 'engine-homes/grok/',
    '/.gemini/antigravity-cli/builtin/skills/', '\\.gemini\\antigravity-cli\\builtin\\skills\\',
    '/.gemini/antigravity-cli/builtin/skills', '.gemini/antigravity-cli/builtin/skills/',
    '/.gemini/antigravity-cli/builtin/skill/', '/.gemini/antigravity/builtin/skills/', '/.Gemini/antigravity-cli/builtin/skills/',
]
HOMES = ['', '/Users/dev', 'C:\\Users\\Dev', '/home/dev', '/Users/dev/Library/Application Support/Lair/engine-homes/grok/acc_1',
         'D:\\결과\\😀', '\\\\srv\\share']
TAILS = ['', '/', 'pdf/SKILL.md', '\\docx\\SKILL.md', 'x', '결과/SKILL.md']
PATHS = [
    '/Users/dev/.claude/plugins/cache/claude-plugins-official/document-skills/1.2.0/skills/pdf/SKILL.md',
    'C:\\Users\\Dev\\.claude\\plugins\\marketplaces\\claude-plugins-official\\plugins\\x\\skills\\y\\SKILL.md',
    '/Users/dev/.codex/skills/.system/imagegen/SKILL.md', 'C:\\Users\\Dev\\.codex\\skills\\.system\\x\\SKILL.md',
    '/Users/dev/.grok/bundled/skills/pdf/SKILL.md', 'C:\\Users\\Dev\\.grok\\bundled\\skills\\pdf\\SKILL.md',
    '/Lair/engine-homes/grok/acc_1/bundled/skills/x/SKILL.md', '/Lair/engine-homes/grok/bundled/skills/',
    '/bundled/skills/.grok/', '/.grok/bundled/skills/', '/.grok/bundled/skills', '/bundled/skills/engine-homes/grok/',
    '/Users/dev/.gemini/antigravity-cli/builtin/skills/x/SKILL.md', 'C:\\Users\\Dev\\.gemini\\antigravity-cli\\builtin\\skills\\x',
    '', '/', '\\', '/plugins/', '/plugins/cache/', '/plugins/cache/claude-plugins-official/',
    '/plugins/marketplaces/claude-plugins-official/', '/skills/.system/', '/.gemini/antigravity-cli/builtin/skills/',
]
NAMES = ['pdf', 'PDF', 'docx', 'pdf ', '', 'skill-creator', '결과', '😀', 'a,b', 'x', 'imagegen', 'pd']


def gen_cases():
    r = random.Random(args.seed)
    cases = ['C']
    for e in ENGINES:
        for k in KINDS:
            for p in PATHS:
                if r.random() < 0.5 or e in ('claude', 'codex', 'grok', 'agy') and k in ('plugin', 'system', ''):
                    for has in (1, 0):
                        cases.append(f'S {hx(e)} {hx(k)} {has} {hx(p)}')
    for e in ['claude', 'codex', 'grok', 'agy', 'kiro']:
        for k in ['plugin', 'system', 'user']:
            for f in FOLDERS:
                for home in HOMES:
                    if r.random() < 0.3:
                        cases.append(f'S {hx(e)} {hx(k)} 1 {hx(home + f + r.choice(TAILS))}')
    # pick: empty lists, no match, first match, a later match, duplicates, a match only at the end
    picks = [([], []), (['pdf'], []), ([], ['pdf']), ([], ['a', 'b']), (['pdf'], ['pdf']), (['pdf'], ['docx', 'pdf']),
             (['pdf', 'docx'], ['x', 'docx', 'pdf']), (['PDF'], ['pdf', 'docx']), (['pdf'], ['pdf ', 'pd', 'pdf']),
             ([''], ['a', '']), ([''], ['a']), (['a', 'a'], ['b', 'a', 'a']), (['결과'], ['😀', '결과']),
             (['x'], ['y', 'z', 'w']), (['skill-creator', 'pdf'], ['pdf', 'skill-creator'])]
    for names, entries in picks:
        cases.append('N ' + (','.join(hx(x) for x in names) or '-') + ' ' + (','.join(hx(x) for x in entries) or '-'))
    pieces = ['/', '\\', '.', 'plugins', 'cache', 'marketplaces', 'claude-plugins-official', 'skills', '.system', 'system',
              'bundled', '.grok', 'grok', 'engine-homes', '.gemini', 'antigravity-cli', 'builtin', 'x', '결과', '😀', ' ']
    for i in range(args.random):
        if i % 5 == 4:
            names = [r.choice(NAMES) for _ in range(r.randint(0, 3))]
            entries = [r.choice(NAMES) for _ in range(r.randint(0, 6))]
            cases.append('N ' + (','.join(hx(x) for x in names) or '-') + ' ' + (','.join(hx(x) for x in entries) or '-'))
            continue
        if r.random() < 0.5:
            p = ''.join(r.choice(pieces) for _ in range(r.randint(0, 14)))
        else:
            p = r.choice(HOMES) + r.choice(FOLDERS) + r.choice(TAILS)
            if r.random() < 0.3:
                p = p.replace('/', '\\')
        e = r.choice(ENGINES[:4]) if r.random() < 0.85 else r.choice(ENGINES)
        k = r.choice(KINDS[:3]) if r.random() < 0.85 else r.choice(KINDS)
        cases.append(f'S {hx(e)} {hx(k)} {1 if r.random() < 0.9 else 0} {hx(p)}')
    return cases


GLUE_LLVM = ''
GLUE_RUST = ''


def manifest(root):
    root = Path(root)
    if root == ROOT:
        return MANIFEST
    m = root.parent / 'pruv.json'
    m.write_text(json.dumps({**json.loads(MANIFEST.read_text()), 'root': root.name}))
    return m


def build(backend, tag, root=None):
    root = root or ROOT
    out = WORK / tag
    out.mkdir(exist_ok=True)
    flags = ['--manifest', str(manifest(root))] + (['--no-verify'] if args.no_verify else [])
    sol = g.compile_pruv('rs', str(root), str(out), backend, flags)
    if sol['rc']:
        return None, sol['errors'] or sol['stderr']
    extra = []
    if sol['ll']:
        extra, err = g.build_llvm_objects(sol['ll'], 'skillsource', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs']).replace('@HAND@', str(HAND))
                       .replace('@OUTIMPL@', GLUE_LLVM if sol['ll'] else GLUE_RUST))
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-3000:])
    return exe, None


def judged_cases():
    cases = gen_cases()
    (WORK / 'cases.json').write_text(json.dumps({'cases': cases}))
    lair = lair_copy()
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.json')], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    expect = p.stdout.split('\n')[:-1]
    assert len(expect) == len(cases), (len(expect), len(cases))
    (WORK / 'cases.txt').write_text('\n'.join(cases) + '\n')
    return cases, expect


def compare(exe, cases, expect, lanes=('hand', 'pruv')):
    try:
        p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=300)
    except subprocess.TimeoutExpired:
        return None, 'timeout 300 s'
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
                diffs.append((lane, cs[:200], want, res[lane]))
    return diffs, None


def run_cases(cases, expect):
    failed = False
    per, ones = {}, {}
    for cs, e in zip(cases, expect):
        per[cs[0]] = per.get(cs[0], 0) + 1
        ones[f'{cs[0]}={e}'] = ones.get(f'{cs[0]}={e}', 0) + 1
    print('judge results:', dict(sorted(ones.items(), key=lambda kv: -kv[1])[:12]))
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        diffs, err = compare(exe, cases, expect)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        by = {}
        for lane, cs, _, _ in diffs:
            by[f'{lane}:{cs[0]}'] = by.get(f'{lane}:{cs[0]}', 0) + 1
        print(f'rs/{backend}: {len(cases)} cases {per}, {len(diffs)} unexplained differences {by}')
        for d in diffs[:6]:
            print('  DIFF', d)
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits of root.pruv)
MUTANTS = [
    ('key_none', '  if b == 92 {\n    return 47;', '  if b == 93 {\n    return 47;'),
    ('word_short', '  if at + len(w) > hi {', '  if at + len(w) > hi + 1 {'),
    ('has_last', '  while at + len(w) <= hi\n', '  while at + len(w) < hi\n'),
    # `at + 9 < hi` is equivalent (at at + 9 == hi the word after `/plugins/` cannot fit), so the start is mutated instead
    ('plugin_skip_first', '  let mut at: i64 = 0;\n  while at + 9 <= hi', '  let mut at: i64 = 1;\n  while at + 9 <= hi'),
    ('plugin_cache', '"cache/claude-plugins-official/"', '"cache/claude-plugins-official"'),
    ('plugin_market', '      || word_at(t, hi, at + 9, "marketplaces/claude-plugins-official/"))',
     '      && word_at(t, hi, at + 9, "marketplaces/claude-plugins-official/"))'),
    ('has_path_off', '  if has_path {\n    hi = len(path);', '  if true {\n    hi = len(path);'),
    ('claude_kind', '    return kind == PLUGIN && official_plugin(path, hi);', '    return official_plugin(path, hi);'),
    ('codex_kind', '    return kind == SYSTEM || has(path, hi, "/skills/.system/");', '    return has(path, hi, "/skills/.system/");'),
    ('codex_dir', '"/skills/.system/"', '"/skills/system/"'),
    ('grok_or', '(has(path, hi, "/.grok/") || has(path, hi, "/engine-homes/grok/"))', 'has(path, hi, "/.grok/")'),
    ('grok_and', 'return has(path, hi, "/bundled/skills/") && (', 'return has(path, hi, "/bundled/skills/") || ('),
    ('agy_dir', '"/.gemini/antigravity-cli/builtin/skills/"', '"/.gemini/antigravity-cli/builtin/skills"'),
    ('other_true', '    return has(path, hi, "/.gemini/antigravity-cli/builtin/skills/");\n  }\n  return false;',
     '    return has(path, hi, "/.gemini/antigravity-cli/builtin/skills/");\n  }\n  return kind == SYSTEM;'),
    ('pick_empty', '  if len(entry_names) == 0 {\n    return -1;', '  if len(entry_names) == 0 {\n    return 0;'),
    ('pick_fallback', '    k = k + 1;\n  }\n  return 0;', '    k = k + 1;\n  }\n  return len(entry_names) - 1;'),
    ('pick_skip_first', '  let mut k: i64 = 0;\n  while k < len(entry_names)', '  let mut k: i64 = 1;\n  while k < len(entry_names)'),
    ('listed_first', '    if string_eq(vec_get::<String>(names, i), name) {', '    if i == 0 && string_eq(vec_get::<String>(names, i), name) {'),
]


def run_mutants(cases, expect):
    mdir = WORK / 'mutants'
    mdir.mkdir(exist_ok=True)
    results = []
    src = ROOT.read_text()
    a, b = (int(x) if x else None for x in (args.mutants or ':').split(':'))
    for name, old, new in MUTANTS[a:b]:
        assert src.count(old) == 1, name
        d = mdir / name
        d.mkdir(exist_ok=True)
        (d / 'root.pruv').write_text(src.replace(old, new))
        exe, err = build('rust', f'mut_{name}', d / 'root.pruv')
        if err:
            code = err[0].get('code') if isinstance(err, list) and err else str(err)[:60]
            status = f'rejected ({code})'
        else:
            res, rerr = compare(exe, cases, expect, lanes=('pruv',))
            status = 'detected (runner failed)' if rerr else f'detected ({len(res)} cases)' if res else 'SURVIVED'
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
        for n in args.cells.split(','):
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
                print(f"  {lane[:-5]:<9} cell={n:<2} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']}"
                      f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}")


def check_structure():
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
