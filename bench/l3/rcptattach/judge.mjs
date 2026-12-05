// Run the pinned Lair functions and encode host inputs for the Rust harness.
import { readFileSync } from 'node:fs';
import {
  receiptHasLegacyNullAttachmentSha,
  findDispatchAttachment,
  dispatchAttachmentSource,
} from './work/lair.mts';

const hex = text => 'x' + Buffer.from(text, 'utf8').toString('hex');
const ids = files => [files.length, ...files.map(file => hex(file.id))];
const files = (names, source) => names.map((id, index) => ({ id, pick: [source, index] }));

function legacyInput(canonicalPayload) {
  let payload;
  try {
    payload = JSON.parse(canonicalPayload);
  } catch {
    return ['L', 0, 0];
  }
  const entries = payload?.attachments;
  if (!Array.isArray(entries)) return ['L', 1, 0];
  return ['L', 1, 1, ...entries.map(entry => entry == null ? 2 : entry.sha256 === null ? 1 : 0)];
}

for (const c of JSON.parse(readFileSync(process.argv[2], 'utf8'))) {
  if (c.op === 'L') {
    const expected = receiptHasLegacyNullAttachmentSha({ canonicalPayload: c.payload });
    console.log(legacyInput(c.payload).join(' ') + '|' + expected);
    continue;
  }

  const spec = { attachments: files(c.spec, 1) };
  const session = c.pending === null ? {} : { pendingAttachments: files(c.pending, 2) };
  const batch = [];
  if (c.queue !== null) {
    spec.fromQueue = c.queue.map(names => {
      if (names === null) return {};
      if (names === false) return { attachments: null };
      // Each object records its own position in the flattened batch.
      const attachments = names.map((id, index) => ({ id, pick: [0, batch.length + index] }));
      batch.push(...attachments);
      return { attachments };
    });
  }

  const pending = session.pendingAttachments ?? [];
  if (c.op === 'F') {
    const pick = findDispatchAttachment(session, spec, c.id)?.pick ?? [];
    console.log(['F', hex(c.id), ...ids(batch), ...ids(spec.attachments), ...ids(pending)].join(' ') + '|' + pick.join(','));
  } else if (c.op === 'S') {
    const picks = dispatchAttachmentSource(session, spec).flatMap(file => file.pick);
    console.log(['S', Number(c.queue !== null), spec.attachments.length, pending.length, ...ids(batch)].join(' ') + '|' + picks.join(','));
  } else {
    throw new Error(`unknown operation: ${c.op}`);
  }
}
