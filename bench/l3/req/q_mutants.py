"""Build each synchronous decision mutant in isolation and run its killer fixture."""
import argparse
import importlib.util
from concurrent.futures import ThreadPoolExecutor
import json
import os
from pathlib import Path
import shutil
import sys
import tempfile

sys.dont_write_bytecode = True
import compare
import test_impl
from common import HERE, load_all
from oracle import run_oracle
from port import build_product

PORT = HERE / 'port'
MUT = HERE / 'work/mut'
TITLE_INSERT = 'titles = map_insert::<String, Ttl>(move titles, string_from(id), Ttl { t: string_from(title) });'
SITES = {
    'M01': ('source_unknown();\n    return -1;\n  }\n  let engine: i64 = rq_src_engine(si);\n  if !folder_of(folder) { return -1; }\n  // The hand', 'return 0;\n  }\n  let engine: i64 = rq_src_engine(si);\n  if !folder_of(folder) { return -1; }\n  // The hand'),
    'M02': ('if c == 1 {', 'if false {'),
    'M04': (TITLE_INSERT, 'match map_get::<String, Ttl>(titles, id) { Some(_) => {} None => {' + TITLE_INSERT + '} }'),
    'M05': ('if len(t.t) > 0 {', 'if true {'),
    'M06': ('if rq_from_app_action() {', 'if false {'),
    'M07': ('if !known {', 'if false {'),
    'M08': ('if !rq_opening_insert(key) {', 'if len(key) < 549755813888 && len(real) < 549755813888 { key = string_push_str(move key, real); }\n  if !rq_opening_insert(key) {'),
    'M09': ('  rq_opening_remove(key);', ''),
    'M10': ('let ms=a[0].as_i64().unwrap();','let ms=a[0].as_i64().unwrap()-1;'),
    'M11': ('if e["name"]=="AbortError"{return -8}', 'if e["name"]=="AbortError" && e["class"]!="plain"{return -8}'),
    'M12': ('if rq_cancelled() {\n    rq_fail_cancel();', 'if false {\n    rq_fail_cancel();'),
    'M13': ('let raced: i64 = bound_session_id(en, thread);', 'let raced: i64 = -1;'),
    'M14': ('    if len(copied.path) > 0 { rq_rm(copied.path); }', ''),
    'M15': ('    k = 80;', '    k = 80;\n    if o[79] >= 55296 && o[79] <= 56319 { k = 79; }'),
    'M16': ('if len(account) > 0 {', 'if false {'),
}
# Retain the last matching index across the same forward iteration.
BOUND_SCAN = """
  let mut i: i64 = 0;
  while i < n
    invariant 0 <= i
    decreases n - i
  {
    let f: i64 = rq_s_flags(i);
    let mut skip: bool = f % 2 == 1;
    if !skip { skip = rq_is_temporary(i); }
    if !skip && session_threads(i, f, engine, thread) {
      let id: ref str = rq_s_id(i);
      if len(id) == 0 { return -1; }
      return i;
    }
    i = i + 1;
  }
  return -1;"""
SITES['M03'] = BOUND_SCAN, (
    '\n  let mut found: i64 = -1;' + BOUND_SCAN
).replace('invariant 0 <= i', 'invariant 0 <= i && found >= -1').replace(
    'return i;', 'found = i;').replace('  return -1;', '  return found;')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--only')
    parser.add_argument('--jobs', type=int, default=2)
    args = parser.parse_args()
    ids = args.only.upper().split(',') if args.only else sorted(SITES) + ['M17']
    if set(ids) - set(SITES) - {'M17'}:
        parser.error('unknown mutant')
    os.environ.setdefault('PRUVC_RS', '/Users/spica4345/Projects/pruv/pruvc-rs/target/release/pruvc')
    MUT.mkdir(parents=True, exist_ok=True)
    cases = [c for c in load_all() if c.get('killer') in ids]
    oracle = dict(zip((c['id'] for c in cases), run_oracle(cases)))
    # the supervisor configure (port/run.py --only product); named so it does not shadow req/common.py
    spec = importlib.util.spec_from_file_location('supervisor_common', HERE.parent / 'supervisor/common.py')
    sup = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(sup)
    g, sh = sup.configure(MUT / 'build')
    deps = build_product.dependencies(sh, g.RUSTC)
    # Run the pristine product on the very same fixture before crediting a kill.
    base = MUT/'baseline'
    build_product.build(g, sh, deps, base, base/'product')
    baseline = dict(zip((c['id'] for c in cases),test_impl.run_runner(base/'product', cases)))

    def run(mid):
        result = {'id': mid, 'killers': [], 'sites': [], 'detail': ''}
        def finish(status, detail=''):
            return dict(result, status=status, detail=detail)
        if mid == 'M17':
            return finish('not-applicable', 'packet pool length probe; no packet input on the sync product')
        mine = [c for c in cases if c['killer'] == mid]
        result['killers'] = [c['id'] for c in mine]
        if not mine:
            return finish('site-missing', 'no killer fixture')
        path = PORT / ('scenario.rs' if mid in ('M10', 'M11') else 'port.pruv')
        old, new = SITES[mid]
        src = path.read_text()
        if src.count(old) != 1:
            return finish('site-missing', f'{src.count(old)} matches')
        result['sites'] = [f'{path.name}:{src[:src.index(old)].count(chr(10))+1}']
        with tempfile.TemporaryDirectory(prefix=mid+'-', dir=MUT) as tmp:
            d = Path(tmp)
            for f in ('port.pruv','pruv.json','scenario.rs'):
                shutil.copy(PORT/f, d/f)
            (d/path.name).write_text(src.replace(old,new))
            try:
                build_product.build(g,sh,deps,d,d/'product',d/'port.pruv',d/'scenario.rs')
            except RuntimeError as e:
                detail=str(e)
                return finish('verification-rejected' if "'stage': 'verify'" in detail else 'build-error',detail[-500:])
            lines = test_impl.run_runner(d/'product',mine)
        expected = [oracle[c['id']] for c in mine]
        before = compare.compare_batch(expected, [baseline[c['id']] for c in mine], policies={})
        after = compare.compare_batch(expected, lines, policies={})
        if not before['ok']:
            return finish('baseline-diff', str(before['results'][0])[:300])
        for res in after['results']:
            if res.get('reason'):
                return finish('crash',str(res)[:300])
            if res['class']=='unexplained':
                return finish('killed',res['path'])
        return finish('survived')
    with ThreadPoolExecutor(max_workers=max(1,args.jobs)) as pool:
        results=list(pool.map(run,ids))
    (MUT/'report.json').write_text(json.dumps({'mutants':results},indent=2))
    for r in results:
        print(r['id'],r['status'],','.join(r['killers']),r['detail'])
    return int(any(r['status'] not in ('killed','verification-rejected','not-applicable') for r in results))

if __name__=='__main__':
    sys.exit(main())
