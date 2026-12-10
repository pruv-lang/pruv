"""LMAP-OY cases, mutants and loaded perf smoke for rs/rust and rs/llvm."""
import os
import sys
sys.dont_write_bytecode = True

import argparse
import hashlib
import importlib.util
import json
from pathlib import Path
import random
import re
import shutil
import subprocess

HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
ROOT = HERE / 'root.pruv'
HAND = HERE / 'hand'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = 'ebf521df'
SOURCE = 'src/backend/migrate/work-scan-guides.ts'
PIECES = [
    (10, 10, '49a9219226b9'),
    (13, 21, '7dc674f84e31'),
    (24, 26, 'ec9f95e27fbc'),
    (33, 54, '79ac16c4f759'),
    (57, 60, 'c9232e7b30c5'),
    (63, 75, '579383881223'),
]

PRELUDE = r'''import { posix, win32 } from 'node:path';
type WorkScanGuideEngine = 'kiro' | 'agy';
export const hooks: any = {};
const flavor = () => hooks.platform === 0 ? win32 : posix;
const join = (...parts: string[]) => flavor().join(...parts);
const isAbsolute = (name: string) => flavor().isAbsolute(name);
const isBroadRoot = (name: string) => hooks.broad.has(name);
const readdir = async (dir: string): Promise<string[]> => {
  if (!hooks.records.has(dir)) throw new Error('readdir');
  return hooks.records.get(dir).map(([name]: [string]) => name);
};
const lstat = async (name: string): Promise<any> => {
  const info = hooks.stats.get(name);
  if (!info) throw new Error('lstat');
  return { size: info.size, isFile: () => !!info.file,
    isDirectory: () => !!info.dir, isSymbolicLink: () => !!info.link };
};
const readFile = async (name: string, _encoding: string): Promise<string> => {
  if (name !== hooks.cachePath || hooks.cache.text === undefined) throw new Error('readFile');
  return hooks.cache.text;
};
const asciiTrim = (value?: string) => value?.replace(/^[\t\n\v\f\r ]+|[\t\n\v\f\r ]+$/g, '');
'''


def prepare_lair(source, dst):
    """Slice the pinned source and change only the trim expression in the spec lane."""
    lines = source.split('\n')
    parts = []
    for first, last, expected in PIECES:
        piece = '\n'.join(lines[first - 1:last])
        actual = hashlib.sha1(piece.encode()).hexdigest()[:12]
        assert actual == expected, (SOURCE, first, last, actual)
        parts.append(piece)
    text = PRELUDE + '\n' + '\n\n'.join(parts) + '\n'
    original = 'env.KIRO_HOME?.trim()'
    assert text.count(original) == 1
    dst.mkdir(parents=True, exist_ok=True)
    (dst / 'lair.ts').write_text(text)
    (dst / 'spec.ts').write_text(text.replace(original, 'asciiTrim(env.KIRO_HOME)'))


def source_text(copy):
    if copy:
        return (Path(copy) / SOURCE).read_text(encoding='utf-8')
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{SOURCE}'],
                          capture_output=True, text=True, encoding='utf-8', check=True).stdout


def folder_case(keys, **overrides):
    case = dict(cache=dict(file=True, size=262144, text=json.dumps(dict.fromkeys(keys))),
                dirs=[[key, [True, False]] for key in keys])
    case.update(overrides)
    return case


def gen_cases(seed, count):
    rng = random.Random(seed)
    cases = [
        {},
        dict(kiro=[['wrong.db', True, 8], ['suffix.jsonl.bak', True, 2], ['sonl', True, 1]]),
        dict(kiro=[['empty.jsonl', True, 0], ['folder.jsonl', False, 1], ['missing.jsonl', None, 0]]),
        dict(kiro=[['é.jsonl', True, 1]], agy=[['😀.db', True, 1]]),
        dict(agy=[['x.DB', True, 1], ['x.db', False, 1]]),
        dict(kiro=[['x.jsonl', True, 1]], env=' \r\t '),
        dict(kiro=[['x.jsonl', True, 1]], env='\u00a0\u3000'),
        dict(custom=[['x.jsonl', True, 1]], env=' /custom\t'),
        dict(custom=[['x.jsonl', True, 1]], env='\u00a0/custom\u00a0'),
        folder_case(['/work']),
        folder_case(['/work'], cache=dict(file=False, size=0, text='{"/work":1}')),
        folder_case(['/work'], cache=dict(file=True, size=262145, text='{"/work":1}')),
        folder_case(['/work'], dirs=[['/work', [True, True]]]),
        folder_case(['/work'], dirs=[['/work', [False, False]]]),
        folder_case(['/work'], dirs=[]),
        folder_case(['relative', '/home', '/home/me', '/', '/work', '/other'],
                    broad=['/home', '/home/me', '/']),
        folder_case(['/Volumes', '/Volumes/Data', '/Volumes/Data/code'], platform=1,
                    broad=['/Volumes', '/Volumes/Data']),
        folder_case(['C:rel', 'C:\\', 'C:\\users', 'C:\\users\\me', 'D:\\p', 'e:/p',
                     '\\p', '/p', '\\\\server\\share\\dir', '1:/p', 'é:/p', 'relative', ''],
                    platform=0, broad=['C:\\', 'C:\\users', 'C:\\users\\me']),
        folder_case(['\\p', 'c:/p', '//s/share/work', '/é'], platform=2),
    ]
    for value in ['null', '[]', '[{}]', '42', '"text"', '{oops', '{}', None]:
        cache = dict(file=True, size=100)
        if value is not None:
            cache['text'] = value
        cases.append(dict(cache=cache))
    for pos in [198, 199, 200]:
        matches = [[f'm{i}.jsonl', i == pos, 1] for i in range(201)]
        cases.append(dict(kiro=[[f'other{i}.tmp', True, 1] for i in range(215)] + matches))
    for before in [48, 49, 50]:
        cases.append(folder_case(['relative'] + [str(i) for i in range(before)] + ['/kept']))
        cases.append(folder_case([f'other{i}' for i in range(before)] + ['/kept']))
    for _ in range(count):
        platform = rng.randrange(4)
        prefix = 'D:\\p\\' if platform == 0 else '/p/'
        keys = [f'{prefix}é{i}' if rng.random() < .7 else f'rel{i}' for i in range(rng.randrange(65))]
        case = folder_case(keys, platform=platform, dirs=[
            [key, [rng.random() < .8, rng.random() < .2]] for key in keys if rng.random() < .9
        ])
        case['cache']['size'] = rng.choice([0, 262143, 262144, 262145])
        case['cache']['file'] = rng.random() < .9
        for kind in ('kiro', 'custom', 'agy'):
            case[kind] = [
                [f'é{i}.{rng.choice(["jsonl", "db", "tmp"])}',
                 rng.choice([True, False, None]), rng.choice([0, 0, 1, 10])]
                for i in range(rng.randrange(16))
            ]
        case['env'] = rng.choice(['', '\t ', ' /custom ', ' D:\\kiro ', 'missing', '\u00a0'])
        cases.append(case)
    return cases


def judged_cases(cases, copy):
    dst = WORK / 'lair'
    prepare_lair(source_text(copy), dst)
    case_file = WORK / 'cases.json'
    case_file.write_text(json.dumps(cases))
    expect = subprocess.run(
        ['node', str(HERE / 'judge.mjs'), str(dst), str(case_file), str(WORK / 'cases.txt')],
        capture_output=True, text=True, check=True,
    ).stdout.splitlines()
    assert len(expect) == len(cases)
    return [line.split('\t') for line in expect]


def build(g, backend, tag, root=ROOT):
    out = WORK / tag
    out.mkdir(exist_ok=True)
    manifest = root.with_name('pruv.json')
    compiled = g.compile_pruv('rs', str(root), str(out), backend, ['--manifest', str(manifest)])
    if compiled['rc']:
        return None, compiled['errors'] or compiled['stderr']
    objects = []
    if compiled['ll']:
        objects, error = g.build_llvm_objects(compiled['ll'], 'scanguide', str(out))
        if error:
            raise RuntimeError(error)
    source = out / 'main.rs'
    source.write_text((HERE / 'harness.rs').read_text()
                      .replace('@SOL@', compiled['rs']).replace('@HAND@', str(HAND)))
    exe = out / 'runner'
    subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(source), '-o', str(exe), *objects], check=True)
    return exe, None


def compare(exe, expect, lanes=(0, 1)):
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')],
                       capture_output=True, text=True, check=True, timeout=1800)
    lines = p.stdout.splitlines()
    assert len(lines) == len(expect)
    diffs = []
    for i, (line, (_, want)) in enumerate(zip(lines, expect)):
        got = line.split('\t')
        assert len(got) == 2
        for lane in lanes:
            if got[lane] != want:
                diffs.append((i, ('hand', 'pruv')[lane], want, got[lane]))
    return diffs


# One mutation site per row; a compiler rejection also kills a mutant.
MUTANTS = [
    ('files_199', 'return 200;', 'return 199;'),
    ('keys_49', 'return 50;', 'return 49;'),
    ('cache_max_minus_one', 'return 262144;', 'return 262143;'),
    ('suffix_ignored', 'if suffix(vec_get::<String>(names, i), ext) {', 'if true {'),
    ('wrong_suffix_offset', 'let start: i64 = len(name) - len(ext);', 'let start: i64 = 0;'),
    ('empty_record', 'return is_file && size > 0;', 'return is_file && size >= 0;'),
    ('directory_record', 'return is_file && size > 0;', 'return size > 0;'),
    ('cache_strict', 'return is_file && size <= max;', 'return is_file && size < max;'),
    ('cache_nonfile', 'return is_file && size <= max;', 'return size <= max;'),
    ('win_slash_only', 'return byte == 47 || byte == 92;', 'return byte == 47;'),
    ('posix_backslash', 'return path[0] == 47;', 'return win_sep(path[0]);'),
    ('drive_letter_unchecked', '&& ((65 <= path[0] && path[0] <= 90) || (97 <= path[0] && path[0] <= 122))', ''),
    ('drive_sep_unchecked', '&& path[1] == 58 && win_sep(path[2]);', '&& path[1] == 58;'),
    ('relative_allowed', 'if absolute(vec_get::<String>(keys, i), platform) &&', 'if'),
    ('broad_kept', '&& !crate::broadscope::compute_broad(vec_get::<String>(keys, i), home, folders, false, platform)', ''),
    ('symlink_kept', 'return is_dir && !is_symlink;', 'return is_dir;'),
    ('always_env', 'if has_env && trimmed_len > 0 {', 'if has_env {'),
]


def mutants(g, expect):
    source = ROOT.read_text()
    failed = False
    results = []
    for name, old, new in MUTANTS:
        assert source.count(old) == 1, name
        target = WORK / 'mutants' / name
        target.mkdir(parents=True, exist_ok=True)
        shutil.copy2(HERE / 'pruv.json', target)
        shutil.copytree(HERE / 'broad', target / 'broad', dirs_exist_ok=True)
        root = target / 'root.pruv'
        root.write_text(source.replace(old, new))
        exe, error = build(g, 'rust', f'mut_{name}', root)
        if exe is None:
            status = f'rejected ({str(error)[:120]})'
        else:
            diffs = compare(exe, expect, (1,))
            status = f'detected ({len(diffs)} cases)' if diffs else 'SURVIVED'
            failed |= not diffs
        results.append(dict(mutant=name, status=status))
        print(f'{name}: {status}', flush=True)
    (WORK / 'mutants.json').write_text(json.dumps(results, indent=2))
    return failed


def check_structure():
    pattern = re.compile(r'^(pub )?fn (\w+)', re.M)
    pv = pattern.findall(ROOT.read_text())
    hand = pattern.findall((HAND / 'scanguide.rs').read_text())
    print(f'structure: {len(pv)} functions, {"match" if pv == hand else "DIFFER"}')
    return pv != hand


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
    ap.add_argument('--seed', type=int, default=1)
    ap.add_argument('--random', type=int, default=1500)
    ap.add_argument('--rounds', type=int, default=5)
    ap.add_argument('--lair-copy', help=f'directory holding {SOURCE} at {LAIR_COMMIT}')
    args = ap.parse_args()
    if args.rounds < 1 or args.random < 0:
        ap.error('--rounds must be positive and --random nonnegative')
    if check_structure():
        return 1
    spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
    common = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(common)
    g, _ = common.configure(WORK)
    failed = False
    expect = None
    if args.only in (None, 'cases', 'mutants'):
        expect = judged_cases(gen_cases(args.seed, args.random), args.lair_copy)
        print(f'{len(expect)} Node cases, {sum(ts != spec for ts, spec in expect)} KD differences')
    if args.only != 'mutants':
        for _, backend in common.PAIRS:
            exe, error = build(g, backend, f'rs_{backend}')
            if exe is None:
                print(f'rs/{backend}: compile/verify failed: {error}')
                failed = True
                continue
            if args.only in (None, 'cases'):
                diffs = compare(exe, expect)
                print(f'rs/{backend}: {len(diffs)} unexplained differences')
                for diff in diffs[:8]:
                    print('  DIFF', diff)
                failed |= bool(diffs)
            if args.only in (None, 'perf'):
                for cell in ('record_m', 'record_l', 'key_l', 'tiny'):
                    p = subprocess.run([str(exe), 'perf', str(args.rounds), cell],
                                       capture_output=True, text=True, check=True, timeout=3600)
                    hand, pruv = (json.loads(line) for line in p.stdout.splitlines())
                    ratio = pruv['median_ns'] / max(hand['median_ns'], 1)
                    print(f'rs/{backend} smoke, loaded {cell} n={pruv["n"]}: '
                          f'hand {hand["median_ns"]} ns, Pruv {pruv["median_ns"]} ns, {ratio:.3f}x')
    if args.only in (None, 'mutants'):
        failed |= mutants(g, expect)
    return int(failed)


if __name__ == '__main__':
    sys.exit(main())
