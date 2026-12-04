"""LMAP-AG runner: generated cases (boundaries + random) judged by Node on src/backend/migrate/rule-targets.ts at Lair
657ef63e, hand Rust and Pruv compared on rs/rust and rs/llvm; mutants of root.pruv; a small perf cell (M/L) against hand.
rs/llvm: root.pruv as written is refused (the `targets_for` entry takes and returns structs holding a Vec: LG-27 LLVM
half); run.py checks that exact error, then builds the llvm copy with `targets_for` not an entry and runs it through the
flat driver `targets_for_codes` (LMAPK-N2).
usage: run.py [--only cases|mutants|perf|hand] [--seed N] [--random N] [--rounds N] [--sizes M,L] [--lair-copy DIR]"""
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, itertools, json, random, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path('/Users/spica4345/Projects/lair')
LAIR_COMMIT = '657ef63e'
LAIR_FILE = 'src/backend/migrate/rule-targets.ts'
LAIR_SHA256 = '8c3a88e513903423ea4fecbc19ddb9b23d6d1ca12a738cce5429a6567c8cf31a'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf', 'hand'], help='hand: judge hand Rust only (no compiler)')
ap.add_argument('--mutant', action='append', help='run only these mutants (repeatable)')
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=4000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--sizes', default='2000,200000', help='perf lines (and targets_for inputs) for the M and L cells')
ap.add_argument('--lair-copy', help=f'a folder holding {LAIR_FILE} at {LAIR_COMMIT} (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
PROOFS = WORK / 'proofs'
PROOFS.mkdir(exist_ok=True)

# rs/llvm refusal of the unedited root (LG-27 LLVM half: owned collections in a host entry signature).
LLVM_REFUSAL = 'host entry crate::targets_for has owned collections in its signature, which have no C ABI'
LLVM_EDIT = ('pub fn targets_for(input: TargetInput) -> TargetPlan ! alloc', 'fn targets_for(input: TargetInput) -> TargetPlan ! alloc')


# ---------------------------------------------------------------- the judge's Lair copy (LMAP-O form)
def lair_copy():
    """targets.ts: lines 6-138 of the file as of LAIR_COMMIT (whole file pinned by SHA-256); the two type-only imports
    (lines 3-4) become string aliases."""
    if args.lair_copy:
        text = (Path(args.lair_copy) / LAIR_FILE).read_text()
    else:
        text = subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{LAIR_FILE}'], capture_output=True,
                              text=True, check=True).stdout
    assert hashlib.sha256(text.encode()).hexdigest() == LAIR_SHA256, 'Lair source changed'
    lines = text.split('\n')
    assert lines[2] == "import type { EngineImportEngine } from '../../shared/engine-import';", lines[2]
    assert lines[3] == "import type { RuleNoteCode, RuleWriteAction } from '../../shared/requests/migrate';", lines[3]
    assert lines[55].startswith('export function targetsFor(') and lines[132].startswith('export function hasAgentsLink(')
    assert lines[137] == '}' and lines[138] == '', lines[137:]
    head = 'type EngineImportEngine = string;\ntype RuleNoteCode = string;\ntype RuleWriteAction = string;\n'
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    (dst / 'targets.ts').write_text(head + '\n'.join(lines[5:138]) + '\n')
    return dst


# ---------------------------------------------------------------- cases
# facts digits: agents override claude claudeNested (0/1), qwen claudeLocal (0 absent / 1 false / 2 true),
# opencodeAbove (0 absent / 1 agents / 2 claude)
ALL_FACTS = [''.join(map(str, f)) for f in itertools.product((0, 1), (0, 1), (0, 1), (0, 1), (0, 1, 2), (0, 1, 2), (0, 1, 2))]
SUBSETS = [[e for e in range(1, 6) if m >> (e - 1) & 1] for m in range(32)]

LINKS = ['@AGENTS.md', '@./AGENTS.md', '@../AGENTS.md', '@.//AGENTS.md', '@../../AGENTS.md', '@./../AGENTS.md',
         '@AGENTS.mdx', '@AGENTS.md.', '@AGENTS.md-', '@AGENTS.md_', '@AGENTS.md/', '@AGENTS.md!', '@AGENTS.md ',
         'x@AGENTS.md', '/@AGENTS.md', '.@AGENTS.md', '-@AGENTS.md', '@@AGENTS.md', '_@AGENTS.md', ' @AGENTS.md',
         '(@AGENTS.md)', '`@AGENTS.md`', '`a`@AGENTS.md', 'a`b`@AGENTS.md', '``@AGENTS.md', '@agents.md',
         '@AGENTS.MD', 'é@AGENTS.md', ' @AGENTS.md', ' @../AGENTS.md', '한@AGENTS.md', '@AGENTS.md한',
         '@AGENTS.md ', '@AGENTS.md\t', '\t@./AGENTS.md', '@ AGENTS.md', '@AGENTS', 'AGENTS.md', '@', '@AGENTS.m',
         '@./AGENTS.md.', 'x@../AGENTS.md', '@../AGENTS.md:', '@.AGENTS.md', '@./AGENTS.md`x`', '`x`@./AGENTS.md',
         '@AGENTS.md`', '`@AGENTS.md', 'a`@AGENTS.md\n`b', '😀@AGENTS.md', '@AGENTS.md😀', '#@AGENTS.md', ' @AGENTS.md']
FENCES = ['```', '````', '~~~', '~~~~', '   ```', '    ```', '```js', '``', ' ~~~ ', '```   ', '```\t', '``` x', '`~~',
          '\t```', '~~~`', '```~', '  ````', '`````', '~~~~~', '   ~~~', '``````  \t', '````x']
PLAIN = ['', ' ', 'rule one', '한글 줄', '- keep it short', 'see the docs', ' ', 'a`b', '`code`', '\t']
DECLS = ['CLAUDE.md', '.claude/CLAUDE.md', 'AGENTS.md', '', 'claude.md', 'CLAUDE.md ', './CLAUDE.md', '.claude/CLAUDE.md\n',
         '.claude/claude.md', 'CLAUDE.local.md']
NL = ['\n', '\r\n', '\r']


def k_text(r):
    lines = []
    for _ in range(r.randint(0, 7)):
        k = r.random()
        if k < 0.35:
            lines.append(r.choice(LINKS) if r.random() < 0.7 else r.choice(PLAIN) + r.choice(LINKS) + r.choice(PLAIN))
        elif k < 0.6:
            lines.append(r.choice(FENCES))
        else:
            lines.append(r.choice(PLAIN))
    out = ''
    for i, ln in enumerate(lines):
        if i:
            out += r.choice(NL)
        out += ln
    return out


def engines(r):
    return [r.randint(1, 5) for _ in range(r.randint(0, 7))]


def gen_cases():
    r = random.Random(args.seed)
    cases = []
    # boundaries: every engine subset x every fact shape x every flag
    for e in SUBSETS:
        for f in ALL_FACTS:
            for x in itertools.product((0, 1), repeat=3):
                cases.append({'p': 'T', 'e': e, 'f': f, 'x': list(x)})
    for f in ALL_FACTS:
        for p in 'LBC':
            cases.append({'p': p, 'f': f})
    for rel in range(1, 6):
        cases.append({'p': 'N', 'r': rel})
    texts = ['', '\n', '\r\n', '\r'] + LINKS + [f + nl + ln for f in FENCES for ln in LINKS[:3] for nl in NL]
    texts += [nl.join([f, ln, f2, ln]) for f in FENCES for f2 in FENCES for ln in ('@AGENTS.md', '@../AGENTS.md')
              for nl in NL[:1]]
    texts += [nl.join(['```', '@AGENTS.md', '````', '@./AGENTS.md']) for nl in NL]
    for t in texts:
        for d in DECLS:
            cases.append({'p': 'K', 'a': t.encode().hex(), 'b': d.encode().hex()})
    # random: engine lists with repeats and any order, random facts, random texts
    for _ in range(args.random):
        cases.append({'p': 'T', 'e': engines(r), 'f': r.choice(ALL_FACTS), 'x': [r.randint(0, 1) for _ in range(3)]})
        t = k_text(r)
        cases.append({'p': 'K', 'a': t.encode().hex(), 'b': r.choice(DECLS[:3]).encode().hex()})
        cases.append({'p': 'K', 'a': t.encode().hex(), 'b': r.choice(DECLS).encode().hex()})
    return cases


def harness_line(cs):
    p = cs['p']
    if p == 'T':
        return f"T {','.join(map(str, cs['e'])) or '~'} {cs['f']} {''.join(map(str, cs['x']))}"
    if p in 'LBC':
        return f"{p} {cs['f']}"
    if p == 'N':
        return f"N {cs['r']}"
    return f"K {cs['a'] or '~'} {cs['b'] or '~'}"


# ---------------------------------------------------------------- build
def short(err):
    if isinstance(err, list) and err:
        e = err[0]
        return f"{e.get('code')}: {e.get('file')}:{e.get('line')}: {str(e.get('message', ''))[:200]}"
    return str(err)[-400:]


SOL_T_RUST = '''fn sol_t(engines: &[i64], d: &[u8], x: &[bool; 3]) -> String {
    let p = sol::targets_for(&sol::TargetInput { engines: engines.to_vec(), has: sol_facts(d), claude_above: x[0], linked: x[1],
        claude_changed: x[2] });
    let files: Vec<String> = p.files.iter().map(|f| file_line(f.rel, f.role, f.action,
        if f.has_line { Some(sol::link_line_of(f.rel).b()) } else { None })).collect();
    let notes: Vec<String> = p.notes.iter().map(|x| x.to_string()).collect();
    format!("{}/{}", files.join(","), notes.join(","))
}
fn sol_n(engines: &[i64], d: &[u8], x: &[bool; 3]) -> u64 {
    let p = sol::targets_for(&sol::TargetInput { engines: engines.to_vec(), has: sol_facts(d), claude_above: x[0], linked: x[1],
        claude_changed: x[2] });
    (p.files.len() + p.notes.len()) as u64
}
fn hand_n(engines: &[i64], d: &[u8], x: &[bool; 3]) -> u64 {
    let p = hand::targets_for(&hand::TargetInput { engines: engines.to_vec(), has: hand_facts(d), claude_above: x[0], linked: x[1],
        claude_changed: x[2] });
    (p.files.len() + p.notes.len()) as u64
}'''
SOL_T_LLVM = '''fn sol_t(engines: &[i64], d: &[u8], x: &[bool; 3]) -> String {
    codes_line(&sol::targets_for_codes(engines, sol_facts(d), x[0], x[1], x[2]).v(), &|r| sol::link_line_of(r).b())
}
fn sol_n(engines: &[i64], d: &[u8], x: &[bool; 3]) -> u64 {
    sol::targets_for_codes(engines, sol_facts(d), x[0], x[1], x[2]).n() as u64
}
fn hand_n(engines: &[i64], d: &[u8], x: &[bool; 3]) -> u64 {
    hand::targets_for_codes(engines, hand_facts(d), x[0], x[1], x[2]).len() as u64
}'''
LLVM_IMPLS = ('impl Bytes for sol::pruv_owned::PruvOwned<u8> { fn b(&self) -> Vec<u8> { self.as_slice().to_vec() } }\n'
              'impl Ints for sol::pruv_owned::PruvOwned<i64> { fn v(&self) -> Vec<i64> { self.as_slice().to_vec() } '
              'fn n(&self) -> usize { self.as_slice().len() } }')
STUB = '''#[derive(Clone, Copy)] pub struct Facts { pub agents: bool, pub override_md: bool, pub claude: bool, pub claude_nested: bool,
    pub qwen: bool, pub claude_local: bool, pub opencode_above: i64 }
pub struct TargetInput { pub engines: Vec<i64>, pub has: Facts, pub claude_above: bool, pub linked: bool, pub claude_changed: bool }
#[derive(Clone, Copy)] pub struct TargetFile { pub rel: i64, pub role: i64, pub action: i64, pub has_line: bool }
pub struct TargetPlan { pub files: Vec<TargetFile>, pub notes: Vec<i64> }
pub fn targets_for(_: &TargetInput) -> TargetPlan { unreachable!() }
pub fn link_target_of(_: Facts) -> TargetFile { unreachable!() }
pub fn bridge_source_of(_: Facts) -> i64 { unreachable!() }
pub fn claude_file_of(_: Facts) -> i64 { unreachable!() }
pub fn link_line_of(_: i64) -> String { unreachable!() }
pub fn has_agents_link(_: &str, _: &str) -> bool { unreachable!() }
'''


def compile_root(backend, out, src):
    flags = ['--manifest', str(Path(src).with_name('pruv.json')), '--proof-cache', str(PROOFS)]
    return g.compile_pruv('rs', str(src), str(out), backend, flags, wall=1800)


def llvm_source(src, out):
    """The llvm copy: `targets_for` stays a module fn, the driver is the entry."""
    text = Path(src).read_text()
    assert text.count(LLVM_EDIT[0]) == 1, 'llvm edit point moved'
    dst = out / 'llvm_src'
    dst.mkdir(exist_ok=True)
    (dst / 'pruv.json').write_text((HERE / 'pruv.json').read_text())
    (dst / 'root.pruv').write_text(text.replace(*LLVM_EDIT))
    return dst / 'root.pruv'


def build(backend, tag=None, src=None):
    """Compile root.pruv for one back end and link one runner. If the back end rejects the root, every Pruv cell
    waits and the reason is returned."""
    out = WORK / (tag or f'rs_{backend}')
    out.mkdir(exist_ok=True)
    src = src or HERE / 'root.pruv'
    extra, wait, sol, ll = [], None, None, False
    if args.only == 'hand':
        wait = 'hand only'
    else:
        if backend == 'llvm':
            if tag is None:
                plain = compile_root('llvm', out, src)
                msgs = [str(e.get('message', '')) for e in plain['errors']]
                if plain['rc'] == 0 or not any(LLVM_REFUSAL in m for m in msgs):
                    raise RuntimeError(f'rs/llvm: expected the LG-27 refusal of root.pruv, got rc={plain["rc"]} {short(plain["errors"])}')
                print(f'rs/llvm: root.pruv refused as expected (LG-27 LLVM half): {short(plain["errors"])}', flush=True)
            src = llvm_source(src, out)
        built = compile_root(backend, out, src)
        if built['rc']:
            wait = built['errors'] or built['stderr']
        else:
            sol = built['rs']
            if built['ll']:
                ll = True
                extra, err = g.build_llvm_objects(built['ll'], 'ruletargets', str(out))
                if err:
                    wait, sol, extra, ll = err, None, [], False
    stub = out / 'stub.rs'
    stub.write_text(STUB)
    hsrc = ((HERE / 'harness.rs').read_text().replace('@SOL@', sol or str(stub))
            .replace('@HAVE@', 'true' if sol else 'false').replace('@HAND@', str(HERE / 'hand/targets.rs'))
            .replace('@SOL_T@', SOL_T_LLVM if ll else SOL_T_RUST).replace('@LLVM_IMPLS@', LLVM_IMPLS if ll else ''))
    harness = out / 'main.rs'
    harness.write_text(hsrc)
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-3000:])
    return exe, wait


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
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=900)
    if p.returncode:
        return None, p.stderr[-800:]
    got = p.stdout.splitlines()
    diffs, waits = [], 0
    for cs, ts, line in zip(cases, expect, got):
        h, s = line.split('|')
        res = {'hand': h, 'pruv': s}
        if s == 'wait':
            waits += 1
        for lane in lanes:
            if lane == 'pruv' and s == 'wait':
                continue
            if res[lane] != ts:
                diffs.append((lane, harness_line(cs)[:140], ts[:120], res[lane][:120]))
    return (diffs, waits), None


def run_cases(cases, expect):
    failed = False
    for _, backend in (c.PAIRS[:1] if args.only == 'hand' else c.PAIRS):
        exe, wait = build(backend)
        if wait:
            print(f'rs/{backend}: root.pruv waits (gap): {short(wait)}')
        res, err = compare(exe, cases, expect)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        diffs, nwait = res
        by = {}
        for d in diffs:
            key = d[0] + ' ' + d[1][0]
            by[key] = by.get(key, 0) + 1
        print(f'rs/{backend}: {len(cases)} cases ({nwait} waiting), {len(diffs)} unexplained differences {by}', flush=True)
        for d in diffs[:8]:
            print('  DIFF', d)
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits)
# Each edit replaces every occurrence (a contract and its body together where both state the same thing).
MUTANTS = [
    ('override_first', '  if !family && !has.override_md {', '  if !family {'),
    ('linked_off', '} else if input.linked {', '} else if false {'),
    # `link == 0` alone is an equivalent mutant: a link needs codex without the override, so body already holds AGENTS.md
    # and any_but_override is true. The mutant drops the body check instead.
    ('grok_body', 'if grok && link == 0 && !any_but_override(body) {', 'if grok && link == 0 {'),
    ('qwen_md', 'if has_engine(body, CLAUDE_MD) && opencode {', 'if has_engine(body, CLAUDE_MD) {'),
    ('above_claude', 'has.claude || has.opencode_above == ABOVE_CLAUDE', 'has.claude || has.opencode_above == ABOVE_AGENTS'),
    ('fence_four', '  if i < hi && t[i] == 32 {', '  if false {'),
    ('fence_size', 'if n >= fence_size', 'if n >= 3'),
    ('code_nl', 'v[j] != 96 && v[j] != 10', 'v[j] != 96'),
    ('before_slash', ' || b == 47', ''),
    ('after_dot', 'is_word(b) || b == 46 || b == 45)', 'is_word(b) || b == 45)'),
    ('bridge_nested', '  } else if has.claude_nested {\n    return NESTED_MD;', '  } else if has.claude_nested {\n    return CLAUDE_MD;'),
]


def run_mutants(cases, expect):
    mdir = WORK / 'mutants'
    mdir.mkdir(exist_ok=True)
    (mdir / 'pruv.json').write_text((HERE / 'pruv.json').read_text())
    results = []
    for name, old, new in MUTANTS:
        if args.mutant and name not in args.mutant:
            continue
        src = (HERE / 'root.pruv').read_text()
        if src.count(old) == 0:
            raise RuntimeError(f'mutant {name}: edit point missing')
        (mdir / 'root.pruv').write_text(src.replace(old, new))
        exe, wait = build('rust', tag=f'mut_{name}', src=mdir / 'root.pruv')
        if wait:
            status = f'rejected ({short(wait)[:90]})'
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
        exe, wait = build(backend)
        if wait:
            print(f'rs/{backend}: perf waits (gap)')
        rows = {}
        for n in args.sizes.split(','):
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
                print(f"  {lane[:-5]:<8} n={n:<7} bytes={j['bytes']:<9} pruv {j['median_ns']:>11} hand {h['median_ns']:>11} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']}")


failed = False
if args.only in (None, 'cases', 'mutants', 'hand'):
    cases, expect = judged_cases()
    if args.only in (None, 'cases', 'hand'):
        failed |= run_cases(cases, expect)
    if args.only in (None, 'mutants'):
        failed |= run_mutants(cases, expect)
if args.only in (None, 'perf'):
    run_perf()
sys.exit(1 if failed else 0)
