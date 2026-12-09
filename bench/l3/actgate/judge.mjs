import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';

// Runs the exact Lair lines (src/backend/app-actions.ts: STRIPPED_ARGS, INSTRUCTING, DETAIL_VALUE_MAX, SECRET_KEY, clip,
// isRecord, APP_FILLED, describeArgs, branchStartsRun and the class methods childRelation, paramProblem, instructInfo,
// chainCountOf and the chain step of claim; src/shared/app-action-wire.ts APP_ACTION_CHAIN_LIMIT; assembled and
// sha256-checked by run.py) with host stubs (wire, wireLocal, tx, argLabelKey, localExpiryText, maskSecrets, joinCardLines,
// remoteComputerOf, describeReceived, dupMaterial, autoApproves, host.session / consented / closed, askExtend,
// waitOrAbort) and prints one answer line per case. Every case is answered by the known-difference (KD) spec: the same
// lines with `clip` cutting at a whole character (JS keeps a lone surrogate when the cut splits an astral pair; the port
// drops that char). `--count` prints how many cases JS and the spec disagree. `--filled` prints APP_FILLED as JSON.
const [source, data, mode] = process.argv.slice(2);
const hex = text => Buffer.from(text, 'utf8').toString('hex') || '-';

let c = {};
globalThis.wire = (key, params) => ({ key, ...(params ? { params } : {}) });
globalThis.wireLocal = detail => detail.key;
globalThis.tx = (language, ko, en) => language === 'ko' ? ko : en;
globalThis.argLabelKey = key => c.labels?.[key] ?? undefined;
globalThis.localExpiryText = value => c.expiry?.[value] ?? undefined;
globalThis.maskSecrets = value => value;
globalThis.joinCardLines = lines => lines;
globalThis.remoteComputerOf = () => c.remote ? 'pc' : undefined;
globalThis.describeReceived = value => typeof value;
globalThis.dupMaterial = () => undefined;
globalThis.autoApproves = () => c.auto;

const javascript = stripTypeScriptTypes(readFileSync(source, 'utf8'), { mode: 'strip' });
const specJavascript = javascript.split('\n').map(line => line.startsWith('const clip = ')
  ? 'const clip = (value, max) => { if (value.length <= max) return value; const cap = Math.max(0, max - 1); let out = ""; let units = 0; for (const ch of value) { if (units + ch.length > cap) break; out += ch; units += ch.length; } return out + "…"; };'
  : line).join('\n');
if (specJavascript === javascript) throw new Error('KD swap of the clip line did not match');
const load = async code => import('data:text/javascript;base64,' + Buffer.from(code).toString('base64'));
const api = await load(javascript);
const specApi = await load(specJavascript);

if (mode === '--filled') {
  console.log(JSON.stringify(Object.fromEntries(Object.entries(api.APP_FILLED).map(([name, set]) => [name, [...set]]))));
  process.exit(0);
}

const WIRE = 'wireWork.appAction.';
function withUndefined(record, undef) {
  const out = { ...record };
  for (const key of undef ?? []) out[key] = undefined;
  return out;
}

async function run(a) {
  switch (c.op) {
    case 'P': {
      const entry = { name: c.name, params: c.params };
      const found = new a.Oracle().paramProblem(entry, withUndefined(c.args, c.undef), c.lang);
      if (!found) return '~';
      const values = found.i18n.params?.values ?? '';
      return `${hex(found.field)}|${hex(found.expected)}|${hex(found.message)}|${found.i18n.key.slice(WIRE.length)}|${hex(values)}`;
    }
    case 'R': {
      const oracle = new a.Oracle();
      oracle.host = { session: id => id in c.sessions ? { parent: c.sessions[id] === null ? undefined : { sessionId: c.sessions[id] } } : undefined };
      const args = withUndefined(c.args, c.undef);
      const deny = oracle.childRelation({ id: c.self }, { name: c.name }, args);
      return `${deny ? deny.key.slice(WIRE.length) : '~'}|${args.parentBy === 'ai' ? 1 : 0}`;
    }
    case 'I': {
      const oracle = new a.Oracle();
      oracle.host = { session: id => id in c.sessions ? { id, title: '', ...c.sessions[id] } : undefined };
      const session = { id: c.self, title: '', ...c.selfFlags };
      const turn = { id: 't', sentFrom: c.origin ? { via: c.origin, chainId: 'c', chainCount: 1, root: {} } : undefined };
      const info = oracle.instructInfo(session, turn, { name: c.name }, withUndefined(c.args, c.undef), 'en');
      if (!info) return 'skip';
      if ('refuse' in info) return info.refuse.display.detailI18n.key.slice(WIRE.length);
      return info.from.via === 'ai' ? 'send-ai' : 'send-turn';
    }
    case 'C': {
      const oracle = new a.Oracle();
      const asks = [];
      if (c.stored !== null) oracle.chains.set('c', c.stored);
      if (c.limit !== null) oracle.limits.set('c', c.limit);
      oracle.askExtend = (session, turn, signal, target, from, chainId, count, limit) => {
        asks.push(`ask:${count}:${limit}`);
        oracle.chains.delete('c');
        oracle.limits.delete('c');
        if (c.stored2 !== null) oracle.chains.set('c', c.stored2);
        if (c.limit2 !== null) oracle.limits.set('c', c.limit2);
        return Promise.resolve(c.accepted);
      };
      oracle.host = { consented: () => false, closed: () => c.closed };
      const from = c.fromAi ? { via: 'ai', chainId: 'c', chainCount: c.fromCount, root: {} } : { via: 'user' };
      const info = { chainId: 'c', from, ...(c.hasTarget ? { target: { id: 'x' } } : {}) };
      const result = await oracle.chainStep({ id: 's' }, { id: 't' }, info, {}, 'en', undefined, undefined);
      const end = 'refuse' in result ? `refuse:${result.refuse.display.detailI18n.params.limit}` : `go:${result.go}`;
      return [...asks, end].join('|');
    }
    case 'D': {
      const titles = id => c.titles[id] ?? undefined;
      const lines = a.describeArgs(withUndefined(c.args, c.undef), c.self, titles, new Set(c.skip));
      if (!lines) return '~';
      return lines.map(line => {
        if (line[1] !== ': ') throw new Error('separator');
        const label = typeof line[0] === 'string' ? hex(line[0]) : `k:${line[0].key}`;
        const parts = line.slice(2).map(part => typeof part === 'string' ? hex(part)
          : part.key === 'wireWork.appActionCard.thisChat' ? '@' : (() => { throw new Error('part'); })());
        return `${label}=${parts.join(',')}`;
      }).join(';');
    }
    default: throw new Error('op ' + c.op);
  }
}

const cases = JSON.parse(readFileSync(data, 'utf8'));
const lines = [];
let differ = 0;
for (const one of cases) {
  c = one;
  const answer = await run(specApi);
  c = one;
  const js = await run(api);
  if (js !== answer) differ += 1;
  lines.push(answer);
}
console.log(lines.join('\n'));
if (mode === '--count') console.error(`kd-differ ${differ}`);
