import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';

const [directory, casesFile] = process.argv.slice(2);
const source = readFileSync(join(directory, 'src/backend/source-bundle.ts'), 'utf8');
const sessionRun = readFileSync(join(directory, 'src/shared/session-run.ts'), 'utf8');
assert.equal(createHash('sha256').update(source).digest('hex'),
  '84c017b52f5d757ae41faf48455c37f3aa4a949f6c522f7ddd822adbf51f9eec');
const lines = source.split('\n');
const exact = (first, last = first) => lines.slice(first - 1, last).join('\n');
const limits = sessionRun.split('\n')[129];
assert.equal(limits, 'export const ACTIVITY_DETAIL_LIMITS = { chars: 4000, items: 30, itemRaw: 500 } as const;');

function section(parameters, body, async = false) {
  const prelude = [
    limits.replace('export ', ''),
    exact(18, 35).replace('export class', 'class'),
    exact(37, 76),
    exact(82, 93),
  ].join('\n');
  if (Array.isArray(body)) body = body.join("\n");
  const implementation = (prelude + "\n" + body).replace("export function applySourceSummary", "function applySourceSummary");
  const wrapper = "(" + (async ? "async " : "") + "function(" + parameters.join(",") + "){\n" + implementation + "\n})";
  return (0, eval)(stripTypeScriptTypes(wrapper));
}

const wire = key => key;
const wireReason = reason => ({ reason: reason.message, reasonEn: reason.message });
const methods = section(['wire', 'wireReason'], [
  exact(96, 100),
  'return {fitDetailItems, applySourceSummary, keyedLines, splitLines, partialNote, summaryHeadKey, KEY,',
  'constants: [SOURCE_WAIT_MS, SOURCE_PREPARE_MS, PROJECT_SHARE_MAX, PROJECT_MAX_HITS, CHUNK_HEAD_CHARS, PROJECT_MIN_SCORE]};',
].join("\n"))(wire, wireReason);
const { fitDetailItems, applySourceSummary, splitLines, partialNote, summaryHeadKey, KEY, constants } = methods;
const fitted = (raw, keyed = true) => fitDetailItems([{ raw, text: keyed ? 'key' : undefined }])[0].raw;

const keepKeys = section(['wire', 'wireReason', 'texts', 'pairs'],
  'return ' + exact(42).match(/pairs\?\.length === texts\.length/)[0]);
const numbering = section(['wire', 'wireReason', 'prior', 'want'],
  exact(133, 145) + '\nreturn want.map(numberFor);');
const requestStatus = section(['wire', 'wireReason', 'reads'], [
  'const skipped = [], ready = []; const deps = {documents: {status: () => undefined}};',
  exact(175, 187), 'return {skipped, ready};',
].join('\n'));
const projectHealth = section(['wire', 'wireReason', 'liveSession', 'projectOn', 'session', 'deps', 'bounded'], [
  'const skipped = []; const PROJECT_CHUNK_LIMIT_REASON = "limit";',
  exact(192, 212), 'return {skipped, projectUse};',
].join('\n'), true);
const splitBudget = section(['wire', 'wireReason', 'base', 'reserve', 'projectUse'],
  exact(131) + '\n' + exact(213, 214) + '\nreturn [budget.chars, projectShare, requestBudget];');
const full = section(['wire', 'wireReason', 'requestSources', 'ready', 'requestBudget'], [
  exact(235, 236), exact(238) + ' return true; } return false;',
].join('\n'));
const frontFill = section(['wire', 'wireReason', 'requestSources', 'cap', 'deps', 'bounded'], [
  'const skipped = []; const original = [...requestSources];',
  exact(262, 276), 'return original.map(source => source.chunks.length);',
].join('\n'), true);
const trim = section(['wire', 'wireReason', 'ordered'], [
  'while (true) {', exact(349, 353), 'return -1; } break; } return -2;',
].join('\n'));
const projectGate = section(['wire', 'wireReason', 'projectOn', 'liveSession'], exact(193) + ' return true; } return false;');
const searchGate = section(['wire', 'wireReason', 'projectUse', 'projectShare', 'queryText'], exact(283) + ' return true; } return false;');
const fallbackGate = section(['wire', 'wireReason', 'requestSources', 'requestBudget'], exact(259) + ' return true; } return false;');
const summary = section(['wire', 'wireReason', 'ordered', 'requestSources', 'skipped', 'budget'], [
  'const evidence = {}; const text = {notEnoughRoom: "no room"};',
  exact(360, 379),
  'return {used, requestCount, projectCount, headKey, noteLines, detailItems};',
].join('\n'));

const requestCodes = new Map([
  [KEY.fileOpenFailed, 2], [KEY.stillReading, 3], [KEY.unsupported, 4],
  ['wireDocs.evidence.unreadableWith', 5], [KEY.noTextRead, 6],
]);
const projectCodes = new Map([
  [KEY.chunkLimit, 3], [KEY.timeout, 4], [KEY.originalMissing, 5],
  ['wireDocs.evidence.unreadableWith', 6], [KEY.notReadYet, 7], [KEY.rereadMissing, 8],
]);
const headCodes = [KEY.notAdded, 'wireDocs.summary.addedBoth', 'wireDocs.summary.addedRequest',
  'wireDocs.summary.addedProject', 'wireDocs.summary.addedChunks'];
const slots = (n, f) => Array.from({ length: n }, (_, i) => f(i));
const chunks = n => slots(n, () => ({}));
const sourceRecord = (count, origin, notes = []) => ({ name: 'source', origin, chunks: chunks(count), notes });
const shareExpression = exact(213).match(/Math.floor\(budget.chars \* PROJECT_SHARE\)/)[0];
const searchExpression = exact(261).match(/Math.floor\(requestBudget \* 0\.9\)/)[0];
const rates = section(['wire', 'wireReason', 'x'], [
  'const budget = {chars: x}, requestBudget = x;',
  'return [' + shareExpression + ',' + searchExpression + '];',
]);
// Keep the same extracted formulas in a single hot scan so the sweep does not allocate per budget.
const sweep = section(['wire', 'wireReason'], [
  'const check = x => {',
  'const budget = {chars: x}, requestBudget = x;',
  'if (' + shareExpression + ' !== Math.trunc(x / 5) ||',
  searchExpression + ' !== Math.trunc(x * 9 / 10)) throw new Error("budget mismatch: " + x);',
  '};',
  'for (let x = 0; x <= 5_000_000; ++x) check(x);',
  'for (const center of [16000, 80000, 2**31, 2**40])',
  'for (let delta = -50; delta <= 0; ++delta) check(center + delta);',
].join('\n'));
sweep(wire, wireReason);
console.error('Budget sweep passed (0..5,000,000 plus 204 large and boundary samples)');

async function judge(name, args) {
  const [a, b, c, d, e, f] = args;
  switch (name) {
    case "unit_cost":
      return a >= 128 && a < 192 ? 0 : String.fromCodePoint(a >= 240 ? 0x10000 : a).length;
    case "detail_cost":
      return a < 0 ? 0 : fitted("x".repeat(a)).length + Number(b !== 0);
    case "origin_match": return Number(a === b);
    case 'source_wait_ms': return constants[0];
    case 'source_prepare_ms': return constants[1];
    case 'project_share_max': return constants[2];
    case 'project_max_hits': return constants[3];
    case 'chunk_head_chars': return constants[4];
    case 'project_min_score_tenths': return constants[5] * 10;
    case 'keep_keys': return keepKeys(wire, wireReason, Array(a), b ? Array(c) : undefined);
    case 'keyed': return splitLines(a.map(v => ({ text: '', i18n: v ? 'key' : null }))).keyed;
    case 'partial_note': return Number(partialNote(a ? 'reason' : '').i18n !== KEY.partial);
    case 'summary_head': return headCodes.indexOf(c ? summaryHeadKey(a, b, c) : KEY.notAdded);
    case 'fit_detail': return fitDetailItems(a.map((n, i) => ({ raw: 'x'.repeat(n), text: b[i] ? 'key' : undefined }))).length;
    case 'u16_units': return a.length;
    case 'raw_cut': {
      const ts = fitted(a);
      const raw = Buffer.byteLength(ts);
      const last = ts.charCodeAt(ts.length - 1);
      if (!(last >= 0xd800 && last <= 0xdbff)) return raw;
      // KD-1. Code-point iteration is independent of the port's UTF-8 byte scan.
      let units = 0;
      let prefix = '';
      for (const scalar of a) {
        if (units + scalar.length > 500) break;
        prefix += scalar;
        units += scalar.length;
      }
      return { raw, spec: Buffer.byteLength(prefix), kd: 'KD-1' };
    }
    case 'first_line_end': {
      const target = {};
      applySourceSummary(target, { summary: a }, '');
      return Buffer.byteLength(target.title);
    }
    case 'summary_flags': {
      const target = { titleI18n: 'old', detailItemsI18n: [] };
      applySourceSummary(target, { summary: '', titleI18n: a ? 'key' : undefined, detailItems: chunks(b) }, '');
      return Number('titleI18n' in target) + 2 * Number(target.detailItemsI18n.length > 0);
    }
    case 'number_sources': {
      const prior = [{ evidence: {
        sources: a.map((key, i) => {
          const [origin, id, next, last] = key.split(":");
          return origin === "project"
            ? { origin, projectId: id, sourceId: next, version: last, n: b[i] }
            : { origin, attachmentId: id, version: next, n: b[i] };
        }),
        cited: c.slice(0, 1).map(s => ({ s })),
        unknown: c.slice(1).map(n => 'S' + n + '-1'),
      } }];
      return numbering(wire, wireReason, prior, d);
    }
    case 'request_status': {
      const state = ['queued', 'reading', 'unsupported', 'failed', 'ready', 'partial'][a];
      const status = { state, ref: d, sourceVersion: d, version: d, chunkCount: e };
      const { skipped, ready } = requestStatus(wire, wireReason, [{ file: {}, prior: c, entry: b ? { job: {}, status } : null }]);
      return skipped.length ? requestCodes.get(skipped[0].reasonI18n) : ready.length ? 0 : 1;
    }
    case 'projects_on': return projectGate(wire, wireReason, a, b ? { sourcesOff: c } : undefined);
    case 'project_health': {
      const health = ['ok', 'unread', 'needs-reread', 'changed', 'original-missing'][c];
      const deps = {
        projectOverLimit: () => new Set(a ? ['id'] : []),
        readProjectSources: () => [{ id: 'id', version: f, sourceVersion: f }],
        projectSourceCheck: async () => ({ health, failedSame: d, archived: e }),
        kickProjectRead: () => {},
      };
      const { skipped, projectUse } = await projectHealth(wire, wireReason, {}, true, {}, deps,
        async promise => b ? { value: await promise } : undefined);
      return skipped.length ? projectCodes.get(skipped[0].reasonI18n) : projectUse.length ? Number(projectUse[0].stale) : 2;
    }
    case 'split_budget': return splitBudget(wire, wireReason, { chars: a }, b, c ? [{}] : []);
    case 'search_budget': return rates(wire, wireReason, a)[1];
    case 'wants_full': return full(wire, wireReason, [{ heads: a.map(chars => ({ chars })) }], [{ prior: c }], b);
    case 'needs_front_fill': return fallbackGate(wire, wireReason, slots(a, i => ({ chunks: i ? [] : chunks(b) })), c);
    case 'front_fill': {
      let start = 0;
      const records = b.map(end => {
        const ref = a.slice(start, end).map(chars => ({ chars }));
        start = end;
        return { ref, chunks: [] };
      });
      return records.length ? frontFill(wire, wireReason, records, c,
        { documents: { chunks: async ref => ref } },
        async promise => { const value = await promise; return value.length ? { value } : undefined; }) : [];
    }
    case 'project_search': return searchGate(wire, wireReason, chunks(a), b, c ? ' x ' : '\u3000');
    case 'trim_step': {
      const records = a.map(count => sourceRecord(count, 'request'));
      const original = [...records];
      const action = trim(wire, wireReason, records);
      return action === -1 ? -1 : original.findIndex(record => record.mode === 'search') < 0
        ? -2 : original.findIndex(record => record.mode === 'search');
    }
    case 'total_chunks': {
      const records = a.map(count => sourceRecord(count, 'request'));
      return summary(wire, wireReason, records, records, [], { chars: 1 }).used ?? 0;
    }
    case 'count_origin': {
      const records = a.map(origin => sourceRecord(1, origin === b ? 'project' : 'request'));
      return summary(wire, wireReason, records, [], [], { chars: 1 }).projectCount ?? 0;
    }
    case 'summary_empty': {
      const records = slots(a, () => sourceRecord(0, 'request'));
      return Boolean(summary(wire, wireReason, records, records, chunks(b), { chars: 1 }).empty);
    }
    case 'note_take': {
      const records = a.map((count, i) => sourceRecord(1, 'request', slots(count, () => ({ text: i }))));
      const lines = summary(wire, wireReason, records, records, [], { chars: 1 }).noteLines ?? [];
      return a.map((_, i) => lines.filter(item => item.note.text === i).length);
    }
    case 'no_room': {
      const records = [sourceRecord(a, 'request')];
      const result = summary(wire, wireReason, records, records, [], { chars: b });
      return result.detailItems.some(item => item.text === KEY.notEnoughRoom);
    }
    default: throw new Error('unknown entry ' + name);
  }
}

for (const [name, args] of JSON.parse(readFileSync(casesFile, 'utf8'))) {
  const value = await judge(name, args);
  assert.notEqual(value, undefined, name);
  console.log(JSON.stringify(value));
}
