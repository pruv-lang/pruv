import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';

const [lair, casesPath] = process.argv.slice(2);
const { TemporaryLedger } = await import(pathToFileURL(join(lair, 'lair.ts')).href);
const states = ['prepared', 'accepted', 'queued', 'dispatching', 'running', 'completed',
  'held', 'unknown', 'discarded'];
const host = 'abcdef00-0000-0000-0000-000000000001';
const request = 'abcdef00-0000-0000-0000-000000000002';
const session = 'abcdef00-0000-0000-0000-000000000003';
const hash = 'ab'.repeat(32);
const time = '2026-01-01T00:00:00.000Z';
const key = (h, r) => h + '\0' + r;
const sized = n => '😀'.repeat(Math.floor(n / 2)) + 'x'.repeat(n % 2);
const str = word => word === '~' ? undefined : word === '#' ? 7
  : Buffer.from(word === '-' ? '' : word, 'hex').toString('utf8');
const num = word => word === '~' ? undefined : word === 'f' ? 0.5
  : word === '#' ? '1' : Number(word);
const yes = word => word === '1';
const check = (condition, message = 'unexpected ledger effect') => {
  if (!condition) throw new Error(message);
};
const receipt = (overrides = {}) => ({
  hostId: host, requestId: request, sessionId: session, kind: 'send',
  contentHash: hash, canonicalPayload: '', bootGeneration: 0, state: 'prepared',
  preparedAt: time, ...overrides,
});
function invoke(fn, codes) {
  try {
    return { value: fn() };
  } catch (error) {
    const label = error.wire ?? error.message.split(':')[0];
    if (!Object.hasOwn(codes, label)) throw error;
    return { code: codes[label] };
  }
}
const store = 'wireRecords.store.';
const badList = { '접수 목록을 확인할 수 없어.': 0 };
const badId = { '접수 번호를 확인할 수 없어.': 0 };
const overflow = store + 'draftRevisionOverflow';

function dispatch(rows, ids, h, boot) {
  const ledger = new TemporaryLedger();
  for (const [id, state] of rows) {
    if (state >= 0) ledger.receipts.set(key(h, id),
      receipt({ hostId: h, requestId: id, state: states[state] }));
  }
  const before = [...ledger.receipts];
  const result = invoke(() => ledger.markReceiptDispatched(h, ids, boot),
    { ...badId, [store + 'receiptDeliverNotFound']: 2 });
  check(ledger.receipts.size === before.length);
  let changed = false;
  for (const [k, row] of before) {
    const after = ledger.receipts.get(k);
    if (result.code !== undefined || !['accepted', 'queued'].includes(row.state)) {
      check(after === row, 'dispatch changed a row on failure or skip');
    } else {
      check(after.state === 'dispatching' && after.bootGeneration === boot && after.dispatchedAt);
      changed = true;
    }
  }
  return result.code ?? (changed ? 3 : 1);
}

function one(line) {
  const [tag, ...words] = line.split(' ');
  const [a, b, c, d, e, f, g, h, i, j, k, l, m, n] = words;
  const ledger = new TemporaryLedger();
  const map = ledger.receipts;
  const rkey = key(host, request);
  const seed = (found, state, same = true, extra = {}) => {
    const row = receipt({ state: states[state], sessionId: same ? session : request, ...extra });
    if (found) map.set(rkey, row);
    return row;
  };
  switch (tag) {
    case 'N':
    case 'I':
    case 'H':
    case 'P': {
      const input = tag === 'P' ? receipt({
        hostId: str(a), requestId: str(b), sessionId: str(c), kind: yes(d) ? 'send' : 'other',
        contentHash: str(e), canonicalPayload: sized(Math.max(0, +f)), bootGeneration: num(g),
        state: states[+h], preparedAt: yes(i) ? time : 'invalid date',
        ...(yes(j) ? { draftRevision: num(k) } : {}),
      }) : receipt(tag === 'N' ? { bootGeneration: num(a) } :
        tag === 'I' ? { hostId: str(a) } : { contentHash: str(a) });
      if (tag === 'P') {
        ledger.drafts.set(input.sessionId, { text: 'fixture', revision: +l });
        if (yes(m)) map.set(key(input.hostId, input.requestId), receipt({ contentHash: str(n) }));
      }
      const before = [...map.values()][0];
      const result = invoke(() => ledger.prepareReceipt(input), {
        [store + 'receiptUnreadable']: 2, [store + 'draftChanged']: 3,
        'wireDoor.refuse.requestConflict': 4,
      });
      const code = result.code ?? (result.value === 'created' ? 0 : 1);
      if (code === 0) {
        check(result.value === 'created' && map.size === 1);
        check(JSON.stringify(map.get(key(input.hostId, input.requestId))) === JSON.stringify(input)
          || (Object.hasOwn(input, 'draftRevision') &&
            Object.entries(input).every(([field, value]) =>
              map.get(key(input.hostId, input.requestId))[field] === value)));
      } else {
        check(map.size === Number(Boolean(before)) && [...map.values()][0] === before);
        if (code === 1) check(result.value === 'same');
      }
      return tag === 'P' ? code : Number(code === 0);
    }
    case 'S':
    case 'C':
    case 'V': {
      const current = tag === 'S' ? +c : tag === 'C' ? +c : +a;
      const text = tag === 'S' ? (+a < 0 ? 7 : sized(+a)) : '보낸 글';
      const previous = { text: yes(d) && typeof text === 'string' ? text : 'previous', revision: current };
      ledger.drafts.set(session, previous);
      const saving = tag !== 'C';
      const result = invoke(() => saving
        ? ledger.saveDraft(session, text, tag === 'V' ? current : num(b))
        : ledger.clearDraftIfSent(session, yes(a) ? num(b) : undefined, yes(d) ? text : undefined),
      { [store + 'draftInvalid']: 0, LAIR_DRAFT_CONFLICT: 2, [overflow]: saving ? 4 : 2 });
      const after = ledger.drafts.get(session);
      if (result.code !== undefined) {
        check(after === previous);
        return result.code;
      }
      check(result.value.text === after.text && result.value.revision === after.revision);
      if (after !== previous) check(after.revision === current + 1 && after.text === (saving ? text : ''));
      return tag === 'V' ? after.revision : saving ? (after === previous ? 1 : 3) : Number(after !== previous);
    }
    case 'L':
    case 'B':
    case 'R': {
      const result = invoke(() => tag === 'L' ? ledger.listPreparedReceipts(str(a), str(b))
        : tag === 'B' ? ledger.listAllPreparedReceipts(str(a))
        : ledger.readReceipt(str(a), str(b)), tag === 'R' ? badId : badList);
      return result.code ?? 1;
    }
    case 'F':
    case 'G': {
      const row = seed(true, +e, true, { hostId: str(a), sessionId: str(b), dismissedAt: yes(f) ? time : '' });
      const result = tag === 'F' ? ledger.listPreparedReceipts(str(c), str(d))
        : ledger.listAllPreparedReceipts(str(c));
      check(map.get(rkey) === row && result.length <= 1);
      if (result.length) check(result[0] !== row && result[0].requestId === request);
      return result.length;
    }
    case 'D':
    case 'W':
    case 'M': {
      const row = seed(yes(a), +b, yes(c), { dismissedAt: yes(d) ? time : '' });
      const changed = tag === 'D' ? ledger.discardReceipts(host, session, [request])
        : tag === 'M' ? ledger.dismissReceipts(host, session, [request])
        : ledger.withdrawReceipts(session, [{ hostId: host, requestId: request }]);
      const after = map.get(rkey);
      const mutated = yes(a) && after !== row;
      if (mutated) {
        if (tag === 'M') check(after.state === row.state && after.dismissedAt);
        else check(after.state === 'discarded' && after.discardedAt);
      }
      if (changed) check(changed.join(',') === (mutated ? request : ''));
      return Number(mutated);
    }
    case 'J': {
      const ids = words.slice(3).map(str);
      const code = dispatch([], yes(c) ? ids[0] : ids, str(a), num(b));
      return Number(code !== 0);
    }
    case 'T': {
      const code = dispatch([[request, yes(a) ? +b : -1]], request, host, 0);
      return code === 3 ? 0 : code;
    }
    case 'U': {
      // Each prefix runs on freshly seeded maps, exposing the first failed lookup.
      // The empty slice has no dispatch steps; the TS method rejects empty args.
      if (!words.length) {
        check(dispatch([], [], host, 0) === 0);
        return -1;
      }
      const rows = words.map((state, index) => [
        'abcdef00-0000-0000-0000-' + index.toString(16).padStart(12, '0'), +state,
      ]);
      const ids = rows.map(([id]) => id);
      const full = dispatch(rows, ids, host, 0);
      if (full !== 2) return -1;
      for (let index = 0; index < rows.length; index++) {
        // Only requested rows are inspected by the observation helper.
        if (dispatch(rows.slice(0, index + 1), ids.slice(0, index + 1), host, 0) === 2) return index;
      }
      throw new Error('failed dispatch has no failing prefix');
    }
    case 'A':
    case 'E': {
      const accepting = tag === 'A';
      const row = seed(yes(a), +(accepting ? c : b), accepting ? yes(b) : false,
        { executionId: str(accepting ? f : d) });
      const exec = str(e);
      const result = invoke(() => accepting
        ? ledger.acceptReceipt({ hostId: host, requestId: request, state: 'queued', rebind: yes(d),
            executionId: exec }, session)
        : ledger.completeReceipt(host, request, exec),
      { [store + 'receiptNotFound']: 1, [store + 'receiptOtherRun']: 3,
        [store + 'receiptCompleteNotFound']: 2 });
      const after = map.get(rkey);
      if (result.code !== undefined || after === row) {
        check(after === (yes(a) ? row : undefined));
        return result.code ?? (accepting ? 4 : 1);
      }
      if (accepting && after.state === row.state) {
        check(after.executionId === exec && after.acceptedAt === row.acceptedAt);
        return 2;
      }
      check(accepting ? after.state === 'queued' && after.acceptedAt
        : after.state === 'completed' && after.completedAt && after.executionId === exec);
      return 0;
    }
    default:
      throw new Error('unknown fixture tag ' + tag);
  }
}

for (const [index, line] of readFileSync(casesPath, 'utf8').trimEnd().split('\n').entries()) {
  try {
    console.log(one(line));
  } catch (error) {
    throw new Error('case ' + (index + 1) + ': ' + line, { cause: error });
  }
}
