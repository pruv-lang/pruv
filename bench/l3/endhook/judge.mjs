import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';

// Drives the exact claude-session-end-hooks.ts source (lines 9-81 at the pinned commit, with stand-ins for the imports and
// a fake file system) and maps what it does to the facts and codes of root.pruv.
const [lair, casesPath] = process.argv.slice(2);
const PLATFORMS = ['darwin', 'win32', 'linux', 'freebsd', 'aix'];
const MANAGED = ['/Library/Application Support/ClaudeCode/managed-settings.json', 'C:\\Program Files\\ClaudeCode\\managed-settings.json', '/etc/claude-code/managed-settings.json'];
const modules = new Map();

async function load(platform) {
  if (!modules.has(platform)) {
    globalThis.__platform = platform;
    modules.set(platform, await import(pathToFileURL(join(lair, 'lair.ts')).href + '?p=' + platform));
  }
  return modules.get(platform);
}
const oracle = await load('linux');

function fsWith(files) {
  globalThis.__fs = (path) => {
    if (files.has(path)) return files.get(path);
    throw Object.assign(new Error('ENOENT'), { code: 'ENOENT' });
  };
}

const listOf = (shape) => [undefined, [], [1], 'x', {}][shape];
const lenOf = (shape) => shape === 1 ? 0 : shape === 2 ? 1 : -1;
const unhex = (t) => t === '-' ? '' : Buffer.from(t, 'hex').toString('utf8');

async function one(line) {
  const [tag, ...words] = line.split(' ');
  const n = words.map(Number);
  switch (tag) {
    case 'H': { // body shape, hooks shape, SessionEnd shape inside hooks, SessionEnd shape inside body
      const [bodyShape, hooksShape, hooksList, bodyList] = n;
      let value;
      if (bodyShape === 4) {
        const hooks = [undefined, null, [], 'x', hooksList ? { SessionEnd: listOf(hooksList) } : {}][hooksShape];
        value = { ...(hooksShape ? { hooks } : {}), ...(bodyList ? { SessionEnd: listOf(bodyList) } : {}) };
      } else value = [undefined, null, [], 5][bodyShape];
      return Number(oracle.declaresSessionEnd(value));
    }
    case 'E': { // (id, on) pairs, each its own setting; on 1 true, 0 false, 2 something else
      const settings = [];
      for (let i = 0; i < n.length; i += 2) settings.push({ enabledPlugins: { ['p' + n[i]]: [false, true, 'yes'][n[i + 1]] } });
      const installed = { plugins: Object.fromEntries([0, 1, 2, 3, 4].map(i => ['p' + i, [{ installPath: '/i/p' + i }]])) };
      fsWith(new Map([['/c/plugins/installed_plugins.json', JSON.stringify(installed)]]));
      const members = (await oracle.enabledPluginPaths(settings, '/c')).map(path => path.slice(4));
      fsWith(new Map([['/c/plugins/installed_plugins.json', '{bad']]));
      const empty = await oracle.enabledPluginPaths(settings, '/c').then(() => 0, () => 1);
      return members.join(',') + '|' + empty;
    }
    case 'P': { // win32, hex of the path
      globalThis.__win32 = n[0] === 1;
      const path = unhex(words[1]);
      fsWith(new Map([['/c/plugins/installed_plugins.json', JSON.stringify({ plugins: { a: [{ installPath: path }] } })]]));
      return (await oracle.enabledPluginPaths([{ enabledPlugins: { a: true } }], '/c')).length;
    }
    case 'M': { // platform code
      const module = await load(PLATFORMS[n[0]]);
      return MANAGED.indexOf(module.MANAGED_SETTINGS);
    }
    case 'V': { // settings_err, disable_all, any_declares, plugin scenario
      const [settingsErr, disableAll, anyDeclares, scenario] = n;
      const declares = JSON.stringify({ SessionEnd: [1] });
      const files = new Map();
      files.set('/c/settings.json', settingsErr ? '{bad' : '{}');
      files.set('/p/.claude/settings.json', disableAll ? '{"disableAllHooks":true}' : '{}');
      const local = {};
      if (anyDeclares) local.hooks = { SessionEnd: [1] };
      if (scenario !== 0) local.enabledPlugins = { a: true };
      files.set('/p/.claude/settings.local.json', JSON.stringify(local));
      if (scenario !== 6) files.set('/c/plugins/installed_plugins.json', JSON.stringify({ plugins: { a: [{ installPath: scenario === 11 ? 'x' : '/x' }] } }));
      const hooksFile = { 1: '{}', 2: declares, 5: '{bad' }[scenario];
      if (hooksFile !== undefined) files.set('/x/hooks/hooks.json', hooksFile);
      const manifest = { 3: '{"hooks":{"SessionEnd":[1]}}', 4: '{"hooks":"h.json"}', 7: '{"hooks":"h.json"}', 8: '{bad', 9: '{"hooks":{}}', 10: '{"hooks":[1]}' }[scenario];
      if (manifest !== undefined) files.set('/x/.claude-plugin/plugin.json', manifest);
      if (scenario === 4) files.set('/x/h.json', declares);
      fsWith(files);
      return Number(await oracle.claudeHasSessionEndHook('/c', '/p'));
    }
    default:
      throw new Error('unknown case ' + line);
  }
}

for (const line of readFileSync(casesPath, 'utf8').trimEnd().split('\n')) {
  console.log(await one(line));
}
