// From the repository root, build the release compiler once:
//   cargo build --release --manifest-path pruvc-rs/Cargo.toml
//   node tests/napi/callcost.cjs
// This opt-in benchmark rebuilds the addon under target/callcost. Run on an
// idle machine. Counts model the successful path with bridge/node/Cargo.lock.
'use strict'
const assert = require('node:assert/strict')
const fs = require('node:fs')
const path = require('node:path')
const { execFileSync } = require('node:child_process')

const root = path.resolve(__dirname, '../..')
const bridge = path.join(root, 'bridge/node')
const target = path.join(root, 'pruvc-rs/target')
const work = path.join(target, 'callcost')
const rust = path.join(work, 'src/lib.rs')
fs.mkdirSync(path.dirname(rust), { recursive: true })
for (const name of ['Cargo.lock', 'build.rs', 'build.mjs']) {
  fs.copyFileSync(path.join(bridge, name), path.join(work, name))
}
const manifest = fs.readFileSync(path.join(bridge, 'Cargo.toml'), 'utf8')
fs.writeFileSync(path.join(work, 'Cargo.toml'),
  manifest.replace('"napi4"', '"napi8"').replace('../../bench', path.join(root, 'bench').replaceAll('\\', '/')))
execFileSync(path.join(target, 'release/pruvc'), [
  path.join(__dirname, 'callcost.pruv'), '--emit', 'napi', '--napi-state', 'Cache', '-o', rust
], { stdio: 'inherit' })
execFileSync(process.execPath, [path.join(work, 'build.mjs')], {
  stdio: 'inherit', env: { ...process.env, CARGO_TARGET_DIR: path.join(work, 'target') }
})
const api = require(path.join(work, 'pruv_bridge.node'))

// napi-derive reads each required field via get_named_property, typeof,
// then a value getter (two UTF-8 reads for String). Count emitted fields.
const glue = fs.readFileSync(rust, 'utf8')
function fields(name) {
  const body = glue.split('pub struct PruvIn_' + name + ' {')[1].split('}')[0]
  const types = [...body.matchAll(/pub \w+: (\w+),/g)].map(m => m[1])
  assert(types.length && types.every(t => ['f64', 'bool', 'String'].includes(t)))
  return types.reduce((n, t) => n + (t === 'String' ? 4 : 3), 0)
}

const samples = []
function time(fn, iterations) {
  let checksum = 0
  const start = process.hrtime.bigint()
  for (let i = 0; i < iterations; i++) checksum += fn(i)
  const elapsed = Number(process.hrtime.bigint() - start)
  assert(Number.isFinite(checksum))
  return elapsed / iterations
}
function bench(name, calls, native, js, iterations = 100000) {
  for (const i of [0, 1]) assert.equal(native(i), js(i))
  const rounds = [[], []]
  const fns = [native, js]
  for (const fn of fns) time(fn, Math.min(iterations, 20000))
  for (let r = 0; r < 9; r++) {
    for (const k of [r % 2, 1 - r % 2]) rounds[k].push(time(fns[k], iterations))
  }
  const [ns, baseline] = rounds.map(a => a.sort((a, b) => a - b)[4])
  samples.push({ name, calls, ns })
  console.log([name, ns.toFixed(2), baseline.toFixed(2), calls].join('\t'))
}

console.log('case\tnative ns\tJS ns\tnapi calls')
// Zero arguments skip get_cb_info. Otherwise count it and create_double.
bench('noop', 1, () => api.noop(), () => 0)
bench('add', 4, i => api.add(i, 2), i => i + 2)
const four = { id: 7, score: 1.5, active: true, label: 'abc' }
const eight = { ...four, rank: 1, weight: 0.5, ready: false, name: 'xyz' }
const sixteen = { ...eight, age: 4, rate: 2.5, valid: true, city: 'abc',
  size: 8, width: 3.5, open: false, tag: 'xyz' }
for (const [name, row] of [['One', { id: 7 }], ['Four', four], ['Sixteen', sixteen]]) {
  const read = api['read' + name]
  bench('read' + name, 2 + fields(name), () => read(row), () => row.id, 30000)
}
for (const n of [1, 8, 32]) {
  const rows = Array.from({ length: n }, (_, i) => ({ ...eight, active: i === n - 1 }))
  // Array length once, get_element once per row.
  bench('pick' + n, 3 + n * (1 + fields('Eight')), () => api.pick(rows), () => {
    for (let i = 0; i < rows.length; i++) if (rows[i].active) return i
    return -1
  }, Math.ceil(50000 / n))
}
for (const n of [1, 32, 1024]) {
  const xs = new Float64Array(n).fill(1.5)
  // is_array plus four buffer/view checks, regardless of length.
  bench('sum' + n, 7, () => api.sumColumn(xs), () => {
    let sum = 0
    for (let i = 0; i < xs.length; i++) sum += xs[i]
    return sum
  })
}
const state = { values: Array.from({ length: 32 }, (_, i) => i) }
const cache = api.makeCache(state.values)
// Both handles use napi_unwrap and check_object_type_tag. JS reads the same resident state.
bench('byValue', 4, () => api.byValue(cache), () => state.values.length)
bench('byRef', 4, () => api.byRef(cache), () => state.values.length)
bench('scalar', 3, i => api.scalar(i), i => i)
const record = id => ({ id, score: 1.5, active: true, label: 'abc' })
assert.deepEqual(api.record(7), record(7))
// One input, four values, create_object and define_properties, plus cb_info.
bench('record', 8, i => api.record(i).id, i => record(i).id, 30000)

function fit(label, rows) {
  const x = rows.reduce((s, r) => s + r.calls, 0) / rows.length
  const y = rows.reduce((s, r) => s + r.ns, 0) / rows.length
  const b = rows.reduce((s, r) => s + (r.calls - x) * (r.ns - y), 0) /
    rows.reduce((s, r) => s + (r.calls - x) ** 2, 0)
  console.log(label, 'a =', (y - b * x).toFixed(2), 'ns, b =', b.toFixed(3), 'ns/call')
}
fit('all', samples)
fit('record inputs', samples.filter(r => /^(read|pick)/.test(r.name)))
