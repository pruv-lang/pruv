import { createHash } from 'node:crypto';
import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';

const [lairDir, casesPath, inputsPath] = process.argv.slice(2);
const { deliveryRequestId, deliveryText } = await import(pathToFileURL(join(lairDir, 'lair.ts')).href);
const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
const encode = text => Buffer.from(text, 'utf8').toString('hex') || '-';
const asciiTrim = text => text.replace(/^[\x09-\x0d ]+|[\x09-\x0d ]+$/g, '');

function makeEvent(c) {
  const { kind, a, b, title, excerpt, contentType, body, payload, result } = c;
  const event = { scheduleId: 'outer-task', id: 'outer-event', at: '2026-01-01T00:00:00Z',
    state: 'pending', attempts: 0 };
  switch (kind) {
    case 0: return { ...event, scheduleId: a, id: b };
    case 1: return { ...event, data: { kind: 'delegation', sessionId: 'session',
      delegationId: a, state: b, title, excerpt } };
    case 2: return { ...event, data: { kind: 'task', scheduleId: a, eventId: b, result } };
    case 3: return { ...event, data: { kind: 'webhook', contentType, body } };
    case 4: return { ...event, data: { kind: 'connector', id: a, data: payload } };
    default: throw new Error('invalid event kind');
  }
}

function hostFields(event) {
  const data = event.data;
  switch (data?.kind) {
    case undefined: return [event.scheduleId, event.id, '', ''];
    case 'delegation': return [data.delegationId, data.state, data.title ?? '', data.excerpt];
    case 'task': return [data.scheduleId, data.eventId, data.result, ''];
    case 'webhook': return ['', '', data.contentType ?? '', data.body];
    case 'connector': return [data.id, '', '', JSON.stringify(data.data) ?? 'null'];
  }
}

function specText(kind, [a, b, c, d], prefix) {
  const head = asciiTrim(prefix);
  const body = [
    () => ['tick]', 'task: ' + a, 'event: ' + b],
    () => ['delegation]', 'delegation: ' + a + ' (' + b + ')', ...(c ? ['title: ' + c] : []), '', d],
    () => ['task]', 'task: ' + a, 'event: ' + b, 'result: ' + c],
    () => ['webhook]', ...(c ? ['content-type: ' + c] : []), '', d],
    () => ['connector]', 'id: ' + a, '', d],
  ][kind]();
  const text = (head ? head + '\n\n' : '') + '[lair task event: ' + body.join('\n');
  return text.slice(0, 40000).replace(/[\uD800-\uDBFF]$/, '');
}

const inputs = [];
for (const c of cases) {
  let lair;
  let spec;
  if (c.op === 'id') {
    const digest = createHash('sha256').update(c.scheduleId + c.eventKey).digest('hex');
    const hex = digest.slice(0, c.hexLength);
    lair = deliveryRequestId(c.scheduleId, c.eventKey);
    spec = hex.slice(0, 32).match(/^(.{8})(.{4})(.{4})(.{4})(.{12})$/).slice(1).join('-');
    inputs.push('I ' + hex);
  } else {
    const event = makeEvent(c);
    const fields = hostFields(event);
    const prefix = c.prefix ?? '';
    lair = deliveryText(event, c.prefix);
    spec = specText(c.kind, fields, prefix);
    inputs.push(['T', c.kind, ...[...fields, prefix].map(encode)].join(' '));
  }

  // JSON escaping retains a lone surrogate in the oracle and keeps embedded
  // tabs/newlines out of the two-column wire format.
  console.log(JSON.stringify(lair) + '\t' + JSON.stringify(spec));
}
if (inputsPath) writeFileSync(inputsPath, inputs.join('\n') + '\n');
