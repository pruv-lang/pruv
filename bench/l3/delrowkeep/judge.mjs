import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';

const lair = await import(pathToFileURL(process.argv[2]));
const cases = JSON.parse(readFileSync(0, 'utf8'));

function prune(test) {
  const heads = new Set(test.heads);
  const keep = new Map(Object.entries(test.keep).map(([session, ids]) => [session, new Set(ids)]));
  const removals = [];
  let cleanup = 0;
  const db = {
    prepare(sql) {
      switch (sql) {
        case 'DELETE FROM delegations WHERE session_id=? AND id=?':
          return { run: (...pair) => removals.push(pair) };
        case 'SELECT 1 FROM sessions WHERE id=?':
          return { get: session => heads.has(session) ? {} : undefined };
        case 'SELECT session_id, id FROM delegations':
          return { all: () => test.rows.map(([session_id, id]) => ({ session_id, id })) };
        default: throw new Error(sql);
      }
    },
    exec(sql) {
      if (!sql.startsWith('DELETE FROM removed_delegations WHERE NOT EXISTS')) throw new Error(sql);
      cleanup++;
    },
  };
  const result = lair.pruneDelegationRows(db, keep);
  if (JSON.stringify(result) !== JSON.stringify(removals) || cleanup !== 1) throw new Error('prune side effects');
  return result;
}

function expected(test) {
  switch (test.op) {
    case 'rows': return lair.planDelegationRows(test.rows, text => String(Buffer.byteLength(text)));
    case 'plain': return lair.plainRecord(test.text) !== undefined;
    case 'removed': return lair.removedRecordOf(test.record);
    case 'prune': return prune(test);
    case 'info': return lair.settledInfo(test.session, test.id, test.value) ?? null;
    case 'emit': {
      const db = { prepare(sql) {
        if (!sql.startsWith('SELECT json_extract(record,')) throw new Error(sql);
        return { get: (session, id) => {
          if (session !== test.session || id !== test.id) throw new Error('wrong prior row');
          return test.before;
        } };
      } };
      return lair.settledOf(db, test.session, { id: test.id, value: test.value }) ?? null;
    }
    default: throw new Error(test.op);
  }
}

for (const test of cases) console.log(JSON.stringify(expected(test)));
