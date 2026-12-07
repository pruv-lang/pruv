import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { runInNewContext } from 'node:vm';

const [pinPath, copy, casesPath] = process.argv.slice(2);
const pin = JSON.parse(readFileSync(pinPath, 'utf8'));
for (const [path, ranges] of Object.entries(pin)) {
  const actual = readFileSync(copy + '/' + path, 'utf8').split(/\r?\n/);
  for (const [range, lines] of Object.entries(ranges)) {
    const [first, last] = range.split(':').map(Number);
    assert.equal(lines.length, last - first + 1);
    lines.forEach((line, offset) =>
      assert.equal(actual[first + offset - 1], line, `${path}:${first + offset}`));
  }
}

const view = pin['src/renderer/migrate-view.ts'];
const range = key => view[key].join('\n');
// Pinned Lair lines run in a fresh context per case; the scan fields they close over are supplied here.
const make = runInNewContext(stripTypeScriptTypes(`(function () {
  ${range('38:38')}
  ${range('40:40')}
  ${range('42:42')}
  ${range('44:44')}
  const delays = [];
  const schedule = (delay) => { delays.push(delay); };
  const installed = new Map();
  const rowsById = new Map();
  const stamps = new Map();
  const groups = new Map();
  const groupCache = new Map();
  let items = [];
  let others = [];
  let orderDirty = true;
  let phase = 'idle';
  let scanState = null;
  let pendingMore = false;
  ${range('164:170')}
  ${range('342:347')}
  ${range('350:380')}
  ${range('391:391')}
  ${range('396:402')}
  ${range('549:554')}
  return {
    delays,
    follow,
    installed,
    rowsById,
    stamps,
    rebuildOrder,
    totalOf,
    selectable,
    statusKind: (p, s, more, size) => {
      phase = p; scanState = s; pendingMore = more; rowsById.clear();
      for (let i = 0; i < size; i++) rowsById.set(String(i), {});
      return statusKind();
    },
    result: () => ({ items, others, groups }),
  };
})`));

const FOLLOW = new Map([[undefined, 'Stop'], [50, 'FullPage'], [500, 'Running'], [5000, 'Paused'], [60000, 'Idle']]);
const name = text => text === null ? 'Normal' : text[0].toUpperCase() + text.slice(1);

function fill(oracle, rows, text) {
  for (const row of rows) {
    const record = { id: text(row.id), other: row.other ?? undefined, repo: row.repo && { ...row.repo, key: text(row.repo.key) } };
    oracle.rowsById.set(record.id, record);
    if (row.ts !== null) oracle.stamps.set(record.id, row.ts);
  }
}

function order(rows, text) {
  const oracle = make();
  fill(oracle, rows, text);
  oracle.rebuildOrder();
  const { items, others, groups } = oracle.result();
  const index = new Map(rows.map((row, i) => [text(row.id), i]));
  const parts = items.map(item => item.row
    ? `r${index.get(item.row.id)}`
    : `g${index.get(item.group.children[0].id)}[${item.group.children.map(c => index.get(c.id)).join(' ')}]`);
  assert.equal(groups.size, items.filter(item => item.group).length);
  return [...parts, '|', ...others.map(row => `o${index.get(row.id)}`)].join(',');
}

// The pinned compare is on UTF-16 code units; the specification orders by code point (UTF-8 byte order).
// Re-encoding each distinct code point as one unit keeps the order, and "g" and ":" stay themselves so the
// pinned `g:${key}` group id still reads as "g:" followed by the re-encoded key.
function specText(rows) {
  const points = new Set([...'g:']);
  for (const row of rows) for (const text of [row.id, row.repo?.key ?? '']) for (const c of text) points.add(c);
  const ranked = [...points].sort((a, b) => a.codePointAt(0) - b.codePointAt(0));
  const next = { low: 1, mid: 0x3B, high: 0x68 };
  const rank = new Map();
  for (const c of ranked) {
    const cp = c.codePointAt(0);
    if (c === 'g' || c === ':') { rank.set(c, c); continue; }
    const band = cp < 0x3A ? 'low' : cp < 0x67 ? 'mid' : 'high';
    rank.set(c, String.fromCharCode(next[band]++));
  }
  assert.ok(next.low <= 0x3A && next.mid <= 0x67 && next.high < 0xD800);
  return text => [...text].map(c => rank.get(c)).join('');
}

function judge({ op, args }) {
  switch (op) {
    case 'F': {
      const oracle = make();
      oracle.follow(args[0], args[1]);
      assert.ok(oracle.delays.length <= 1);
      return FOLLOW.get(oracle.delays[0]);
    }
    case 'K': {
      const [phase, state, more, size] = args;
      return make().statusKind(phase, state, more, size);
    }
    case 'L': {
      const [other, lair, engines] = args;
      const oracle = make();
      engines.forEach((engine, i) => { if (engine.installed !== null) oracle.installed.set(`e${i}`, engine.installed); });
      const row = { other: other ?? undefined, lairCount: lair, engines: engines.map((e, i) => ({ engine: `e${i}`, count: e.count })) };
      return String(Number(oracle.selectable(row)));
    }
    case 'T': return String(make().totalOf({ engines: args[0].map(count => ({ count })) }));
    case 'O': {
      const rows = args[0];
      return [order(rows, text => text), order(rows, specText(rows))].join('\t');
    }
    default: throw new Error(op);
  }
}

for (const item of JSON.parse(readFileSync(casesPath, 'utf8'))) console.log(judge(item));
