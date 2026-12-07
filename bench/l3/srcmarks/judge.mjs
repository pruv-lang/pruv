import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';
import { runInNewContext } from 'node:vm';

const [pinPath, copy, casesPath] = process.argv.slice(2);
const pin = JSON.parse(readFileSync(pinPath, 'utf8'));
for (const [path, ranges] of Object.entries(pin)) {
  const actual = readFileSync(join(copy, path), 'utf8').split(/\r?\n/);
  for (const [range, lines] of Object.entries(ranges)) {
    const [first, last] = range.split(':').map(Number);
    assert.equal(lines.length, last - first + 1);
    lines.forEach((line, offset) =>
      assert.equal(actual[first + offset - 1], line, `${path}:${first + offset}`));
  }
}

// The pinned TS lines (types, the tables, setSource ... watchTabs) run as they are. Only the two imports are
// replaced: a fake tab bridge that records its subscription, and a scheduleRender that records the repaint.
const lines = pin['src/renderer/composer-sources.ts']['9:130'].join('\n').replace(/^export /gm, '');
const host = { handler: null, watching: false, repaint: false };
const bridge = {
  onTab(callback) {
    host.handler = callback;
    host.watching = true;
    return () => { host.handler = null; host.watching = false; };
  },
};
const KINDS = ['tab', 'selection', 'pick'];
const SEP = '\u001f';

// Every case runs on a freshly built module (empty tables, nothing subscribed).
function fresh() {
  return runInNewContext(stripTypeScriptTypes(`
  (() => {
    ${lines}
    return { setSource, dropSource, pruneSources, pruneClosedSessions, sourceKey, tables: () => tables };
  })()
`), { tabAttachBridge: () => bridge, scheduleRender: () => { host.repaint = true; }, Map, Set, Array });
}

function judge(ops) {
  host.handler = null;
  host.watching = false;
  const m = fresh();
  const out = [];
  const pairs = [];
  const sessions = [];
  const seen = new Set();
  const note = (session, attachment) => {
    const k = session + SEP + attachment;
    if (!seen.has(k)) { seen.add(k); pairs.push([session, attachment]); }
  };
  for (const op of ops) {
    host.repaint = false;
    const [code, ...a] = op;
    switch (code) {
      case 'S':
        note(a[0], a[1]);
        if (!sessions.includes(a[0])) sessions.push(a[0]);
        m.setSource(a[0], a[1], { kind: KINDS[a[2]], tabId: a[3], url: a[4], title: a[5] });
        break;
      case 'D': note(a[0], a[1]); m.dropSource(a[0], a[1]); break;
      case 'P': m.pruneSources(a[0], a.slice(1)); break;
      case 'C': { const live = new Set(a); m.pruneClosedSessions(id => live.has(id)); break; }
      case 'T': {
        if (host.handler) host.handler(a[1] === 1 ? { id: a[0], closed: true } : { id: a[0], url: a[2], title: a[3] });
        out.push('T' + (host.repaint ? 1 : 0));
        break;
      }
      case 'K': note(a[0], a[1]); out.push('K' + m.sourceKey(a[0], a[1])); break;
      default: throw new Error(code);
    }
    out.push('H' + (host.watching ? 1 : 0));
  }
  // Final dump: attachment order per session, every key, the row count.
  const tables = m.tables();
  let rows = 0;
  for (const s of sessions) out.push('O' + [...(tables.get(s)?.keys() ?? [])].join(','));
  for (const [s, at] of pairs) {
    const key = m.sourceKey(s, at);
    if (key) rows++;
    out.push('K' + key);
  }
  out.push('N' + rows);
  // The host unwatches exactly when no row is left.
  assert.equal(host.watching, rows > 0);
  return { out: out.join(SEP) };
}

for (const ops of JSON.parse(readFileSync(casesPath, 'utf8'))) console.log(JSON.stringify(judge(ops)));
