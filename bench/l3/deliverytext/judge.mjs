
import { writeFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';

const [source, output, seed, count] = process.argv.slice(2);
const { deliveryBlock, deliveryText, selectionFields, retryDirectFields, retryTask, directSameKey } =
  await import(pathToFileURL(source).href);

const rows = [];
const hex = value => Buffer.from(value).toString('hex');
const str = value => value ?? '';
const bit = value => Number(Boolean(value));
const put = (input, expected, kd = '-') => rows.push(input.join('|') + '\t' + expected + '\t' + kd);
let state = Number(seed) >>> 0;
function pick(xs) {
  state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
  return xs[(state >>> 8) % xs.length];
}

const modes = ['command', 'research', 'write', 'check', 'generate', undefined];
const statuses = ['completed', 'stopped', 'interrupted', 'unknown', 'failed', 'timeout', 'running'];
const sample = ['', 'é𐀀', '</delivery-other', 'x\n</delivery>', ' \uFEFF\u2028 ', '\u0085\u200b', 'x\r\n'];
const cut = (n, ending = '𐀀') => 'x'.repeat(n) + ending;

function delivery(item, task, result, turn, activity, cutLong, report, steer, tail) {
  const block = deliveryBlock(item, task, result, turn, 'en', activity, cutLong, report);
  const original = deliveryText([block, tail], steer, 'en');
  // Spec KD-1 drops a whole supplementary scalar when slice would leave its high surrogate.
  const adapted = original.replace(/[\uD800-\uDBFF](?![\uDC00-\uDFFF])/gu, '');
  put(['D', modes.indexOf(item.mode) + 1, statuses.indexOf(item.status) + 1, turn,
    bit(item.origin === 'direct' && item.direct) + 2 * bit(item.outputTruncated) + 4 * bit(cutLong)
      + 8 * bit(item.resultTruncated) + 16 * bit(steer),
    ...[item.id, item.direct?.requestId, item.command, item.exitCode?.toString(), item.timeoutMinutes?.toString(),
      item.outputFile, item.outputFileError, item.error, item.unknownReason, item.partialResult, task, result,
      activity, report, 'Engine ' + item.model, tail].map(x => hex(str(x))),
    ...(item.toolFailures ?? []).flatMap(f => [f.tool, f.stage, f.kind, f.message].map(hex))],
    hex(adapted), adapted === original ? '-' : 'KD-1');
}

const failure = message => ({tool: 'tool', stage: 'stage', kind: 'kind', message});
const defaults = {id: '123456789', mode: 'research', status: 'completed', engine: 'test', model: 'M',
  timeoutMinutes: 15};
for (const status of statuses) for (const flags of [0, 1, 2, 3, 4, 7, 8, 15]) {
  delivery({...defaults, status, mode: 'command', exitCode: flags & 8 ? 0 : null,
    outputFile: flags & 1 ? '/file' : '', outputFileError: flags & 2 ? 'oops' : '',
    error: flags & 4 ? 'err' : '', command: cut(499), outputTruncated: flags & 4},
    '', flags & 1 ? '</delivery' : '', flags - 2, '', false, '', true, '');
}
for (const result of ['x'.repeat(8000), 'x'.repeat(8001), cut(5999, '𐀀' + 'x'.repeat(2010)),
                      cut(6000, '𐀀' + 'x'.repeat(2010))]) {
  for (const mode of modes) for (const cutLong of [false, true]) {
    delivery({...defaults, mode, id: cut(7), command: cut(500), resultTruncated: true,
      toolFailures: Array.from({length: 6}, () => failure(cut(99)))},
      cut(199) + '\nsecond', result, 0, '', cutLong, '', false, '<b/>');
  }
}
for (const status of statuses) for (const partialResult of sample) {
  delivery({...defaults, status, partialResult, id: '</delivery', model: '</delivery', origin: 'direct',
    direct: {requestId: '</delivery'}, toolFailures: [failure('</delivery')]},
    '</delivery\nsecond', '</delivery', 1, '', false, '</delivery', true, '');
}
for (const [text, tag] of [['a</b</b', 'b'], ['</</<', ''], ['</𐀀</𐀀x', '𐀀'], ['x', 'x'], ['', '']]) {
  put(['E', hex(text), hex(tag)], hex(text.replaceAll('</' + tag, '<\\/' + tag)));
}
for (const limit of [8, 100, 200, 500, 5999, 6000, 8000]) {
  for (const [padding, scalar] of [[limit - 1, '𐀀'], [limit - 2, '𐀀'], [limit, 'é'],
                                  [limit - 1, 'é'], [0, '']]) {
    const text = 'é'.repeat(padding) + scalar + '|한';
    let prefix = '';
    for (const char of text) {
      if (prefix.length + char.length > limit) break;
      prefix += char;
    }
    const sliced = text.slice(0, limit);
    put(['C', limit, hex(text)], text.length + ',' + hex(prefix), prefix === sliced ? '-' : 'KD-1');
  }
}
for (const blocks of [[], [''], ['a', '', 'b']]) for (const steer of [false, true]) {
  put(['A', bit(steer), ...blocks.map(hex)], hex(deliveryText(blocks, steer, 'en')));
}

const selectKeys = ['account', 'role', 'policySource', 'effort', 'speed', 'fallback', 'fallbackI18n',
  'resolved', 'origin', 'direct', 'requested'];
for (let mask = 0; mask < 256; mask++) {
  const bits = Array.from({length: 8}, (_, i) => (mask >> i) & 1);
  const [account, role, target, effort, speed, fallback, fallbackI18n, direct] = bits.map(x => x ? 'yes' : undefined);
  const selection = selectionFields({resolved: {by: target ? 'target' : 'app'}, effort, speed, fallback, fallbackI18n},
    account && {id: 'a'}, role, direct && {}, undefined);
  put(['S', ...bits], selectKeys.reduce((sum, key, i) => sum + (Object.hasOwn(selection, key) ? 1 << i : 0), 0));
}

const keys = ['mode', 'role', 'target', 'folder', 'timeoutMinutes'];
const presence = value => value == null ? 0 : value ? 2 : 1;
function retry(item) {
  const answer = retryDirectFields(item);
  const stored = [item.mode, item.role, undefined, item.directory, item.timeoutMinutes];
  const codes = [];
  const bits = ['model', 'effort', 'speed', 'account'];
  for (const [i, key] of keys.entries()) {
    const value = answer[key];
    let code = 0;
    if (Object.hasOwn(answer, key)) {
      // Distinct fixture values identify which record supplied this value, even for falsy fields.
      if (item.requested?.[key] != null && value === item.requested[key]) code = 1;
      else if (item.direct?.[key] != null && value === item.direct[key]) code = 2;
      else if (key === 'role') code = 4;
      else if (!item.requested && !item.direct && (key !== 'target' || item.resolved?.by === 'target')) code = 3;
      else code = 4;
    }
    codes.push(code);
    if (key === 'target' && code >= 3)
      codes.push(bits.reduce((mask, field, j) => mask + (Object.hasOwn(value, field) ? 1 << j : 0), 0));
  }
  put(['R', bit(item.requested), bit(item.direct), bit(item.mode === 'command'), bit(item.followupOf !== undefined),
    bit(item.direct?.mode), bit(item.resolved?.by === 'target'), bit(item.engine), ...bits.map(k => bit(item[k])),
    ...keys.flatMap((key, i) => [presence(item.requested?.[key]), presence(item.direct?.[key]), presence(stored[i])])], codes.join(','));
}
for (let mask = 0; mask < 128; mask++) {
  const b = i => Boolean(mask & (1 << i));
  retry({mode: b(0) ? 'command' : 'check', role: 'actual-role', engine: b(1) ? 'test' : '',
    directory: b(2) ? '/actual' : '', timeoutMinutes: 0, resolved: {by: b(3) ? 'target' : 'app'},
    followupOf: b(4) ? '' : undefined, requested: b(5) ? {} : undefined, direct: b(6) ? {} : undefined});
}
for (const task of ['', 'direct', undefined]) for (const read of ['', 'saved', undefined]) {
  let code;
  let calls = 0;
  try {
    retryTask({direct: {task}}, () => { calls++; return read; });
    code = calls ? 2 : 1;
  } catch (e) {
    if (e.message !== 'wireWork.retry.taskMissing') throw e;
    code = 0;
  }
  put(['T', bit(task), bit(read !== undefined)], code);
}

function same(a, b) {
  function fields(v) {
    const values = ['engine', 'model', 'effort', 'account', 'speed'].map(k => v.target?.[k]);
    values.push(v.role, v.mode, v.folder, v.timeoutMinutes, v.continue, v.continueOf);
    return [hex(typeof v.task === 'string' ? v.task : ''),
      values.reduce((mask, val, i) => mask + (val != null ? 1 << i : 0), 0),
      ...values.map(x => hex(x == null ? '' : String(x)))];
  }
  put(['Q', ...fields(a), ...fields(b)], bit(directSameKey(a) === directSameKey(b)));
}
for (const c of [...'\t\n\v\f\r \u00a0\u1680\u2000\u2001\u2002\u2003\u2004\u2005\u2006\u2007\u2008\u2009\u200a\u2028\u2029\u202f\u205f\u3000\uFEFF\u0085\u180e\u200b', '𐀀']) {
  same({task: c + '𐀀' + c}, {task: '𐀀'});
  same({task: c}, {task: false});
}
same({continue: '', continueOf: 'x'}, {continue: 'x'});
same({continue: null, continueOf: 'x'}, {continue: 'x'});
same({continue: ''}, {});
same({folder: ''}, {folder: null});
for (const key of ['engine', 'model', 'effort', 'account', 'speed']) {
  same({target: {[key]: 'a'}}, {target: {[key]: 'b'}});
  same({target: {[key]: ''}}, {target: {[key]: null}});
}
for (const key of ['role', 'mode', 'folder', 'continue']) {
  same({[key]: 'a'}, {[key]: 'b'});
  same({[key]: ''}, {});
}
same({timeoutMinutes: 0}, {timeoutMinutes: -0});
same({timeoutMinutes: 0}, {});
same({timeoutMinutes: 1}, {timeoutMinutes: 1.5});
for (let i = 0; i < Number(count); i++) {
  const item = {...defaults, mode: pick(modes), status: pick(statuses), command: pick(sample),
    partialResult: pick(sample), outputFile: pick(sample), outputFileError: pick(sample), error: pick(sample),
    unknownReason: pick(sample), exitCode: pick([null, 0, 1, -1]), resultTruncated: pick([false, true]),
    toolFailures: Array.from({length: pick([0, 1, 4, 5, 6, 7])}, () => failure(pick(sample)))};
  delivery(item, pick(sample), pick(sample), pick([-1, 0, 1, 99]), pick(sample), pick([false, true]), pick(sample), pick([false, true]), pick(sample));
  const options = [undefined, null, ''];
  const record = () => ({mode: pick([...options, 'check']), role: pick([...options, 'role']),
    target: pick([null, undefined, {engine: 'r'}]), folder: pick([...options, '/request']),
    timeoutMinutes: pick([undefined, null, 0, 1])});
  retry({...item, requested: pick([undefined, record()]), direct: pick([undefined, record()]),
    followupOf: pick([undefined, '']), resolved: {by: pick(['target', 'app'])}, directory: pick(sample),
    timeoutMinutes: 15, model: pick(sample), speed: pick(sample), effort: pick(sample),
    account: pick([undefined, {id: ''}, {id: 'account'}])});
  const a = {...record(), task: pick([...sample, false, null]), continue: pick(sample)};
  const b = pick([{...a}, {...a, task: pick(sample)}, {...a, ...record()}, {...a, continue: undefined, continueOf: a.continue}]);
  same(a, b);
}

writeFileSync(output, rows.join('\n') + '\n');
