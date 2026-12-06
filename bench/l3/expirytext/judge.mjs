import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { createContext, SourceTextModule } from 'node:vm';

const [pinPath, sourcePath, casePath] = process.argv.slice(2);
const pins = JSON.parse(readFileSync(pinPath, 'utf8'));
const source = readFileSync(sourcePath, 'utf8').split(/\r?\n/);
const range = (first, last = first) => {
  const pin = Object.entries(pins).find(([key]) => {
    const [a, b] = key.split(':').map(Number);
    return a <= first && last <= b;
  });
  if (!pin) throw new Error('Unpinned range ' + first + '-' + last);
  return source.slice(first - 1, last).join('\n');
};
for (const [key, lines] of Object.entries(pins)) {
  const [first, last] = key.split(':').map(Number);
  if (lines.length !== last - first + 1) throw new Error('Wrong pin length ' + key);
  lines.forEach((line, index) => {
    if (source[first + index - 1] !== line) throw new Error('Pin differs at line ' + (first + index));
  });
}
if (Intl.DateTimeFormat().resolvedOptions().timeZone !== 'UTC') throw new Error('TZ=UTC required');

const module = new SourceTextModule(stripTypeScriptTypes(`
  const startText = (key, args) => {
    switch (key) {
      case 'start.expiry.ended': return 'Ended';
      case 'start.expiry.left.min': return 'Minutes(' + args.n + ')';
      case 'start.expiry.left.hour': return 'Hours(' + args.n + ')';
      case 'start.expiry.until.today': return 'Today';
      case 'start.expiry.until.tomorrow': return 'Tomorrow';
      case 'start.expiry.until.date': return 'Date';
      default: throw new Error(key);
    }
  };
  const clockText = () => '';
  const fullText = () => '';
  const uiLocale = () => 'en-US';
  const nowMs = () => { throw new Error('Pass now explicitly'); };
  ${range(15, 18)}
  ${range(69, 71)}
  ${range(74, 97)}
  ${range(196, 210)}
  ${range(298, 301)}
  ${range(353)}
  ${range(355)}
  ${range(409, 416)}
  function parseFields(state) {
    ${range(86, 89)}
    return [year, month, day, hour, minute];
  }
  export {due, isDue, nextTextChange, parseFields};
  export const constants = [MARGIN_MS, MINUTE, RESYNC_MS];
`), {context: createContext()});
await module.link(() => { throw new Error('Unexpected import'); });
await module.evaluate();
const oracle = module.namespace;

const bool = Number;
const keys = ['keep', 'unset', 'none', 'hour', 'today', 'tomorrow', 'week', 'custom'];
const encode = value => Buffer.from(value, 'utf8').toString('hex');
const midnight = (ms, plus = 0) => {
  const date = new Date(ms);
  return +new Date(date.getFullYear(), date.getMonth(), date.getDate() + plus);
};
const resolved = result => result === undefined ? 'Keep' : result === null ? 'Clear'
  : result === 'invalid' ? 'Invalid' : 'At(' + Number(result) + ')';

function judge({op, args}) {
  const [a, b, c, d, e] = args;
  switch (op) {
    case 'L': return [oracle.constants.join(' '), []];
    case 'E':
    case 'F':
    case 'T': {
      const flags = [undefined, false, true, null, 1];
      const expires = [undefined, null, '', 'invalid', '2026-01-01T00:00:00.000Z'];
      const item = { expired: flags[a], expiresAt: expires[b] };
      const expired = bool(item.expired === true);
      if (op === 'E') return [bool(oracle.isExpired(item)), [expired]];
      return [bool(oracle.isTimed(item)), [expired, item.expiresAt == null ? '-' : encode(item.expiresAt)]];
    }
    case 'B':
      return [oracle.expiryText({expired: a, expiresAt: new Date(b).toISOString()}, new Date(c)),
        [bool(a), b, c, Math.round((midnight(b) - midnight(c)) / 86400000)]];
    case 'N': return [oracle.nextTextChange(a, b), [a, b, midnight(b, 1)]];
    case 'D': return [oracle.due(a, b), args];
    case 'I': return [bool(oracle.isDue(a, b, c)), args];
    case 'P': {
      const fields = oracle.parseFields({date: a, time: b});
      return [fields === 'invalid' ? 'Invalid' : fields.join(' '), [encode(a), encode(b)]];
    }
    case 'R': {
      const state = {key: keys[a], pickedAt: b, date: d, time: e};
      const base = midnight(b ?? c);
      // Use the pinned parser and round trip via a probe with an earlier now,
      // so the host validity fact is independent of the tested future check.
      const custom = oracle.resolveExpiry({...state, key: 'custom'}, new Date(-8640000000000000));
      return [resolved(oracle.resolveExpiry(state, new Date(c))),
        [a, b ?? '-', c, base + 86340000, base + 172740000,
          custom === 'invalid' ? 0 : Number(custom), bool(custom !== 'invalid')]];
    }
    default: throw new Error(op);
  }
}
for (const item of JSON.parse(readFileSync(casePath, 'utf8'))) {
  const [expected, inputs] = judge(item);
  console.log(JSON.stringify([String(expected), [item.op, ...inputs].join('\t')]));
}
