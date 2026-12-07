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

const lines = pin['src/renderer/migrate-checkup.ts'];
const range = key => lines[key].join('\n');
// The pinned Lair lines run in a fresh context per case; the i18n function, the labels and the DOM helpers they
// close over are faked here. `t` returns the key (with its parameters) so the result names the words, not their text.
const make = runInNewContext(stripTypeScriptTypes(`(function (lockedFlag, labels, captured) {
  const locked = () => lockedFlag;
  const t = (key, params) => params
    ? key + '{' + Object.entries(params).map(([k, v]) => k + '=' + v).join(';') + '}'
    : key;
  const ENGINE_LABELS = labels;
  const MCP_SOURCE_TOOLS = new Proxy({}, { get: () => 'Tool' });
  const attEl = (x) => { captured.push(x); return { dataset: {} }; };
  const tag = (text) => text;
  const button = (text) => ({ text, addEventListener() {} });
  const toggleImport = () => {};
  ${range('102:102')}
  ${range('112:129')}
  ${range('303:303')}
  ${range('306:313')}
  ${range('316:318')}
  ${range('366:376')}
  ${range('378:385')}
  ${range('387:387')}
  ${range('389:393')}
  ${range('396:400')}
  ${range('402:420')}
  ${range('320:356')}
  return { joinText, fileDesc, engineFirst, fileFirst, mcpOtherRow, extKindText, extNames, extDesc };
})`));

const bool = value => String(Number(value));

function judge({ op, args }) {
  const captured = [];
  const labels = Object.fromEntries(Array.from({ length: 17 }, (_, i) => [`e${i}`, `L${i}`]));
  const oracle = make(false, labels, captured);
  switch (op) {
    case 'J': return oracle.joinText(...args[0]);
    case 'D': {
      const [problem, verdict, scope, inFolder, above, link, engines] = args;
      const file = { problem: problem ?? undefined, verdict, scope, inFolder: inFolder || undefined, above: above || undefined,
        link: link || undefined, engines: engines.map((e, i) => ({ engine: `e${i}`, state: e.state })) };
      const extras = engines.flatMap((e, i) => e.extra ? [`e${i}`] : []);
      return oracle.fileDesc(file, extras);
    }
    case 'E': return bool(oracle.engineFirst(args[0])({ source: { kind: args[1] } }));
    case 'F': return bool(oracle.fileFirst(args[0], args[1])({ source: { kind: args[2], path: args[3] } }));
    case 'M': {
      const [problem, sourceKind, count, imported, namesLen, locked] = args;
      const lockedOracle = make(locked, labels, captured);
      const entry = { rowId: 'r', rowEls: new Map() };
      const line = { key: 'k', sourceKind, path: '/p', display: 'd', count, imported, problem: problem ?? undefined,
        names: { length: namesLen, join: () => '' } };
      lockedOracle.mcpOtherRow(entry, line);
      assert.equal(captured.length, 1);
      const x = captured[0];
      const kind = x.kind.startsWith('migrate.check.mcpOther.kind') ? 'count' + x.kind.slice(x.kind.indexOf('{')) : 'mcp';
      const more = /namesMore\{n=(\d+)\}/.exec(x.names)?.[1] ?? '-';
      const desc = x.desc.split(' ').filter(Boolean).map(part => part.replace(/\{tool=Tool\}/, '')).join('+') || '-';
      return `kind=${kind} more=${more} desc=${desc} tag=${x.tag.split('.').pop()} btn=${x.button ? 1 : 0}`;
    }
    case 'K': {
      const [kind, problem, countMore, count] = args;
      return oracle.extKindText({ kind, problem: problem ?? undefined, countMore: countMore || undefined, count });
    }
    case 'N': {
      const [kind, count, names] = args;
      return oracle.extNames({ kind, count, names });
    }
    case 'X': {
      const [kind, scope, problem, verdict, extra, register, engines] = args;
      const line = { kind, scope, problem: problem ?? undefined, verdict,
        engines: engines.map((e, i) => ({ engine: `e${i}`, state: e.state, why: e.why ?? undefined })) };
      return oracle.extDesc(line, extra, register);
    }
    default: throw new Error(op);
  }
}

const hex = text => 'x' + Buffer.from(text, 'utf8').toString('hex');
for (const item of JSON.parse(readFileSync(casesPath, 'utf8'))) {
  const result = judge(item);
  console.log(item.op === 'J' || item.op === 'N' ? hex(result) : result);
}
