#!/usr/bin/env python3
"""L3-1 Q seed mutants for the Pruv Claude importer (docs/CLAUDE_IMPORT_SPEC.md, "Seed targeted mutants").

For every mutant: copy the .pruv files to work/qm/<id>/, apply ONE exact textual replacement (the old snippet must
occur exactly once, else the mutant is 'stale'), verify+compile with the rs compiler / rust backend, and either
record 'proof-rejected' or run all test_a4 fixtures (plus the narrow extra fixtures below) and record 'detected' or
'SURVIVED'. The unmutated baseline must verify and pass every fixture first. Originals are never modified.
Usage: python3 q_mutants.py [--ids=3,18]   (--ids reruns only those and merges into mutants.json; exit 1 if a mutant SURVIVED or is stale; 2 on infrastructure failure)
"""
import sys
sys.dont_write_bytecode = True
import collections
import importlib.util
import json
import os
from pathlib import Path
import shutil
import subprocess
import time

HERE = Path(__file__).resolve().parent
QM = HERE / 'work' / 'qm'
PROOF_WORDS = ('verif', 'postcondition', 'precondition', 'invariant', 'proof', 'assertion', 'decreases',
               'ensures', 'requires', 'bounds', 'index', 'overflow', 'cannot prove', 'unproved')


def load_test():
    spec = importlib.util.spec_from_file_location('test_a4', HERE / 'test_a4.py')
    mod = importlib.util.module_from_spec(spec)
    sys.modules['test_a4'] = mod
    spec.loader.exec_module(mod)
    return mod


# ---- mutants: (id, file, description, old, new) -------------------------------------------------------------
M5_OLD = 'Some(b) => { last = iso.at; }'
M5_NEW = '''Some(b) => {
                  let mut keep: bool = true;
                  match last {
                    Some(p) => {
                      let mut q: i64 = 0;
                      let mut fin: bool = false;
                      while q < 24 && !fin
                        invariant 0 <= q && q <= 24
                        decreases 24 - q
                      {
                        let ca: u8 = b[q];
                        let cb: u8 = p[q];
                        if ca != cb { fin = true; keep = ca > cb; }
                        q = q + 1;
                      }
                    }
                    None => {}
                  }
                  if keep { last = iso.at; }
                }'''

# Mutants 11 and 18 guard answer (not tool, which starts the same way) on the current (last) draft.
ANSWER_HEAD = '  if !c.active { return; }\n  let k: i64 = len(c.drafts) - 1;\n  match vec_at_mut::<Draft>(inout c.drafts, k) {\n    Some(d) => {\n      match at'
TOOL_HEAD = 'let k: i64 = len(c.drafts) - 1;\n  match vec_at_mut::<Draft>(inout c.drafts, k) {\n    Some(d) => {\n      d.tools = d.tools + 1;'

MUTANTS = [
 (1, 'entry.pruv', 'invert the exact-true isMeta filter in user_text',
  'let meta: i64 = is_true(doc, 0, "isMeta");\n  if meta < 0 { return Content::Defect(meta); }\n  if meta == 1 { return Content::Missing; }',
  'let meta: i64 = is_true(doc, 0, "isMeta");\n  if meta < 0 { return Content::Defect(meta); }\n  if meta == 0 { return Content::Missing; }'),
 (2, 'entry.pruv', 'remove the any-position tool_result veto (a tool_result block is just ignored)',
  'Block::Veto => { return Content::Missing; }', 'Block::Veto => {}'),
 (3, 'import.pruv', 'allow synthetic non-error replies (drop the isApiErrorMessage requirement)',
  'if api != 1 {', 'if api < 0 {'),
 (4, 'entry.pruv', 'title rank comparison >= changed to > (a tie no longer lets the later one win)',
  'if level < st.rank { return 0; }', 'if level <= st.rank { return 0; }'),
 (5, 'import.pruv', 'lastAt takes the maximum accepted timestamp instead of the last accepted one', M5_OLD, M5_NEW),
 (6, 'import.pruv', 'omit the skip_user call in the window loop (dropped user line)',
  'if crate::text::dropped_user(subview(rest, offset, offset + 8192)) { crate::turns::skip_user(inout col); }',
  'if crate::text::dropped_user(subview(rest, offset, offset + 8192)) {}'),
 (7, 'import.pruv', 'raw line cap does not count the CR before LF',
  'if lf - offset > 1048576 {',
  'let mut raw: i64 = lf - offset;\n    if lf < len(rest) && lf > offset && rest[lf - 1] == 13 { raw = raw - 1; }\n    if raw > 1048576 {'),
 (8, 'import.pruv', 'accept the short incomplete tail of a window as an entry',
  '} else if lf < len(rest) {\n      let start: i64 = offset;',
  '} else {\n      let start: i64 = offset;'),
 (9, 'turns.pruv', 'remove the "\\n\\n" separator between reply pieces',
  'if len(d.reply) > 0 { sep = 2; }', 'if len(d.reply) > 0 { sep = 0; }'),
 (10, 'turns.pruv', 'use the actual reply length instead of the saturated reply budget',
  'let room: i64 = 32768 - i64(d.used);', 'let room: i64 = 32768 - len(d.reply);'),
 (11, 'turns.pruv', 'block replies (and completedAt) after the prompt was clipped',
  ANSWER_HEAD,
  ANSWER_HEAD.replace('if !c.active {', 'if !c.active || vec_get::<Draft>(c.drafts, len(c.drafts) - 1).clipped {')),
 (12, 'turns.pruv', 'reverse the suffix order in put_turns (newest turn first)',
  'let w: i64 = len(c.drafts) - 1 - j;', 'let w: i64 = len(c.drafts) - kept + j;'),
 (13, 'turns.pruv', 'plan uses >= at the inclusive 2097152 total cap',
  'if total + size > 2097152 {', 'if total + size >= 2097152 {'),
 (14, 'import.pruv', 'omittedBefore from oversize loss (lost_before) instead of cut_before || trimmed',
  'if cut_before || plan.kept < i64(col.begun) { flag = 1; }', 'if col.lost || plan.kept < i64(col.begun) { flag = 1; }'),
 (15, 'time.pruv', 'seconds/milliseconds threshold 1e11 moved to 1e10',
  'if v < 100000000000 {', 'if v < 10000000000 {'),
 (16, 'boundary.pruv', 'unsafe packet index: tiled reads the completedAt length one record too far',
  'packet[18 + 10 * i + 7], cur);', 'packet[18 + 10 * i + 10], cur);'),
 (17, 'turns.pruv', 'state-frame violation: tool writes the tools counter of the previous draft, not the current one',
  TOOL_HEAD, TOOL_HEAD.replace('len(c.drafts) - 1;', 'len(c.drafts) - 2;')),
 (18, 'turns.pruv', 'stop updating completedAt once the reply budget is full',
  ANSWER_HEAD,
  ANSWER_HEAD.replace('if !c.active {', 'if !c.active || vec_get::<Draft>(c.drafts, len(c.drafts) - 1).used >= 32768 {')),
 (19, 'entry.pruv', 'parse_line always returns Skip (an accepted line is dropped)',
  'return Line::Object(document);', 'return Line::Skip;'),
 (20, 'pkgs/parse/parse.pruv', 'parse_line skips every line longer than `{}` (a plain user line is dropped)',
  'if len(input) > crate::json::MAX_INPUT { return crate::json::JsonParse::Failed(crate::json::JsonError { position: 0, kind: 1 }); }', 'if len(input) > 2 { return crate::json::JsonParse::Failed(crate::json::JsonError { position: 0, kind: 1 }); }'),
 # Mutants 21-23 guard clip_len (row 506: the hand continuation mask `(s[i] & 192) == 128`).
 (21, 'text.pruv', 'clip_len mask 192 -> 128 (a lead byte is stepped over like a continuation byte)',
  'while i > 0 && (s[i] & 192) == 128', 'while i > 0 && (s[i] & 128) == 128'),
 (22, 'text.pruv', 'clip_len stops at 1 instead of 0 (a cut inside the first character keeps one byte)',
  'while i > 0 && (s[i] & 192) == 128', 'while i > 1 && (s[i] & 192) == 128'),
 (23, 'text.pruv', 'clip_len short-input test < instead of <= (an input of exactly max bytes enters the loop)',
  'if len(s) <= max { return len(s); }', 'if len(s) < max { return len(s); }'),
 # Mutant 24 guards trim_span (row 504: the leading walk steps by the matched whitespace width like hand trim_matches).
 (24, 'text.pruv', 'trim_span steps one byte past a leading whitespace scalar instead of its width',
  'lo = lo + w;', 'lo = lo + 1;'),
]

# Notes only; the real outcome is always measured.
EXPECTED = {4: 'proof-rejected', 19: 'proof-rejected', 20: 'proof-rejected', 9: 'proof-rejected', 11: 'proof-rejected',
            13: 'proof-rejected', 15: 'proof-rejected', 16: 'proof-rejected', 17: 'proof-rejected'}
# A mutant that is genuinely equivalent would be listed here as id -> one-line argument (none is assumed).
EQUIVALENT = {}


def extra_fixtures(ta):
    """Narrow extra fixtures (op, flag, data) built with test_a4's builders; they must pass on the baseline."""
    L, user, asst, tx, tr = ta.L, ta.user, ta.asst, ta.tx, ta.tool_result
    items = [
        ('qm extra: veto on the last of three blocks', 'window', 0, L(user([tx('a'), tx('b'), tr()]), asst('r'), user('real'))),
        ('qm extra: lastAt decreasing', 'tail', 0, L(user('a', timestamp=900), asst('b', timestamp=300))),
        ('qm extra: isMeta then plain user', 'window', 0, L(user('m', isMeta=True), user('p'), asst('r'))),
    ]
    return [(n, op, flag, data, ta.oracle.api(op, flag, data)) for n, op, flag, data in items]


def first_line(text):
    for line in str(text).splitlines():
        if line.strip():
            return line.strip()[:240]
    return ''


def diagnostic(c):
    errs = c.get('errors')
    if isinstance(errs, (list, tuple)):
        errs = '\n'.join(map(str, errs))
    return f"{errs or ''}\n{c.get('stderr') or ''}"


def copy_sources(work):
    work.mkdir(parents=True, exist_ok=True)
    for p in HERE.glob('*.pruv'):
        shutil.copyfile(p, work / p.name)
    # json, lex, parse, lines, jstr and access come from bench/l3/pkgs through the manifest (write_manifest).
    # A work dir reused from a run before DB61 still holds local copies of them; a local file next to the package
    # of the same name is a pkg/mount_conflict, so drop those copies.
    man = json.loads((HERE / 'a4_root.pruv.json').read_text(encoding='utf-8'))
    for name in man.get('dependencies', {}):
        (work / f'{name}.pruv').unlink(missing_ok=True)


def write_manifest(work, local_parse=False):
    """Write a4_root.pruv.json into work with the package paths made relative to work; return the --manifest flags."""
    man = json.loads((HERE / 'a4_root.pruv.json').read_text(encoding='utf-8'))
    for dep in man.get('dependencies', {}).values():
        source = (HERE / dep['path']).resolve()
        dep['path'] = str(Path('pkgs') / source.name) if local_parse else os.path.relpath(source, work.resolve())
    (work / 'a4_root.pruv.json').write_text(json.dumps(man, indent=1) + '\n', encoding='utf-8')
    return ['--manifest', str(work / 'a4_root.pruv.json')]


def build_runner(g2, run, ta, compiled, work, rustflags):
    harness = work / 'main.rs'
    harness.write_text(ta.HARNESS.replace('@SOL@', compiled['rs']))
    extra = []
    if compiled.get('ll'):
        extra, error = g2.build_llvm_objects(compiled['ll'], 'a4', str(work))
        if error:
            raise RuntimeError(error)
    exe = work / 'runner'
    run([g2.RUSTC, '-O', '--edition', '2021', harness, '-o', exe] + extra + rustflags)
    return exe


def run_fixtures(exe, payload, timeout=300):
    p = subprocess.run([str(exe)], input=payload, text=True, capture_output=True, timeout=timeout)
    if p.returncode:
        raise RuntimeError(f'runner exit {p.returncode}: {first_line(p.stderr)}')
    return p.stdout.splitlines()


def first_difference(expected, got, names):
    for i in range(max(len(expected), len(got))):
        if i >= len(got) or i >= len(expected) or got[i] != expected[i]:
            name = names[i] if i < len(names) else 'extra output'
            return f'fixture {i} {name}'
    return None


def main():
    ta = load_test()
    cases = ta.fixtures() + extra_fixtures(ta)
    names = [c[0] for c in cases]
    assert len(set(names)) == len(names), 'fixture names must be unique'
    payload = ''.join(f'{op} {flag}|{ta.enc_bytes(data)}\n' for _, op, flag, data, _ in cases)
    expected = [ta.a3.enc(want) for *_, want in cases]
    QM.mkdir(parents=True, exist_ok=True)
    g2, run = ta.configure()
    target = QM / 'str-adapter'
    run([shutil.which('cargo') or str(Path.home() / '.cargo/bin/cargo'), 'build', '--release', '--offline', '--quiet',
         '--manifest-path', ta.JSON_DIR / 'str_adapter/Cargo.toml', '--target-dir', target])
    rlib, deps = target / 'release/libpruv_str.rlib', target / 'release/deps'
    flags = ['--rust-extern', f'pruv_str={rlib}', '--rust-search', str(deps)]
    rustflags = ['--extern', f'pruv_str={rlib}', '-L', f'dependency={deps}']

    # ---- baseline ----
    t0 = time.monotonic()
    work = QM / 'baseline'
    copy_sources(work)
    out = work / 'out'
    out.mkdir(exist_ok=True)
    c = g2.compile_pruv('rs', str(work / 'a4_root.pruv'), str(out), 'rust', flags + write_manifest(work))
    if c['rc'] != 0:
        print('baseline does not verify: ' + first_line(diagnostic(c)), file=sys.stderr)
        return 2
    exe = build_runner(g2, run, ta, c, out, rustflags)
    diff = first_difference(expected, run_fixtures(exe, payload), names)
    if diff:
        print('baseline fixture mismatch: ' + diff, file=sys.stderr)
        return 2
    baseline_seconds = time.monotonic() - t0
    print(f'baseline verified, {len(cases)} fixtures pass ({baseline_seconds:.1f}s)', flush=True)

    ids = {int(x) for a in sys.argv[1:] if a.startswith('--ids=') for x in a[6:].split(',')}
    prev = json.loads((QM / 'mutants.json').read_text())['mutants'] if ids and (QM / 'mutants.json').exists() else []
    results = [m for m in prev if m['id'] not in ids]
    for mid, fname, description, old, new in MUTANTS:
        if ids and mid not in ids:
            continue
        start = time.monotonic()
        entry = {'id': mid, 'file': fname, 'description': description}
        work = QM / f'm{mid:02d}'
        copy_sources(work)
        local_parse = fname == 'pkgs/parse/parse.pruv'
        if local_parse:
            # Preserve transitive package paths so lines and the root see the same mutated parser.
            shutil.copytree(HERE.parent / 'pkgs', work / 'pkgs', dirs_exist_ok=True,
                            ignore=shutil.ignore_patterns('work', '*.md'))
        path = work / fname
        text = path.read_text()
        n = text.count(old)
        if n != 1:
            entry.update(outcome='stale', detail=f'old snippet occurs {n} times in {fname}, expected exactly one')
        else:
            path.write_text(text.replace(old, new, 1))
            out = work / 'out'
            out.mkdir(exist_ok=True)
            try:
                c = g2.compile_pruv('rs', str(work / 'a4_root.pruv'), str(out), 'rust', flags + write_manifest(work, local_parse))
                if c['rc'] != 0:
                    diag = diagnostic(c)
                    note = '' if any(w in diag.lower() for w in PROOF_WORDS) else '[no proof keyword; check it is not a syntax error] '
                    entry.update(outcome='proof-rejected', detail=note + first_line(diag))
                else:
                    exe = build_runner(g2, run, ta, c, out, rustflags)
                    try:
                        diff = first_difference(expected, run_fixtures(exe, payload), names)
                        entry.update(outcome='detected' if diff else 'SURVIVED', detail=diff or 'all fixtures equal the baseline')
                    except (RuntimeError, subprocess.TimeoutExpired) as exc:
                        entry.update(outcome='detected', detail='runtime failure: ' + first_line(exc))
            except Exception as exc:  # infrastructure/build failure of the mutated runner
                entry.update(outcome='error', detail=first_line(exc))
        if mid in EQUIVALENT and entry['outcome'] == 'SURVIVED':
            entry.update(outcome='equivalent', detail=EQUIVALENT[mid])
        entry['seconds'] = round(time.monotonic() - start, 2)
        results.append(entry)
        print(f"{mid} {entry['outcome']} {entry['detail']}", flush=True)

    results.sort(key=lambda m: m['id'])
    counts = dict(collections.Counter(m['outcome'] for m in results))
    report = {'mutants': results, 'counts': counts, 'baseline_seconds': baseline_seconds}
    (QM / 'mutants.json').write_text(json.dumps(report, indent=2) + '\n')
    print(json.dumps(counts), flush=True)
    bad = counts.get('SURVIVED', 0) + counts.get('stale', 0) + counts.get('error', 0)
    return int(bad > 0)


if __name__ == '__main__':
    raise SystemExit(main())
