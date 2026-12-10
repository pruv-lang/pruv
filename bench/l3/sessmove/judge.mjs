import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';

const [lair, casesPath] = process.argv.slice(2);
const ts = await import(pathToFileURL(join(lair, 'lair.ts')).href);

function judge(c) {
  if (c.parent.length === 0) {
    let changed = 0;
    ts.applyAll({
      saveHead() { assert.fail('save on empty target list'); },
      changed() { changed++; },
    }, [], () => assert.fail('change on empty target list'));
    assert.equal(changed, 1);
    return `0|${changed}`;
  }

  const ids = c.parent.map((_, i) => `session-${i}`);
  const sessions = new Map(ids.map((id, i) => [id, {
    id,
    parent: c.parent[i] === -1 ? undefined
      : { sessionId: ids[c.parent[i]] ?? 'outside' },
    temporary: Boolean(c.temporary[i]),
    folderId: 'old-folder',
    projectId: 'old-project',
  }]));
  const indexes = new Map(ids.map((id, i) => [id, i]));
  const root = sessions.get(ids[c.root]);
  const order = ts.withDescendants({ sessions }, root).map(s => indexes.get(s.id));
  const field = c.project ? 'projectId' : 'folderId';
  const other = c.project ? 'folderId' : 'projectId';
  const old = root[field];
  const oldOther = root[other];
  const target = c.clear ? null : 'new';
  const hasKey = key => {
    assert.equal(key, target);
    return c.exists;
  };
  const failure = new Error('fixture save failed');
  const saves = [];
  let changed = 0;
  const deps = {
    sessions,
    hasFolder: c.project ? () => assert.fail('folder lookup for project move') : hasKey,
    hasProject: c.project ? hasKey : () => assert.fail('project lookup for folder move'),
    saveHead(next) {
      const live = sessions.get(next.id);
      assert.notEqual(next, live);
      assert.equal(live[field], old);
      assert.equal(next[other], oldOther);
      assert.equal(next[field], target ?? undefined);
      saves.push(indexes.get(next.id));
      if (saves.length - 1 === c.failAt) throw failure;
    },
    changed() { changed++; },
  };

  let missing = false;
  let failed = false;
  try {
    (c.project ? ts.setSessionProject : ts.moveSessionFolder)(deps, root, target);
  } catch (error) {
    if (error === failure) {
      failed = true;
    } else if (error instanceof ts.WireError) {
      assert.equal(error.key, c.project ? 'wireRequests.service.ownerProjectMissing'
        : 'wireRequests.service.moveFolderMissing');
      missing = true;
    } else {
      throw error;
    }
  }
  const verdict = missing ? 'Missing' : c.clear ? 'Clear' : 'Apply';
  assert.equal(changed, missing ? 0 : 1);
  assert.deepEqual(saves, order.slice(0, saves.length));
  const applied = new Set(saves.slice(0, saves.length - Number(failed)));
  let liveChanges = 0;
  for (const [id, live] of sessions) {
    const updated = applied.has(indexes.get(id));
    assert.equal(live[other], oldOther);
    assert.equal(live[field], updated ? target ?? undefined : old);
    assert.equal(Object.hasOwn(live, field), !(updated && c.clear));
    if (live[field] !== old) liveChanges++;
  }
  if (missing) assert.deepEqual(saves, []);
  else if (failed) assert.equal(liveChanges, c.failAt);
  else assert.deepEqual(saves, order);
  return `${order.join(',')}|${verdict}|${liveChanges}|${changed}`;
}

for (const c of JSON.parse(readFileSync(casesPath, 'utf8'))) {
  process.stdout.write(judge(c) + '\n');
}
