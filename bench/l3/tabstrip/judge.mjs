import { createHash } from 'node:crypto';
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';

const SOURCE = 'src/renderer/browser-tab-strip.ts';
const COMMIT = 'fc7754176';
const args = process.argv.slice(2);
const copyIndex = args.indexOf('--lair-copy');
const copy = copyIndex < 0 ? undefined : args.splice(copyIndex, 2)[1];
const blob = copy
  ? readFileSync(join(copy, SOURCE))
  : execFileSync('git', ['-C', '/Users/spica4345/Projects/lair', 'show', COMMIT + ':' + SOURCE]);
const sha256 = 'a88ab3b8418fcd99dbb2489a87805842be95ba4714ebeb883187c27dd47e51b0';
if (createHash('sha256').update(blob).digest('hex') !== sha256) throw new Error('Source SHA-256 mismatch');
const lines = blob.toString('utf8').split('\n');
const cut = (first, last) => lines.slice(first - 1, last).join('\n');
const cuts = [cut(12, 20), cut(75, 86), cut(174, 229), cut(412, 434), cut(449, 457), cut(358, 358), cut(577, 577)];
const members = cuts[6].match(/groupMembers: (.+) };/)?.[1];
if (!members) throw new Error('groupMembers output boundary changed');
if (args.includes('--print-cuts')) {
  console.log(JSON.stringify(cuts));
  process.exit(0);
}

const oracle = new Function('return ' + stripTypeScriptTypes(
  '(function (t, deps, groupCollapsed) {\n' +
  cuts.slice(0, 4).join('\n').replaceAll('export function', 'function') + `
  let activeNow, own, remote, shown;
  const runs = new Map();
  return {
    tabName, ownersOf, lastUserTab,
    look(tab, grouped) { activeNow = deps.active(); return lookOf(tab, grouped); },
    rows(input) { ${cuts[4]}
 return [entries, shown]; },
    groupMembers: ${members},
    permission(sessionId) { ${cuts[5]}
 return asking; }
  };
})`))();
const hex = value => Buffer.from(value, 'utf8').toString('hex') || '.';
const opt = value => value == null ? ['0'] : ['1', hex(value)];
const vec = (values, encode) => [values.length, ...values.flatMap(encode)];
const bit = value => Number(Boolean(value));

function tabPacket(tab) {
  let host;
  try { host = new URL(tab.url).host; } catch { host = undefined; }
  return [
    hex(tab.id), hex(tab.title), hex(tab.url), ...opt(host), ...opt(tab.handoff?.sessionId),
    ...opt(tab.takeover?.sessionId), ...opt(tab.ownerSessionId), ...opt(tab.sharedSessionId),
    bit(tab.takeover), tab.takeover?.state ?? 'starting', tab.lastUsed,
    ...['pinned', 'suspended', 'keep', 'muted', 'audible', 'agentActive', 'userTurn', 'loading', 'permission', 'dialog']
      .map(key => bit(tab[key])), hex(tab.favicon ?? ''),
  ];
}

function solve(c) {
  const translations = new Set();
  const t = (key, data) => {
    translations.add(key);
    return key + (data === undefined ? '' : '|' + JSON.stringify(data));
  };
  let current = c;
  const deps = {
    active: () => current.active ?? undefined,
    chat: id => c.chats?.[id],
    name: tab => tab.title || 'host label',
    offer: () => c.offer,
    isHost: () => c.host,
    closeBlock: () => c.closeBlock ? 'blocked' : '',
    canMove: () => c.canMove,
    canMute: () => c.canMute,
  };
  const api = oracle(t, deps, id => current.collapsed?.includes(id));
  const tab = c.tab;
  switch (c.k) {
    case 'name': {
      // Distinguish equal title and host text by observing what the oracle returns with a different URL.
      const name = api.tabName(tab);
      const isNew = translations.delete('browser.panel.newTab');
      api.tabName({ ...tab, url: '' });
      const kind = isNew ? 'new' : translations.has('browser.panel.newTab') ? 'host' : 'title';
      return [[kind, ...(kind === 'new' ? [] : [hex(name)])], tabPacket(tab)];
    }
    case 'owners':
      return [vec(api.ownersOf(tab), id => [hex(id)]), tabPacket(tab)];
    case 'last':
      return [opt(api.lastUserTab(c.tabs)?.id), vec(c.tabs, tabPacket)];
    case 'look': {
      const look = api.look(tab, c.grouped);
      const owner = c.chats[tab.ownerSessionId];
      const sharer = c.chats[tab.sharedSessionId];
      const tip = translations.has('browser.panel.agentTab') ? 'agent' : look.sharedTip ? 'shared' : 'plain';
      return [[
        ...['active', 'agentActive', 'pinned', 'suspended', 'grouped', 'host', 'draggable'].map(key => bit(look[key])),
        look.ec ? look.ec.slice('var(--engine-'.length, -1) : 'other', bit(look.live),
        look.liveTip || '-', bit(look.userTurn), look.line || '-', tip,
        bit(look.favicon), bit(look.loading), look.engine || 'other', bit(look.engine), bit(look.sharedText),
        bit(look.handoffText), bit(look.takeover), look.takeover || 'starting', bit(look.takeoverText),
        ...['permTip', 'offer', 'keep', 'dialogText', 'sound', 'muted', 'closeBlock'].map(key => bit(look[key])),
      ], [
        ...tabPacket(tab), bit(owner), owner?.engine ?? 'other', bit(sharer), sharer?.engine ?? 'other',
        ...opt(c.active), ...['host', 'offer', 'closeBlock', 'canMove', 'canMute', 'grouped'].map(key => bit(c[key])),
      ]];
    }
    case 'rows': {
      const steps = c.steps ?? [c];
      return [vec(steps, step => {
        current = step;
        const [rows, shown] = api.rows(step);
        return [
          ...vec(rows, row => [
            row.kind, hex(row.tab?.id ?? row.sessionId ?? ''), bit(row.grouped), row.n ?? 0, bit(row.perm),
          ]),
          ...vec(shown, tab => [hex(tab.id)]),
          ...vec(step.probes, id => [
            ...vec(api.groupMembers(id), tab => [hex(tab.id)]),
            ...opt(api.permission(id)?.id),
          ]),
        ];
      }), vec(steps, step => [
        ...vec(step.own, tabPacket), ...vec(step.remote, tabPacket), ...opt(step.active),
        ...vec(step.collapsed, id => [hex(id)]), ...vec(step.probes, id => [hex(id)]),
      ])];
    }
    default: throw new Error('Unknown case kind: ' + c.k);
  }
}

for (const c of JSON.parse(readFileSync(args[0], 'utf8'))) {
  const [answer, packet] = solve(c);
  const line = answer.join(' ');
  console.log([line, line, [c.k, ...packet].join(' ')].join('\t'));
}
