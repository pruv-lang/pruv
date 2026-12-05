import { readFileSync, writeFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';

const [source, fixtures, wire] = process.argv.slice(2);
const { REWIND_INPUTS, BRANCH_KINDS, validId, fits, engineSchema, modelSchema, optionalEffortSchema } =
  await import(pathToFileURL(source).href);

const absent = value => value === undefined;
const object = value => value !== null && typeof value === 'object' && !Array.isArray(value);
const string = value => typeof value === 'string';
const boolean = value => typeof value === 'boolean';
const literal = value => value === true;
const state = (value, valid) => absent(value) ? 0 : valid(value) ? 1 : 2;
const units = value => string(value) ? value.length : 0;
const word = value => string(value) ? Buffer.from(value).toString('hex') || '-' : '-';
const bit = value => Number(Boolean(value));

function decode(value) {
  if (Array.isArray(value)) return value.map(decode);
  if (!object(value)) return value;
  if ('$text' in value) return value.$text[0].repeat(value.$text[1]) + (value.$text[2] ?? '');
  if ('$repeat' in value) return Array.from({ length: value.$repeat[0] }, () => decode(value.$repeat[1]));
  if ('$holes' in value) return new Array(value.$holes);
  if ('$arrayObject' in value) return Object.assign([], decode(value.$arrayObject));
  return Object.fromEntries(Object.entries(value).map(([key, item]) => [key, decode(item)]));
}

function rejection(input, kind) {
  if (absent(input)) return 0;
  if (!object(input)) return 1;
  const { text, attachments, send } = input;
  const badText = value => !absent(value) && (!string(value) || value.length > 50000);
  if (badText(text)) return 2;
  if (!absent(attachments) && !boolean(attachments)) return 3;
  if (absent(send)) return 0;
  if (!['edit', 'regenerate', 'compare'].includes(kind) || !absent(text) || !absent(attachments)) return 4;
  if (!object(send)) return 5;
  const badLiteral = value => !absent(value) && value !== true;
  const ids = send.attachmentIds;
  const failures = [
    badLiteral(send.allowMissing),
    badLiteral(send.check),
    badText(send.text),
    badText(send.extra),
    !absent(ids) && (!Array.isArray(ids) || ids.length > 100 || !ids.every(validId)),
    badLiteral(send.approvePlan),
    ['regenerate', 'compare'].includes(kind) && [send.text, send.extra, ids].some(value => !absent(value)),
  ];
  const first = failures.indexOf(true);
  return first < 0 ? 0 : first + 6;
}

const optional = (value, schema) => state(value, item => fits(schema, item));
const dense = value => Array.isArray(value) ? value.filter(() => true) : [];
const holes = (source, items) => Array.isArray(source) && source.length !== items.length;
const bytes = value => Buffer.byteLength(value);
const lines = [];

for (const [kind, raw] of readFileSync(fixtures, 'utf8').trimEnd().split('\n').map(JSON.parse)) {
  const r = decode(raw);
  const judged = REWIND_INPUTS[kind](r);
  let expected = String(bit(judged));
  let kd = '-';
  let fields;
  if (kind === 'branch-create') {
    const { input, branchKind, startOp, whole } = r;
    const { text, attachments, send } = input ?? {};
    const { allowMissing, check, text: sendText, extra, attachmentIds, approvePlan } = send ?? {};
    const ids = dense(attachmentIds);
    if (holes(attachmentIds, ids)) kd = 'KD-2';
    fields = ['B', BRANCH_KINDS.indexOf(branchKind), state(input, object), state(text, string), units(text),
      state(attachments, boolean), state(send, object), state(allowMissing, literal), state(check, literal),
      state(sendText, string), units(sendText), state(extra, string), units(extra), state(attachmentIds, Array.isArray),
      attachmentIds?.length ?? 0, state(approvePlan, literal), word(r.sessionId), word(r.atTurnId), word(r.requestId),
      state(startOp, string), word(startOp), optional(r.engine, engineSchema), optional(r.model, modelSchema),
      optional(r.effort, optionalEffortSchema), absent(whole) ? 0 : whole === false ? 1 : whole === true ? 2 : 3,
      ids.length, ...ids.map(word)];
    const code = rejection(input, branchKind);
    if (validId(r.sessionId) && validId(r.atTurnId) && BRANCH_KINDS.includes(branchKind)
        && typeof r.requestId === 'string' && /^[A-Za-z0-9._-]{8,200}$/.test(r.requestId)
        && absent(startOp) && absent(r.engine) && absent(r.model) && absent(r.effort) && absent(whole)
        && Boolean(judged) !== (code === 0)) {
      throw new Error('branchInputOk verdict differs from independent rejection code');
    }
    expected += ':' + code;
  } else if (kind === 'restore-plan') {
    const keys = ['turnId', 'opId', 'applyTurnId'];
    fields = ['P', word(r.sessionId), ...keys.flatMap(key => [bit(!absent(r[key])), word(r[key])])];
    expected = String(judged ? keys.findIndex(key => key in judged) + 1 : 0);
  } else if (kind === 'restore-run' || kind === 'restore-undo') {
    const { overwrite } = r;
    const paths = dense(overwrite);
    if (holes(overwrite, paths)) kd = 'KD-2';
    // Preserve the original length check before compacting sparse inputs.
    const isArray = Array.isArray(overwrite) && (!kd.includes('KD-2') || overwrite.length <= 5000);
    fields = [kind === 'restore-run' ? 'R' : 'U', word(r.sessionId), word(r.turnId), word(r.opId),
      state(r.apply, literal), word(r.requestId), word(r.planHash), bit(isArray), paths.length, ...paths.map(word)];
  } else {
    const { results } = r;
    const items = dense(results);
    if (holes(results, items)) kd = 'KD-2';
    fields = ['T', word(r.opId), bit(Array.isArray(results)), results?.length ?? 0, items.length,
      ...items.flatMap(item => [word(item?.path), bit(string(item?.path)), bit(boolean(item?.trashed)), bit(item?.trashed),
        state(item?.unknown, literal), state(item?.reason, string), word(item?.reason)])];
    if (judged) {
      for (const item of judged.results.filter(() => true)) {
        let reason = item.reason;
        if (!absent(reason) && /[\uD800-\uDBFF]$/.test(reason)) {
          reason = reason.slice(0, -1);
          kd = kd === '-' ? 'KD-1' : kd + '+KD-1';
        }
        expected += ':' + bit(item.unknown) + ',' + (absent(reason) ? '-' : bytes(reason));
      }
    }
  }
  lines.push(fields.join(' ') + '\t' + expected + '\t' + kd);
}
writeFileSync(wire, lines.join('\n') + '\n');
