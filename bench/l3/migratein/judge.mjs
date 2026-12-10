// Lair dc75b4738: the judged lines are cut by number from the copy run.py hands over (run.py asserts every range hash).
import assert from 'node:assert/strict';
import { readFileSync, writeFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { isAbsolute, join } from 'node:path';
import { isDeepStrictEqual } from 'node:util';

const obj = x => x !== null && typeof x === 'object';
const str = x => typeof x === 'string';
const v = {
  object: fields => x => obj(x) && Object.entries(fields).every(([k, f]) => f(x[k])),
  array: f => x => Array.isArray(x) && Array.from(x).every(f),
  string: () => str, number: () => x => typeof x === 'number',
  boolean: () => x => typeof x === 'boolean', integer: () => Number.isInteger,
  minValue: n => x => x >= n, minLength: n => x => x.length >= n, maxLength: n => x => x.length <= n,
  pipe: (...fs) => x => fs.every(f => f(x)), union: fs => x => fs.some(f => f(x)),
  regex: re => x => re.test(x), literal: y => x => x === y, picklist: ys => x => ys.includes(x),
  custom: f => f, check: f => f, optional: f => x => x === undefined || f(x), is: (f, x) => f(x),
};

// accounts.ts is absent from the pin. See the sibling acctname port.
const validAccountId = x => str(x) && /^acc_[a-f\d]{16}$/.test(x);
function oracle(lair, ranges) {
  const source = ranges.flatMap(([path, first, last]) =>
    readFileSync(join(lair, path), 'utf8').split(/\r?\n/).slice(first - 1, last)).join('\n').replace(/^export /gm, '');
  return new Function('v', 'isAbsolute', 'validAccountId', stripTypeScriptTypes(source) +
    '\nreturn { MIGRATE_INPUTS, threadSchema, ruleKeySchema, archiveSourceIdSchema };')(v, isAbsolute, validAccountId);
}

// Wire tokens, one per raw request field (harness.rs reads them).
const text = x => x === undefined ? 'a' : x === null ? 'n' : str(x) ? 't' + Buffer.from(x).toString('hex') : 'o';
const num = x => x === undefined ? 'a' : Number.isInteger(x) ? 'i' + BigInt(Math.max(-(2 ** 52), Math.min(2 ** 52, x))) : 'o';
const flag = x => x === undefined ? 'a' : x === true ? 't' : x === false ? 'f' : 'o';
const shape = x => x === undefined ? 'a' : Array.isArray(x) ? 'y' : 'x';
const arr = x => Array.isArray(x) ? Array.from(x) : [];
const list = (x, f) => [arr(x).length, ...arr(x).flatMap(f)];
const optionalList = (x, f) => x === undefined ? ['a'] : Array.isArray(x) ? ['L', ...list(x, f)] : ['o'];
const path = p => [text(p), +(str(p) && isAbsolute(p))];
const item = i => [text(i?.key), text(i?.scope), text(i?.projectId), text(i?.text), flag(i?.confirmSensitive)];
const row = x => [text(x?.rowId), ...optionalList(x?.threads, t => [text(t?.source), text(t?.thread)])];
const select = (x, keys) => Object.fromEntries(keys.map(k => [k, x[k]]));
const camel = s => s.replace(/_(\w)/g, (_, c) => c.toUpperCase());

// kind -> [wire fields, required result fields]
function fields(op, r) {
  const ids = [text(r.id), text(r.rowId)];
  switch (op) {
    case 'scan-start': case 'archive-stop': return [[], []];
    case 'scan-read': case 'scan-main': return [[text(r.id), num(r.offset)], ['id', 'offset']];
    case 'scan-continue': case 'scan-cancel': return [[text(r.id)], ['id']];
    case 'work-checkup': case 'mcp-scan': case 'rules-scan': case 'first-work': return [ids, ['id', 'rowId']];
    case 'work-threads': case 'memory-scan': return [[...ids, num(r.offset)], ['id', 'rowId']];
    case 'work-rule': return [[...ids, text(r.key), num(r.offset)], ['id', 'rowId', 'key']];
    case 'rules-preview': return [[...ids, text(r.key)], ['id', 'rowId', 'key']];
    case 'mcp-import': return [[...ids, shape(r.keys), ...list(r.keys, k => [text(k)])], ['id', 'rowId', 'keys']];
    case 'rules-apply': return [[...ids, shape(r.keys), ...list(r.keys, k => [text(k)]),
      ...optionalList(r.commonEngines, e => [text(e)])], ['id', 'rowId', 'keys']];
    case 'memory-paste': return [[text(r.app), text(r.text), num(r.offset)], ['app', 'text']];
    case 'memory-apply': {
      const s = obj(r.source) ? r.source : {};
      return [[text(s.kind), text(s.id), text(s.rowId), text(s.app), text(s.text), shape(r.items), ...list(r.items, item)], []];
    }
    case 'archive-sources': return [[num(r.offset)], []];
    case 'archive-conversations': return [[num(r.offset), text(r.sourceId)], []];
    case 'archive-read': return [[num(r.conversationId), num(r.offset), num(r.from)], ['conversationId']];
    case 'archive-import': return [[shape(r.paths), ...list(r.paths, path)], ['paths']];
    case 'suggest-add': return [[shape(r.folders), ...list(r.folders, path)], ['folders']];
    case 'archive-resume': case 'archive-delete': return [[text(r.sourceId)], ['sourceId']];
    case 'work-run': return [[text(r.id), shape(r.rows), ...list(r.rows, row)], ['id']];
    case 'run-read': case 'undo-preview': return [[text(r.runId), num(r.offset)], ['runId', 'offset']];
    case 'run-cancel': case 'undo-run': return [[text(r.runId)], ['runId']];
    case 'history': return [[num(r.offset)], ['offset']];
    case 'import-summary-preview': case 'import-card-folder': return [[text(r.sessionId)], ['sessionId']];
    case 'import-summary-start': return [[text(r.sessionId), text(r.requestId), text(r.to), text(r.toAccount),
      text(r.summarizer), text(r.summarizerAccount)], ['sessionId', 'requestId', 'to', 'summarizer']];
    case 'import-summary-decide': return [[text(r.sessionId), text(r.compactionId), text(r.decision), text(r.to),
      text(r.toAccount)], ['sessionId', 'compactionId']];
    default: throw new Error(op);
  }
}

function plan(kind, r) {
  if (kind.startsWith('schema:')) {
    const args = kind === 'schema:thread' ? [text(r?.source), text(r?.thread)] : [text(r)];
    return { line: [kind, ...args].join(' '), assemble: out => ({ true: 1, false: 0 })[out] };
  }
  const op = kind.replace(/^migrate-/, '');
  const [args, required] = fields(op, r);
  return {
    line: [op, ...args].join(' '),
    assemble(out) {
      if (out.startsWith('Err(')) return undefined;
      const ok = /^Ok\((.*)\)$/.exec(out)?.[1];
      assert.ok(ok !== undefined, out);
      const kept = [...ok.matchAll(/(\w+): true/g)].map(m => camel(m[1]));
      const result = { kind, ...select(r, [...required, ...kept]) };
      if (op === 'mcp-import' || op === 'rules-apply') result.keys = [...r.keys];
      if (op === 'rules-apply' && result.commonEngines !== undefined) result.commonEngines = [...result.commonEngines];
      if (op === 'work-run') result.rows = arr(r.rows).map(x => ({ rowId: x.rowId,
        ...(x.threads !== undefined ? { threads: arr(x.threads).map(t => select(t, ['source', 'thread'])) } : {}) }));
      if (op === 'memory-apply') {
        assert.ok(ok === 'Row' || ok === 'Paste', out);
        result.source = select(r.source, ok === 'Row' ? ['kind', 'id', 'rowId'] : ['kind', 'app', 'text']);
        result.items = arr(r.items).map(i => select(i, ['key', 'scope',
          ...['projectId', 'text', 'confirmSensitive'].filter(k => i[k] !== undefined)]));
      }
      if (op === 'import-summary-decide') {
        assert.ok(['Cancel', 'Discard', 'Confirm', 'ConfirmWithAccount'].includes(ok), out);
        result.decision = ok.startsWith('Confirm') ? 'confirm' : ok.toLowerCase();
        if (ok.startsWith('Confirm')) result.to = r.to;
        if (ok === 'ConfirmWithAccount') result.toAccount = r.toAccount;
      }
      return result;
    },
  };
}

const [lair, rangesFile, fixture, ...outputs] = process.argv.slice(2);
const cases = JSON.parse(readFileSync(fixture, 'utf8'));
const ref = oracle(lair, JSON.parse(readFileSync(rangesFile, 'utf8')));
const plans = cases.map(([kind, r]) => plan(kind, r));
if (outputs[0] === '--wire') {
  writeFileSync(outputs[1], plans.map(p => p.line).join('\n') + '\n');
} else {
  const shapes = {
    'schema:thread': ref.threadSchema,
    'schema:rule_key': ref.ruleKeySchema,
    'schema:archive_source_id': ref.archiveSourceIdSchema,
  };
  const wants = cases.map(([kind, r]) => kind in shapes ? Number(v.is(shapes[kind], r)) : ref.MIGRATE_INPUTS[kind](r));
  console.log(JSON.stringify(outputs.map(path => {
    const lines = readFileSync(path, 'utf8').trimEnd().split('\n');
    assert.equal(lines.length, cases.length);
    const examples = [];
    let differences = 0;
    lines.forEach((line, i) => {
      const got = plans[i].assemble(line);
      if (!isDeepStrictEqual(got, wants[i])) {
        differences++;
        if (examples.length < 8) examples.push({ i, kind: cases[i][0],
          want: JSON.stringify(wants[i])?.slice(0, 320), got: JSON.stringify(got)?.slice(0, 320), line });
      }
    });
    return { differences, examples, accepted: wants.filter(w => w !== undefined && w !== 0).length };
  })));
}
