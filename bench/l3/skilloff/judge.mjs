import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';

// Runs the exact Lair lines (src/backend/lair-custom-skills.ts 43, 531-538, 601-665 and src/backend/accounts.ts 10, 13,
// assembled and sha256-checked by run.py) and prints one answer line per case. The module imports `basename`, `dirname`
// and `resolve` from node:path for real. Stubs (globals): `withinPath(outer, inner)` = inner starts with outer + '/',
// `samePath(a, b)` = a === b; the cases use absolute, normalised paths only, so `resolve` is the identity and these
// two agree with Lair's path-compare on them (the port takes their answer as the host bool `in_run`).
// No known differences: the JS answer is the spec.
const [source, data] = process.argv.slice(2);
const textHex = text => Buffer.from(text, 'utf8').toString('hex') || '-';
const list = items => items.length ? items.map(textHex).join(',') : '.';

globalThis.withinPath = (outer, inner) => inner.startsWith(outer + '/');
globalThis.samePath = (a, b) => a === b;

const javascript = stripTypeScriptTypes(readFileSync(source, 'utf8'), { mode: 'strip' });
const api = await import('data:text/javascript;base64,' + Buffer.from(javascript).toString('base64'));

// A case record -> a LairCustomSkillRecord plus its projectPaths entry.
function records(c) {
  const paths = new Map();
  const out = c.recs.map((r, i) => {
    const engines = {};
    if (r.claude !== null) engines.claude = { destPath: r.claude, contentHash: 'a'.repeat(64) };
    if (r.codex) engines.codex = { destPath: '/codex/' + i, contentHash: 'b'.repeat(64) };
    const record = { id: r.id, folderName: r.folder, displayName: r.folder, enabled: r.enabled, registeredAt: 't', engines };
    if (r.global) record.scope = 'global';
    else {
      record.projectId = 'p' + i;
      if (r.project !== null) paths.set(record.projectId, r.project);
      else if (r.blank) paths.set(record.projectId, '');
    }
    if (r.copies.length || r.empty_copies) {
      record.claudeAccountCopies = {};
      for (const [account, dest] of r.copies) record.claudeAccountCopies[account] = { destPath: dest, contentHash: 'c'.repeat(64) };
    }
    if (r.key !== null) record.claudeSkillKey = r.key;
    if (r.cpath !== null) record.codexSkillPath = r.cpath;
    return record;
  });
  return [out, paths];
}

function run(c) {
  const [recs, paths] = records(c);
  switch (c.op) {
    case 'P': {
      api.handledAccountCopies.clear();
      for (const key of c.handled) api.handledAccountCopies.add(key);
      return list(api.pendingGlobalAccountCopies(recs, c.account).map(r => r.id));
    }
    case 'T': {
      let scope;
      if (c.scoped) {
        scope = {};
        if (c.run !== null) scope.runDir = c.run;
        if (c.account !== null) scope.accountId = c.account;
      }
      const out = api.claudeNameTargets(recs, paths, scope);
      return out.length ? out.map(t => `${textHex(t.destPath)}:${textHex(t.root)}:${textHex(t.folderName)}`).join(',') : '.';
    }
    case 'K': {
      const options = {};
      if (c.engine !== null) options.engine = c.engine;
      if (c.names !== null) options.names = new Map(c.names);
      if (c.account !== null) options.claudeHome = '/homes/' + c.account;
      const keys = api.customSkillDisableKeys(recs, paths, c.run === null ? undefined : c.run, options);
      return `${list(keys.claude)}|${list(keys.codex)}`;
    }
    default: throw new Error('op ' + c.op);
  }
}

const cases = JSON.parse(readFileSync(data, 'utf8'));
console.log(cases.map(run).join('\n'));
