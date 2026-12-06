import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';

// Drives the exact closed-tabs.ts source (lines 9-75 at the pinned commit, with stand-ins for the imports) and maps what it
// does to the codes of root.pruv.
const [lair, casesPath] = process.argv.slice(2);
const oracle = await import(pathToFileURL(join(lair, 'lair.ts')).href);
const REASONS = [undefined, 'tidy', 'room', 'user', 'agent', 'other'];
const TEXTS = ['generic', 'tidy', 'room', 'user', 'agent'];
const OPS = ['click', 'close', 'handoff-start', 'handoff-end', 'navigate'];
const URLS = ['about:blank', 'https://example.test/a', 'file:///work/a.txt'];

function one(line) {
  const [tag, ...words] = line.split(' ');
  const n = words.map(Number);
  switch (tag) {
    case 'N': { // a sequence of tab numbers: which ids are still remembered afterwards
      const closed = oracle.createClosedTabs();
      for (const id of n) closed.note({ id: 't' + id }, 'user');
      const max = Math.max(...n);
      const present = [];
      for (let i = 0; i <= max; i++) if (closed.get('t' + i)) present.push(i);
      return present.join(',') || '-';
    }
    case 'R': { // has_owner, has_shared
      const closed = oracle.createClosedTabs();
      closed.note({ id: 't', ownerSessionId: n[0] ? 'o' : undefined, sharedSessionId: n[1] ? 's' : undefined }, 'user');
      const sessionId = closed.get('t').sessionId;
      return sessionId === 'o' ? 0 : sessionId === 's' ? 1 : 2;
    }
    case 'U': { // has_record, same_session, reason (1..5)
      const [hasRecord, same, reason] = n;
      const closed = { get: () => hasRecord ? { reason: REASONS[reason], sessionId: same ? 's1' : 's2', closedAt: 0 } : undefined };
      return TEXTS.indexOf(oracle.unusableTabText(closed, { sessionId: 's1', language: 'en' }, 't'));
    }
    case 'T': { // closed, same_project, is_owner, is_shared
      const [closed, same, owner, shared] = n;
      return Number(oracle.tabUsable({ projectKey: 'p', sessionId: 's1' }, {
        closed: Boolean(closed),
        info: { projectKey: same ? 'p' : 'q', ownerSessionId: owner ? 's1' : 'x', sharedSessionId: shared ? 's1' : 'y' },
      }));
    }
    case 'D': { // usable, op, has_url, kind, call_allows, in_folder, has_output, in_output, suspended
      const [usable, op, hasUrl, kind, allows, inFolder, hasOutput, inOutput, suspended] = n;
      const url = URLS[kind];
      const tab = {
        closed: !usable, suspended: Boolean(suspended),
        info: { id: 't', projectKey: 'p', url: suspended ? url : 'about:blank', ownerSessionId: 's1' },
        view: { webContents: { getURL: () => suspended ? 'about:blank' : url } },
      };
      const call = {
        projectKey: 'p', sessionId: 's1', language: 'en', folder: 'F', outputFolder: hasOutput ? 'O' : undefined,
        action: { op: OPS[op], ...(hasUrl ? { url: 'u' } : {}) },
      };
      const deps = {
        closed: { get: () => undefined },
        callAllows: () => Boolean(allows),
        isWebUrl: u => u.startsWith('http'),
        fileInside: (u, folder) => Boolean(folder === 'F' ? inFolder : inOutput),
      };
      const text = oracle.tabDenied(deps, call, tab);
      return text === null ? 0 : text === 'outside' ? 2 : TEXTS.includes(text) ? 1 : (() => { throw new Error(text); })();
    }
    default:
      throw new Error('unknown case ' + line);
  }
}

for (const line of readFileSync(casesPath, 'utf8').trimEnd().split('\n')) {
  console.log(one(line));
}
