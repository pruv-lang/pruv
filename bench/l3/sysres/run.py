"""Compile the shadow kernels and compare canonical SHA-256 per fixture."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import platform
import re
import statistics
import subprocess as sp
import tempfile

HERE = Path(__file__).resolve().parent
LAIR = Path(os.environ.get('LAIR', '/Users/spica4345/Projects/lair'))
PRUVC = Path(os.environ.get('PRUVC', HERE.parents[2]/'pruvc-rs/target/release/pruvc')).resolve()
SRC = 'src/backend/system-resources'


def guard(gb=1):
    if platform.system() == 'Darwin':
        free = int(sp.check_output(['memory_pressure'], text=True).strip().split()[-1].rstrip('%'))
        if free - gb*6.25 < 30:
            raise SystemExit(f'Insufficient free memory ({free}%)')


def canonical(x):
    if isinstance(x, dict):
        return {k: canonical(v) for k, v in x.items()}
    if isinstance(x, list):
        return [canonical(v) for v in x]
    return int(x) if isinstance(x, float) and x.is_integer() else x


def digest(value):
    return hashlib.sha256(json.dumps(canonical(value), sort_keys=True, ensure_ascii=True,
                                    separators=(',', ':'), allow_nan=False).encode()).hexdigest()


def verify_pairs(name, code, hand):
    # Catch omitted or orphaned functions. This inventory is not a performance verdict.
    names = r'^(?:pub )?fn (\w+)'
    p = re.findall(names, code, re.M)
    r = re.findall(names, hand, re.M)
    if p != r or not p:
        raise SystemExit(f'{name}: function list differs: {p} vs {r}')
    if re.search(r'\b(?:trusted|foreign)\b', code):
        raise SystemExit(f'{name}: unexpected host declaration')


def oracle_cases(tmp, pieces):
    groups = {}
    for name in pieces:
        revision = '8529fd6d7' if name == 'detail' else '8df146059'
        groups.setdefault(revision, []).append(name)
    cases = {name: [] for name in pieces}
    for revision, names in groups.items():
        root = tmp/revision
        root.mkdir()
        archive = sp.check_output(['git', '-C', LAIR, 'archive', revision, SRC,
                                   'src/backend/inputs/system-resources.ts', 'src/backend/requests/system-resources.ts',
                                   'src/shared/requests/system-resources.ts', 'src/shared/local-model-ports.ts',
                                   'src/logic/resource-hardware.ts'])
        sp.run(['tar', '-x', '-C', root], input=archive, check=True)
        guard()
        data = sp.check_output(['node', '--disable-warning=ExperimentalWarning', 'oracle.mjs', root/SRC, *names],
                               text=True, env=dict(os.environ, TZ='UTC'))
        for line in data.split('\n'):
            if line:
                case = json.loads(line)
                cases[case['piece']].append(case)
    if 'detail' in cases and not any(c['name'] == 'detail-split-surrogate' for c in cases['detail']):
        raise SystemExit('Missing detail/detail-split-surrogate regression case')
    return [case for group in cases.values() for case in group]


def run(tmp, pieces, args):
    cases = oracle_cases(tmp, pieces)
    src = ['#![allow(warnings)]', 'use serde_json::Value;', 'use std::io::BufRead;']
    arms = []
    for name in pieces:
        root = HERE/name
        code = (root/'root.pruv').read_text()
        hand = (root/'hand.rs').read_text()
        verify_pairs(name, code, hand)
        aliases = ''
        if name == 'snapshot':
            for module, folder in [('cards','gpu'),('cim','windows')]:
                (tmp/(module+'.pruv')).write_text((HERE/folder/'root.pruv').read_text())
                hand = 'mod '+module+' {\n'+(HERE/folder/'hand.rs').read_text()+'\n}\n'+hand
            for folder in ('summary','commands'):
                code = (HERE/folder/'root.pruv').read_text()+'\n'+code
                hand = (HERE/folder/'hand.rs').read_text()+'\n'+hand
            aliases = 'use self::pruv_m_t_2_5_cards_4_Card as Card;'
        if name == 'gate':
            code = (HERE/'policy/root.pruv').read_text() + '\n' + code
            hand = (HERE/'policy/hand.rs').read_text() + '\n' + hand
        if name in ('detail', 'cleanup'):
            code = (HERE/'process/root.pruv').read_text() + '\n' + code
            hand = (HERE/'process/hand.rs').read_text() + '\n' + hand
        if name == 'disks':
            code = (HERE.parent/'mountlist/root.pruv').read_text() + '\n' + code
            hand = (HERE.parent/'mountlist/hand/mountlist.rs').read_text() + '\n' + hand
        pruv = tmp/(name+'.pruv')
        pruv.write_text(code)
        out = tmp/(name+'.rs')
        guard()
        flags = ['--proven-entries'] if name in ('disks', 'gate') else []
        result = sp.run([PRUVC, pruv, *flags, '--emit', 'rs', '-o', out], capture_output=True, text=True)
        if result.returncode:
            raise SystemExit(name+' '+(result.stdout+result.stderr)[:2500])
        judge = (root/'judge.rs').read_text()
        if name == 'disks':
            aliases += 'macro_rules! read { ($($arg:expr),* $(,)?) => { pruv_bind_read_disks($($arg),*)() }; }'
            hand += '\nmacro_rules! read { ($($arg:expr),* $(,)?) => { read_disks($($arg),*) }; }'
        src += [f'mod {name} {{', 'pub mod hand {', hand, judge, '}',
                'pub mod generated {', out.read_text(), aliases, judge, '}}']
        arms.append(f'"{name}" => ({name}::hand::judge(v), {name}::generated::judge(v)),')
    src += ['fn main(){',
            'for line in std::io::stdin().lock().lines(){',
            'let x:Value=serde_json::from_str(&line.unwrap()).unwrap(); let v=&x["input"];',
            'let pair=match x["piece"].as_str().unwrap(){', *arms, '_=>unreachable!()};',
            'println!("{}",serde_json::to_string(&pair).unwrap()); }}']
    (tmp/'main.rs').write_text('\n'.join(src))
    deps = PRUVC.parent/'deps'
    serde = max(deps.glob('libserde_json-*.rlib'), key=lambda p:p.stat().st_mtime)
    sha = max(deps.glob('libsha2-*.rlib'), key=lambda p:p.stat().st_mtime)
    guard(2)
    sp.run(['rustc','--edition=2021','-L',f'dependency={deps}','--extern',f'serde_json={serde}',
            '--extern',f'sha2={sha}','-C','lto=thin','-O', tmp/'main.rs','-o',tmp/'judge'], check=True)
    inputs = ''.join(json.dumps({'piece': c['piece'], 'input': c['input']})+'\n' for c in cases)
    lines = sp.check_output([tmp/'judge'], input=inputs, text=True).rstrip('\n').split('\n')
    if len(cases) != len(lines):
        raise SystemExit(f'Expected {len(cases)} outputs, got {len(lines)}')
    failures = 0
    for case, line in zip(cases, lines):
        hand, generated = json.loads(line)
        label = case['piece']+'/'+case['name']
        expected = case['expected']
        actual = digest(generated)
        oracle = digest(expected)
        if digest(hand) != oracle or actual != oracle:
            print('HASH', label, oracle, actual)
            print('FAIL', label, str(expected)[:600], str(hand)[:600], str(generated)[:600])
            failures += 1
        elif args.verbose:
            print(label, oracle)
    print(f'{len(cases)-failures}/{len(cases)} matching TS, hand Rust and Pruv across {len(pieces)} suites')
    if failures:
        raise SystemExit(1)
    if args.time:
        time_cache(tmp, cases)


def time_cache(tmp, cases):
    # Only cache is structurally aligned. Keep the timed release crate dependency-free.
    traces = []
    for case in cases:
        if case['piece'] != 'cache':
            continue
        v = case['input']
        row = [{'hardware': '0', 'disks': '1', 'exec': '2'}[v['kind']]]
        for x in v['steps']:
            row.extend('_' if x[k] is None else str(int(x[k]))
                       for k in ('at', 'next', 'match', 'reset', 'race', 'warm'))
        traces.append((len(v['steps']), case['name'], ' '.join(row) + '\n'))
    (tmp/'Cargo.toml').write_text(
        '[package]\nname="cache-time"\nversion="0.0.0"\nedition="2021"\n'
        '[[bin]]\nname="cache-time"\npath="timing.rs"\n[workspace]\n')
    (tmp/'timing.rs').write_text('mod hand {\n' + (HERE/'cache/hand.rs').read_text()
                                 + '\n}\n#[path="cache.rs"] mod generated;\n'
                                 + (HERE/'timing.rs').read_text())
    guard(4)
    sp.run(['cargo', 'build', '--release', '--offline', '--target-dir', tmp/'target'],
           cwd=tmp, check=True)
    exe = tmp/'target/release/cache-time'
    data = sp.check_output([exe], input=''.join(t[2] for t in traces), text=True)
    pairs = [tuple(map(float, line.split())) for line in data.splitlines()]
    if len(pairs) != 12:
        raise SystemExit('Incomplete cache timings')
    hand, generated = zip(*pairs)
    med = statistics.median
    ratios = [p/h for h, p in pairs]
    overlap = max(min(hand), min(generated)) <= min(max(hand), max(generated))
    print(f'cache {len(pairs)} pairs, ns/step: hand {med(hand):.3f}, '
          f'Pruv {med(generated):.3f}, median ratio {med(ratios):.4f}, range overlap {overlap}')
    print('cache pairs', json.dumps(pairs))
    count, name, largest = max(traces)
    for side in ('hand', 'generated'):
        darwin = platform.system() == 'Darwin'
        result = sp.run(['/usr/bin/time', '-l' if darwin else '-v', exe, side],
                        input=largest, capture_output=True, text=True, check=True,
                        env=dict(os.environ, LC_ALL='C'))
        pattern = r'(\d+)\s+maximum resident set size' if darwin else r'Maximum resident set size \(kbytes\):\s*(\d+)'
        rss = int(re.search(pattern, result.stderr).group(1)) * (1 if darwin else 1024)
        print(f'cache peak RSS {side} {name} ({count} steps) {rss} bytes')


if __name__ == '__main__':
    os.chdir(HERE)
    parser = argparse.ArgumentParser()
    suites = sorted(p.parent.name for p in HERE.glob('*/cases.mjs'))
    parser.add_argument('pieces', nargs='*')
    parser.add_argument('--time', action='store_true')
    parser.add_argument('-v','--verbose',action='store_true')
    args = parser.parse_args()
    if any(name not in suites for name in args.pieces) or len(set(args.pieces)) != len(args.pieces):
        parser.error('Specify each suite at most once from '+', '.join(suites))
    if args.time and args.pieces and "cache" not in args.pieces:
        parser.error("--time requires cache")
    with tempfile.TemporaryDirectory(prefix='shadowsys_',suffix='_lair',dir='/tmp') as directory:
        run(Path(directory), args.pieces or suites, args)
