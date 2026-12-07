import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';

const [source, data] = process.argv.slice(2);
const hex = text => Buffer.from(text, 'utf8').toString('hex') || '-';
const bit = value => Number(Boolean(value));
const kinds = ['chat', 'file', 'tab', 'mcp', 'terminal', 'changes', 'note'];
let sessions, tabs, hidden, untitled, scores, current, folder, servers;

globalThis.listedSessions = () => sessions;
globalThis.mentionTabs = () => tabs;
globalThis.hiddenKinds = () => hidden;
globalThis.chatText = key => {
  if (key !== 'chat.ref.untitled') throw new Error(key);
  return untitled;
};
globalThis.host = {
  currentSession: () => current,
  folder: () => folder,
  mcpServers: () => servers,
};
globalThis.matchScore = (_tokens, text) => {
  const [expected, score] = scores.shift();
  if (text !== expected) throw new Error('Unexpected matchScore text');
  return score ?? -1;
};

const javascript = stripTypeScriptTypes(readFileSync(source, 'utf8'), { mode: 'strip' });
const api = await import('data:text/javascript;base64,' + Buffer.from(javascript).toString('base64'));
const tokens = enabled => enabled ? ['host-supplied-score'] : [];
const pack = (rows, fields) => [rows.length, ...rows.flatMap(fields)].join(' ');

function evaluate([op, ...args]) {
  switch (op) {
    case 'C': {
      const [rows, active, query, limit, blankTitle] = args;
      current = active ?? undefined;
      untitled = blankTitle;
      sessions = rows.map(([id, title, ms]) => ({ id, title, updatedAt: new Date(ms).toISOString() }));
      scores = rows.filter(([id]) => id !== current).map(([, title, , score]) => [title, score]);
      return pack(api.chatItems(tokens(query), current, limit),
        row => [hex(row.name), hex(row.path), hex(row.chatId)]);
    }
    case 'T': {
      const [rows, active, query, limit] = args;
      tabs = rows.map(([id, title, host, url, shown, lastUsed]) => ({ id, title, host, url, shown, lastUsed }));
      scores = rows.map(([, title, host, , , , score]) => [title + ' ' + host, score]);
      return pack(api.tabItems(tokens(query), active ? 'current' : undefined, limit),
        ({ name, path, tab }) => [hex(name), hex(path), hex(tab.id), hex(tab.host),
          hex(tab.url), bit(tab.shown), tab.lastUsed]);
    }
    case 'M': {
      const [rows, query] = args;
      servers = rows.map(([id, label, , state]) => ({ id, label, auth: state === null ? undefined : { state } }));
      scores = rows.map(([, label, score]) => [label, score]);
      return pack(api.mcpItems(tokens(query), servers), row => [hex(row.name), hex(row.mcp.id), bit(row.mcp.login)]);
    }
    case 'K': {
      const [source, more, chat, tab, mcp] = args;
      return api.itemKind({
        source: source === null ? undefined : { kind: source },
        more: more === null ? undefined : { kind: more },
        chatId: chat, tab, mcp,
      });
    }
    case 'P': {
      const [hasFolder, hasTabs, hasMcp] = args.slice(kinds.length);
      hidden = kinds.filter((_, index) => args[index]);
      current = 'current';
      folder = hasFolder ? 'folder' : '';
      tabs = hasTabs ? [{}] : [];
      servers = hasMcp ? [{}] : [];
      return pack(api.availablePicks(), kind => [kind]);
    }
    default: throw new Error('Unknown operation ' + op);
  }
}

for (const { input } of JSON.parse(readFileSync(data, 'utf8'))) {
  console.log(evaluate(input));
}
