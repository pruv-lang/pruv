"""Compile the shadow kernels and compare canonical SHA-256 per fixture."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import platform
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
    return hashlib.sha256(json.dumps(canonical(value), sort_keys=True, ensure_ascii=False,
                                    separators=(',', ':'), allow_nan=False).encode()).hexdigest()


def run(tmp, pieces, args):
    archive = sp.check_output(['git', '-C', LAIR, 'archive', '8df146059', SRC,
                               'src/backend/inputs/system-resources.ts', 'src/backend/requests/system-resources.ts',
                               'src/shared/requests/system-resources.ts', 'src/shared/local-model-ports.ts',
                               'src/logic/resource-hardware.ts'])
    sp.run(['tar', '-x', '-C', tmp], input=archive, check=True)
    guard()
    data = sp.check_output(['node', '--disable-warning=ExperimentalWarning', 'oracle.mjs', tmp/SRC, *pieces],
                           text=True, env=dict(os.environ, TZ='UTC'))
    cases = [json.loads(line) for line in data.splitlines()]
    src = ['#![allow(warnings)]', 'use serde_json::Value;', 'use std::io::BufRead;']
    arms = []
    for name in pieces:
        root = HERE/name
        code = (root/'root.pruv').read_text()
        hand = (root/'hand.rs').read_text()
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
        result = sp.run([PRUVC, pruv, '--emit', 'rs', '-o', out], capture_output=True, text=True)
        if result.returncode:
            raise SystemExit(name+' '+(result.stdout+result.stderr)[:2500])
        judge = (root/'judge.rs').read_text()
        src += [f'mod {name} {{', 'pub mod hand {', hand, judge, '}',
                'pub mod generated {', out.read_text(), aliases, judge, '}}']
        arms.append(f'"{name}" => ({name}::hand::judge(v), {name}::generated::judge(v)),')
    if args.time:
        if 'process' not in pieces:
            raise SystemExit('--time requires process')
        src.append((HERE/'timing.rs').read_text())
    src += ['fn main(){',
            'if std::env::args().len()>1 { let data:String=std::io::read_to_string(std::io::stdin()).unwrap();'
            'let inputs:Vec<String>=serde_json::from_str(&data).unwrap();timing(&inputs.iter().map(String::as_str).collect::<Vec<_>>());return;}' if args.time else '',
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
    lines = sp.check_output([tmp/'judge'], input=data, text=True).splitlines()
    assert len(cases) == len(lines)
    failures = 0
    for case, line in zip(cases, lines):
        hand, generated = json.loads(line)
        label = case['piece']+'/'+case['name']
        expected = case['expected']
        if digest(hand) != digest(expected) or digest(generated) != digest(expected):
            print('FAIL', label, str(expected)[:600], str(hand)[:600], str(generated)[:600])
            failures += 1
        elif args.verbose:
            print(label, digest(expected))
    print(f'{len(cases)-failures}/{len(cases)} matching TS, hand Rust and Pruv across {len(pieces)} suites')
    if failures:
        raise SystemExit(1)
    if args.time:
        inputs = [c['input']['text'] for c in cases if c['piece']=='process' and c['input']['op']=='stat']
        pairs = json.loads(sp.check_output([tmp/'judge','time'],input=json.dumps(inputs),text=True))
        med = statistics.median
        print(f"proc stat {len(pairs)} pairs, ns/input: hand {med(h for h,p in pairs):.2f}, "
              f"Pruv {med(p for h,p in pairs):.2f}, median ratio {med(p/h for h,p in pairs):.3f}")


if __name__ == '__main__':
    os.chdir(HERE)
    parser = argparse.ArgumentParser()
    parser.add_argument('pieces', nargs='*')
    parser.add_argument('--time', action='store_true')
    parser.add_argument('-v','--verbose',action='store_true')
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix='shadowsys_',suffix='_lair',dir='/tmp') as directory:
        run(Path(directory), args.pieces or sorted(p.parent.name for p in HERE.glob('*/cases.mjs')), args)
