"""Verify the Pruv modules, compile hand and generated Rust together and compare all cases."""
import argparse
import hashlib
import json
import math
import os
from pathlib import Path
import subprocess as sp
import tempfile
import sys
import re
import shutil
import zlib

sys.dont_write_bytecode = True
import generate

HERE = Path(__file__).resolve().parent
PRUVC = Path(os.getenv('PRUVC', HERE.parents[2] / 'pruvc-rs/target/release/pruvc')).resolve()
LAIR = os.getenv('LAIR', '/Users/spica4345/Projects/lair')
REV = '8df146059'


def guard():
    if sys.platform == 'darwin':
        free = int(sp.check_output(['memory_pressure'], text=True).split('free percentage:')[-1].strip(' %\n'))
        sp.run(['sysctl', 'vm.swapusage'], check=True)
        print('free', free, 'load', os.getloadavg(), flush=True)
        if free < 50:
            raise SystemExit('Insufficient memory headroom')


def digest(x):
    return hashlib.sha256(json.dumps(x, sort_keys=True, separators=(',', ':')).encode()).hexdigest()


def png_payload(encoded):
    if not encoded:
        return None
    data = bytes.fromhex(encoded)
    assert data[:8] == bytes.fromhex('89504e470d0a1a0a')
    pos = 8
    result = []
    for expected in (b'IHDR',b'IDAT',b'IEND'):
        n = int.from_bytes(data[pos:pos+4], 'big')
        block = data[pos+4:pos+8+n]
        assert block[:4] == expected and len(block) == n+4
        assert zlib.crc32(block) == int.from_bytes(data[pos+8+n:pos+12+n],'big')
        body = block[4:]
        if expected == b'IDAT':
            reader = zlib.decompressobj()
            body = reader.decompress(body) + reader.flush()
            assert reader.eof and not reader.unused_data
        result.append(body.hex())
        pos += n + 12
    assert pos == len(data)
    return result


def benchmark(exe, piece, index, case):
    line = json.dumps(case) + '\n'

    def run(mode, prefix=()):
        return sp.run([*prefix, exe], input=line, text=True, capture_output=True,
                      env=dict(os.environ, DOC_BENCH=mode), check=True)

    pairs = json.loads(run('pairs').stdout)
    assert len(pairs) == 21
    hand, pruv = (sorted(values) for values in zip(*pairs))
    overlap = max(hand[5], pruv[5]) <= min(hand[15], pruv[15])
    print(piece, index, 'ns hand/Pruv', hand[10], pruv[10],
          f'{pruv[10]/hand[10]:.4f}x', 'IQR overlap', overlap, 'pairs', pairs)
    # A fresh child per side keeps the judge and other cases out of the peak.
    if sys.platform == 'darwin':
        prefix, pattern, scale = ['/usr/bin/time', '-l'], r'(\d+)\s+maximum resident set size', 1
    elif sys.platform.startswith('linux') and Path('/usr/bin/time').exists():
        prefix, pattern, scale = ['/usr/bin/time', '-f', 'rss=%M'], r'rss=(\d+)', 1024
    else:
        print('Peak RSS unavailable')
        return
    for side in ('hand', 'pruv'):
        peak = re.search(pattern, run(side, prefix).stderr)
        print(piece, index, side, 'peak RSS bytes', int(peak[1]) * scale)


def judge(tmp, piece, args):
    if piece == 'decode' and (HERE/'ks.bin').read_bytes() != generate.ks_table():
        raise ValueError('KS grid differs from the pinned repertoire')
    guard()
    sol, exe = tmp / 'sol.rs', tmp / 'check'
    flags = ['--proven-entries'] if piece in ('archive', 'decode', 'png', 'search') else []
    sp.run([PRUVC, HERE / (piece+'.pruv'), *flags, '--emit', 'rs', '-o', sol], check=True)
    driver = (HERE/'harness.rs').read_text().replace('@sol@',str(sol)).replace('@ks@',str(HERE/'ks.bin')).replace('@hand@',str(HERE/'hand'/(piece+'.rs')))
    driver = driver.replace("@search@",str(HERE/"hand/search.rs")).replace("@archive@",str(HERE/"archive_test.rs"))
    if piece in ('search','archive'):
        # Both Rust programs use the repository's Unicode 17 property tables.
        src = (HERE.parents[2]/'pruvc-rs/crates/pruv-core/src/unicode.rs').read_text()
        tables = re.findall(r'"(is_\w+)" => "([^"]+)"', src)
        driver += '\nmod unicode {\n' + ''.join(
            f'#[inline(always)] pub fn {name}(c:char)->bool {{ let v=c as u32; if v<128 {{matches!(v,{ranges})}} else {{{name}_wide(v)}} }}'
            f'#[inline(never)] fn {name}_wide(v:u32)->bool {{matches!(v,{ranges})}}\n'
            for name,ranges in tables) + '}\n'
    (tmp/'main.rs').write_text(driver)
    deps = PRUVC.parent/'deps'
    serde = max(deps.glob('libserde_json-*.rlib'), key=lambda p:p.stat().st_mtime)
    guard()
    sp.run([shutil.which('rustc') or Path.home()/'.cargo/bin/rustc','--edition=2021','-O','-C','lto=fat','--cfg',piece,'-L',f'dependency={deps}',
            '--extern',f'serde_json={serde}',tmp/'main.rs','-o',exe], check=True)
    cases = list(getattr(generate,piece+'_cases')())
    lines = ''.join(json.dumps(c)+'\n' for c in cases)
    guard()
    oracle = sp.check_output(['node','--disable-warning=ExperimentalWarning',HERE/'oracle.cjs',
                              tmp/'src/documents',piece],input=lines,text=True).rstrip('\n').split('\n')
    guard()
    both = sp.check_output([exe],input=lines,text=True).rstrip('\n').split('\n')
    assert len(cases) == len(oracle) == len(both) > 0
    hashes = []
    metadata = []
    different = 0
    largest_delta = 0
    for i,(ref,pair) in enumerate(zip(oracle,both)):
        results = [json.loads(ref),*json.loads(pair)]
        if piece == 'archive' and cases[i]['op'] == 'doc':
            # DOC-3 has a separate two-way check. Pruv never receives this output.
            ts_meta, rust_meta = (json.loads(r.pop()) for r in results[:2])
            assert ts_meta == rust_meta, ('metadata', i, ts_meta, rust_meta)
            metadata.append(digest(ts_meta))
            if args.hashes:
                print('metadata-hand-only', i, metadata[-1])
        if piece in ('search', 'png'):
            assert results[1] == results[2]
            if results[0] != results[2]:
                different += 1
                if args.hashes:
                    print(piece, i, 'raw TS and Rust/Pruv', digest(results[0]), digest(results[2]))
        if piece == 'search':
            for (_, ref_score), (_, score) in zip(results[0][-1], results[2][-1]):
                diff = abs(ref_score - score)
                largest_delta = max(largest_delta, diff)
                assert diff <= 8 * math.ulp(float(ref_score)), (i, ref_score, score)
            for result in results:
                result[-1] = [[cell, math.floor(score * 1e10 + 0.5)] for cell, score in result[-1]]
        if piece == 'png':
            results = list(map(png_payload, results))
        h = list(map(digest,results))
        if len(set(h)) != 1:
            raise ValueError((piece,i,h,[str(r)[:350] for r in results]))
        if args.hashes:
            print(piece,i,h[0])
        hashes.append(h[0])
    if metadata:
        print('metadata-hand-only',len(metadata),'matched',digest(metadata))
    if different:
        print(piece, different, 'different encodings' if piece == 'png' else f'score differences, max {largest_delta}')
    print(piece,len(hashes),'matched',digest(hashes),flush=True)
    if args.timing:
        for i, case in enumerate(cases):
            if case.get('big'):
                guard()
                benchmark(exe, piece, i, case)


if __name__ == '__main__':
    if not __debug__:
        raise SystemExit('Run without -O so all oracle checks are enabled')
    parser = argparse.ArgumentParser()
    parser.add_argument('pieces',nargs='*',default=['zip','decode','chunker','search','png','archive'])
    parser.add_argument('--timing',action='store_true')
    parser.add_argument('--hashes',action='store_true')
    args = parser.parse_args()
    os.environ.pop('DOC_BENCH', None)
    with tempfile.TemporaryDirectory(prefix='shadowdoc_',suffix='_lair',dir='/tmp') as d:
        print('Temporary archive:', d, flush=True)
        with sp.Popen(['git','-C',LAIR,'archive',REV,'src/documents','src/shared/document-limits.ts'],stdout=sp.PIPE) as archive:
            sp.run(['tar','-x','-C',d],stdin=archive.stdout,check=True)
            if archive.wait():
                raise SystemExit('git archive failed')
        for piece in args.pieces:
            judge(Path(d),piece,args)
