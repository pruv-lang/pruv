"""Verify the Pruv modules, compile hand and generated Rust together and compare all cases."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess as sp
import tempfile
import sys
import re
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


def judge(tmp, piece, args):
    guard()
    sol, exe = tmp / 'sol.rs', tmp / 'check'
    sp.run([PRUVC, HERE / (piece+'.pruv'), '--emit', 'rs', '-o', sol], check=True)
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
    sp.run(['rustc','--edition=2021','-O','-C','lto=fat','--cfg',piece,'-L',f'dependency={deps}',
            '--extern',f'serde_json={serde}',tmp/'main.rs','-o',exe], check=True)
    cases = list(getattr(generate,piece+'_cases')())
    lines = ''.join(json.dumps(c)+'\n' for c in cases)
    guard()
    oracle = sp.check_output(['node','--disable-warning=ExperimentalWarning',HERE/'oracle.cjs',
                              tmp/'src/documents',piece],input=lines,text=True).rstrip('\n').split('\n')
    both = sp.check_output([exe],input=lines,text=True).rstrip('\n').split('\n')
    assert len(cases) == len(oracle) == len(both) > 0
    hashes = []
    different = 0
    for i,(ref,pair) in enumerate(zip(oracle,both)):
        results = [json.loads(ref),*json.loads(pair)]
        if piece == 'png':
            assert results[1] == results[2]
            different += results[0] != results[2]
            results = list(map(png_payload, results))
        h = list(map(digest,results))
        if len(set(h)) != 1:
            raise ValueError((piece,i,h,[str(r)[:350] for r in results]))
        if args.hashes:
            print(piece,i,h[0])
        hashes.append(h[0])
    if different:
        print(piece,different,'different encodings')
    print(piece,len(hashes),'matched',digest(hashes),flush=True)


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('pieces',nargs='*',default=['zip','decode','chunker','search','png','archive'])
    parser.add_argument('--timing',action='store_true')
    parser.add_argument('--hashes',action='store_true')
    args = parser.parse_args()
    if args.timing:
        os.environ['TIMING']='1'
    with tempfile.TemporaryDirectory(prefix='shadowdoc_',suffix='_lair',dir='/tmp') as d:
        with sp.Popen(['git','-C',LAIR,'archive',REV,'src/documents','src/shared/document-limits.ts'],stdout=sp.PIPE) as archive:
            sp.run(['tar','-x','-C',d],stdin=archive.stdout,check=True)
            if archive.wait():
                raise SystemExit('git archive failed')
        for piece in args.pieces:
            judge(Path(d),piece,args)
