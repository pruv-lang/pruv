import assert from 'node:assert/strict';
import {createHash} from 'node:crypto';
import {mkdtempSync, readFileSync, rmSync, writeFileSync} from 'node:fs';
import {stripTypeScriptTypes} from 'node:module';
import {tmpdir} from 'node:os';
import {join} from 'node:path';

// Judge for bench/l3/rcpttrim. The oracle is the real src/remote/receipt-store.ts of Lair 54e1878a (whole-file SHA-256
// asserted) imported as it is and run on a real node:sqlite file per case: get / begin / trim / droppedBefore are driven as the
// host would, and the Pruv entries are fed the same facts (state text, request id and hash, the rows left after the 24 h delete,
// the stored droppedBefore text). The temp dirs live under os.tmpdir() and are removed per case.
const [source, wirePath, seed, randomCount] = process.argv.slice(2);
const f = 'src/remote/receipt-store.ts';
const text = readFileSync(join(source, f), 'utf8');
assert.equal(createHash('sha256').update(text).digest('hex'), '9854856de9c3180f3cbf13e959504a60b4831f15d90a6cbe049b334fb30e8b4f', f);
const lines = text.split('\n');
assert.match(lines[68], /const state = row\.state === 'done'/);
assert.match(lines[83], /Buffer\.byteLength\(requestId\) \+ hash\.length/);
assert.match(lines[104], /trim\(deviceId: string, now: number\)/);
assert.match(lines[114], /count > MAX_ROWS \|\| bytes > MAX_BYTES/);
assert.match(lines[122], /now - row\.at <= DAY_MS/);
assert.match(lines[148], /Number\(row\.value\)/);
// strip mode cannot erase the `private readonly log` parameter property: write it out (the only text change; asserted).
const ctor = 'private constructor(db: DatabaseSync, private readonly log: (line: string) => void) {\n    this.db = db;';
assert.ok(text.includes(ctor));
const runnable = text.replace(ctor, 'log;\n  private constructor(db: DatabaseSync, log: (line: string) => void) {\n    this.db = db;\n    this.log = log;');
const {ReceiptStore} = await import('data:text/javascript;base64,' + Buffer.from(stripTypeScriptTypes(runnable)).toString('base64'));

const DAY = 86_400_000;
const rows = [];
const counts = {};
let kd = 0;
const push = (tag, fields, expected) => { counts[tag] = (counts[tag] ?? 0) + 1; rows.push([tag, ...fields, expected].join(' ')); };
const hex = s => 'x' + Buffer.from(s, 'utf8').toString('hex');
const list = a => (a.length ? a.join(',') : '-');
const flag = b => (b ? 1 : 0);

function withStore(fn) {
  const dir = mkdtempSync(join(tmpdir(), 'rcpt-'));
  const store = ReceiptStore.open(dir, () => {});
  assert.ok(store);
  try { return fn(store, store.db); } finally { store.close(); rmSync(dir, {recursive: true, force: true}); }
}

function tCase(state, result, parseHint) {
  const expected = withStore((store, db) => {
    db.prepare("INSERT INTO receipts (device_id, request_id, hash, state, result, at, size) VALUES ('dev', 'r', 'h', ?, ?, 1, 1)").run(state, result);
    const r = store.get('dev', 'r');
    assert.notEqual(r, null);
    assert.notEqual(r, 'error');
    return {code: {interrupted: 0, processing: 1, done: 2}[r.state] * 2 + ('result' in r ? 1 : 0)};
  }).code;
  let parseOk = true;
  if (result !== null) { try { JSON.parse(result); } catch { parseOk = false; } } else parseOk = parseHint;
  push('T', [hex(state), flag(result === null), flag(parseOk)], expected);
}

function rCase(requestId, hash) {
  const size = withStore((store, db) => {
    assert.equal(store.begin('dev', requestId, hash, 1), true);
    return db.prepare('SELECT size FROM receipts WHERE request_id = ?').get(requestId).size;
  });
  assert.equal(size, Buffer.byteLength(requestId) + hash.length);
  push('R', [hex(requestId), hex(hash)], size);
}

function eCase(specs, current, now) {
  const [at, size, count0, bytes0, expected] = withStore((store, db) => {
    const insert = db.prepare("INSERT INTO receipts (device_id, request_id, hash, state, result, at, size) VALUES (?, ?, 'h', ?, NULL, ?, ?)");
    db.exec('BEGIN');
    specs.forEach((r, i) => insert.run('dev', 'r' + i, r.state, r.at, r.size));
    insert.run('other', 'o1', 'done', now - 5, 12345);
    db.exec('COMMIT');
    const meta = () => db.prepare("SELECT value FROM meta WHERE key = 'droppedBefore'").get()?.value;
    if (current !== null) db.prepare("INSERT OR REPLACE INTO meta (key, value) VALUES ('droppedBefore', ?)").run(String(current));
    const before = meta();
    const total = db.prepare("SELECT COUNT(*) AS count, COALESCE(SUM(size), 0) AS bytes FROM receipts WHERE device_id = 'dev' AND (state = 'processing' OR at >= ?)").get(now - DAY);
    const left = db.prepare("SELECT at, size FROM receipts WHERE device_id = 'dev' AND state != 'processing' AND at >= ? ORDER BY at ASC").all(now - DAY);
    assert.equal(store.trim('dev', now), true);
    const after = db.prepare("SELECT COUNT(*) AS count, COALESCE(SUM(size), 0) AS bytes FROM receipts WHERE device_id = 'dev'").get();
    const afterMeta = meta();
    const write = afterMeta !== before ? Number(afterMeta) : -1;
    assert.equal(db.prepare("SELECT COUNT(*) AS c FROM receipts WHERE device_id = 'other'").get().c, 1);
    return [left.map(r => r.at), left.map(r => r.size), total.count, total.bytes,
      [total.count - after.count, after.count, after.bytes, write].join(',')];
  });
  push('E', [list(at), list(size), count0, bytes0, now, current ?? 0], expected);
}

function dCase(value) {
  const real = withStore((store, db) => {
    db.prepare("INSERT OR REPLACE INTO meta (key, value) VALUES ('droppedBefore', ?)").run(value);
    return store.droppedBefore();
  });
  const handled = /^[0-9]+$/.test(value) && BigInt(value) <= 9007199254740991n;
  if (handled) assert.equal(real, Number(value));
  else if (real !== 0) kd++;
  push('D', [hex(value)], handled ? Number(value) : -1);
}

// ---- cases
let state = (Number(seed) >>> 0) || 1;
const rnd = n => { state ^= state << 13; state >>>= 0; state ^= state >>> 17; state ^= state << 5; state >>>= 0; return state % n; };
const pick = a => a[rnd(a.length)];
const flip = () => rnd(2) === 1;

const states = ['done', 'processing', 'interrupted', '', 'DONE', 'Done ', 'stale', 'done\u0000x'.slice(0, 4), 'processing ', 'x'];
const results = [null, '{"a":1}', 'null', '', 'not json{', '123', '"s"', '[1,2'];
for (const s of states) for (const r of results) { tCase(s, r, true); if (r === null) tCase(s, r, false); }

const pool = ['a', 'Z', '0', '\u0001', '\u007f', '\u0080', 'é', '߿', 'ࠀ', '漢', '퟿', '', '￿', '\u{10000}', '\u{1F600}', '\u{10ffff}', ' ', '"', "'", '%'];
const word = n => { let s = ''; for (; n > 0; n--) s += pick(pool); return s; };
rCase('', '');
rCase('req-1', 'ab');
rCase('\u{1F600}', '\u{1F600}');
rCase('\u{1F600}'.repeat(1024), 'aé漢\u{1F600}'.repeat(16));
for (let i = 0; i < Number(randomCount) / 2; i++) rCase(word(rnd(8)), word(rnd(12)));

const NOW = 1_700_000_000_000;
const MAXB = 16 * 1024 * 1024;
const kinds = ['done', 'done', 'done', 'interrupted', 'processing'];
const atPool = now => [now - DAY - 1, now - DAY, now - DAY + 1, now - 1, now, now + 5, now - DAY - 5000, now - 1000, now - 20000];
const sizePool = [0, 1, 100, 4194304, 8388608, MAXB - 1, MAXB, MAXB + 1, 20_000_000];
const curOf = specs => pick([null, 0, 1, ...specs.map(r => r.at), ...specs.map(r => r.at + 1), ...specs.map(r => r.at - 1), NOW, NOW * 2]);
for (const now of [NOW, 5 * DAY, DAY, 0]) {
  eCase([], null, now);
  eCase([{state: 'done', at: now, size: 5}], 0, now);
  eCase([{state: 'done', at: now, size: MAXB + 1}], 0, now);
  eCase([{state: 'done', at: now, size: MAXB}], 0, now);
  eCase([{state: 'done', at: now, size: MAXB + 1}], now, now);
  eCase([{state: 'done', at: now, size: MAXB + 1}], now - 1, now);
  eCase([{state: 'done', at: now - DAY, size: MAXB + 1}], null, now);
  eCase([{state: 'done', at: now - DAY - 1, size: MAXB + 1}], null, now);
  eCase([{state: 'processing', at: now - DAY - 9, size: MAXB + 1}, {state: 'done', at: now - 3, size: 7}], 4, now);
  eCase([{state: 'processing', at: now, size: MAXB + 1}], null, now);
  eCase([{state: 'done', at: now - 2, size: 10}, {state: 'done', at: now - 2, size: MAXB}, {state: 'done', at: now - 1, size: 3}], null, now);
}
// exact byte totals: small rows plus a processing row that pads the total to the limit
for (const total of [MAXB - 1, MAXB, MAXB + 1, MAXB + 2]) for (const n of [1, 2, 3, 5]) {
  const specs = Array.from({length: n}, (_, i) => ({state: 'done', at: NOW - 100 + i, size: 1 + rnd(3)}));
  specs.push({state: 'processing', at: NOW - 200, size: total - specs.reduce((a, r) => a + r.size, 0)});
  eCase(specs, curOf(specs), NOW);
}
// count limit: 10000 rows keep, 10001 and more evict (plus processing-heavy tables that run the list out)
const many = (n, doneN) => Array.from({length: n}, (_, i) => ({state: i < doneN ? 'done' : 'processing', at: NOW - 20000 + i, size: 1 + (i % 5)}));
eCase(many(10000, 10000), null, NOW);
eCase(many(10001, 10001), null, NOW);
eCase(many(10003, 10003), 5, NOW);
eCase(many(10005, 1), 0, NOW);
eCase(many(10001, 0), null, NOW);
eCase(many(10002, 3), NOW, NOW);
eCase(many(10001, 10001).map((r, i) => (i < 4 ? {...r, size: MAXB} : r)), null, NOW);
for (let i = 0; i < Number(randomCount) / 2; i++) {
  const now = pick([NOW, NOW, 5 * DAY, 9_007_199_254_000_000]);
  const specs = Array.from({length: rnd(10)}, () => ({state: pick(kinds), at: pick(atPool(now)) + (rnd(3) === 0 ? rnd(3000) : 0), size: pick(sizePool)}));
  eCase(specs, curOf(specs), now);
}

const dtexts = ['', '0', '00', '007', '123', '1700000000000', '9007199254740991', '9007199254740992', '9007199254740993', '99999999999999999999',
  '-5', '-0', '+5', ' 12', '12 ', ' 12 ', '1e3', '0x10', '0b11', '1.5', '.5', '5.', 'abc', 'Infinity', '-Infinity', 'NaN', '١٢', '12a', '1_000', '\t7',
  '0000000000000000000012', '4294967296', '2147483648'];
for (const t of dtexts) dCase(t);
for (let i = 0; i < 120; i++) dCase(Array.from({length: 1 + rnd(17)}, () => '0123456789'[rnd(10)]).join(''));

writeFileSync(wirePath, rows.join('\n') + '\n');
console.log('oracle cases ' + rows.length + ': ' + Object.entries(counts).map(([k, v]) => k + ' ' + v).join(', ') + '; KD projections ' + kd +
  ' (texts the real Number() reads as a nonzero finite value that dropped_value leaves to the host)');
