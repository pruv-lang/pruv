import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';

const lines = readFileSync(process.argv[2], 'utf8').split('\n');
// The pinned signatures and the local arrow's point parameters are the only
// TypeScript syntax in these declarations.
const open = lines.slice(284, 287).join('\n')
  .replace('(level: Level | null): boolean', '(level)');
const triangle = lines.slice(813, 828).join('\n').replaceAll(': { x: number; y: number }', '')
  .replace('): boolean {', ') {');
function executable(body) {
  return new Function('state', 'sub', 'from', 'to', open + '\n' + body
    + '\nreturn inSafeTriangle(from, to);');
}
const oracle = executable(triangle);

function observe(call, { owner, sub, open, from, to, ownerLeft, bounds }) {
  const reads = [];
  const ownerElement = owner === null ? null : {
    getBoundingClientRect() {
      reads.push(`owner:${owner}`);
      return { left: ownerLeft };
    },
  };
  const submenu = sub === null ? null : {
    host: { hasAttribute(name) {
      assert.equal(name, 'data-open');
      reads.push(`open:${sub}`);
      return open;
    } },
    box: { getBoundingClientRect() {
      reads.push(`submenu:${sub}`);
      const [left, right, top, bottom] = bounds;
      return { left, right, top, bottom };
    } },
  };
  const point = ([x, y]) => ({ x, y });
  const state = owner === null ? null : { subOwner: ownerElement };
  const value = call(state, submenu, point(from), point(to));
  return [Number(value), ...reads.length ? [reads.join(',')] : []].join(' ');
}

function fixture(extra = {}) {
  return { owner: 5, sub: 8, open: true, from: [0, 5], to: [5, 5],
    ownerLeft: 0, bounds: [10, 20, 0, 10], ...extra };
}

const seen = 'open:8,owner:5,submenu:8';
const fixed = [
  ['inside', fixture(), `1 ${seen}`],
  ['outside', fixture({ to: [5, 9] }), `0 ${seen}`],
  ['edge', fixture({ to: [10, 0] }), `1 ${seen}`],
  ['axis-edge', fixture({ to: [10, 5] }), `1 ${seen}`],
  ['left-opening-edge', fixture({ to: [-10, 0], bounds: [-20, -10, 0, 10] }), `1 ${seen}`],
  ['left-opening-outside', fixture({ to: [-15, 5], bounds: [-20, -10, 0, 10] }), `0 ${seen}`],
  ['equal-left-edges', fixture({ ownerLeft: 10, to: [15, 5] }), `0 ${seen}`],
  ['closed', fixture({ open: false }), '0 open:8'],
  ['missing-owner', fixture({ owner: null }), '0'],
  ['missing-submenu', fixture({ sub: null }), '0'],
  ['all-missing', fixture({ owner: null, sub: null }), '0'],
  ['coincident-corners', fixture({ bounds: [10, 20, 5, 5] }), `1 ${seen}`],
  ['coincident-corners-outside', fixture({ bounds: [10, 20, 5, 5], to: [5, 6] }), `0 ${seen}`],
  ['fractional', fixture({ from: [0.25, 0.5], to: [10.25, -0.5],
    bounds: [10.25, 20.5, -0.5, 2.125] }), `1 ${seen}`],
  ['signed-zero', fixture({ from: [-0, 0], to: [0, -0], ownerLeft: -0,
    bounds: [0, 1, 0, -0] }), `1 ${seen}`],
  ['one-ulp-outside', fixture({ to: [10 + 2 ** -49, 5] }), `0 ${seen}`],
];
for (const [name, item, expected] of fixed) assert.equal(observe(oracle, item), expected, name);

const mutants = [
  ['near-edge', 'box.left >= owner.left', 'box.left > owner.left', 'equal-left-edges'],
  ['zero-sign', 'd1 < 0 || d2 < 0 || d3 < 0', 'd1 <= 0 || d2 <= 0 || d3 <= 0', 'edge'],
  ['vertex-permutation', 'side(to, a, b)', 'side(to, b, a)', 'inside'],
  ['open-guard', ' || !isOpen(sub)', '', 'closed'],
];
for (const [name, before, after, witness] of mutants) {
  const [, item, expected] = fixed.find(([label]) => label === witness);
  const changed = triangle.replace(before, after);
  assert.notEqual(changed, triangle, name);
  assert.notEqual(observe(executable(changed), item), expected, name);
  console.error(`MUTANT killed ${name}: ${witness}`);
}

const buffer = new DataView(new ArrayBuffer(8));
function bits(number) {
  buffer.setFloat64(0, number);
  return buffer.getBigUint64(0).toString(16);
}

let seed = 0x41485a01;
function draw(n) {
  seed ^= seed << 13;
  seed ^= seed >>> 17;
  seed ^= seed << 5;
  return (seed >>> 0) % n;
}
const coordinate = () => (draw(16385) - 8192) / 16;
function emit(name, item) {
  const opts = [item.owner ?? '-', item.sub ?? '-', +item.open];
  const floats = [...item.from, ...item.to, item.ownerLeft, ...item.bounds];
  console.log(JSON.stringify([name, [...opts, ...floats.map(bits)].join(' '), observe(oracle, item)]));
}
for (const [name, item] of fixed) emit(name, item);
for (let index = 0; index < 20000; index++) {
  const left = coordinate();
  const top = coordinate();
  const right = left + draw(3201) / 16;
  const bottom = top + draw(3201) / 16;
  const ownerLeft = draw(5) === 0 ? left : coordinate();
  const from = [coordinate(), coordinate()];
  const near = left >= ownerLeft ? left : right;
  emit(`seed-${index}`, fixture({
    owner: draw(8) === 0 ? null : draw(65536),
    sub: draw(8) === 0 ? null : draw(65536),
    open: draw(5) !== 0,
    from,
    to: [from, [near, top], [near, bottom], [coordinate(), coordinate()]][draw(4)],
    ownerLeft,
    bounds: [left, right, top, bottom],
  }));
}
