import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { runInNewContext } from 'node:vm';
import { resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

const [, , src, ...pieces] = process.argv;
const sources = new Map();
function load(name, opts = {}) {
  if (!sources.has(name)) {
    const ts = readFileSync(resolve(src, name === 'resource-hardware' ? '../../logic/resource-hardware.ts' :
      name === 'local-model-ports' ? '../../shared/local-model-ports.ts' : name + '.ts'), 'utf8');
    const names = [];
    const js = stripTypeScriptTypes(ts.replace('constructor(private get: (id: string) => Session | undefined, private wake: () => void) {}',
      'constructor(get, wake) { this.get=get; this.wake=wake; }'))
      .replace(/import\s*\{([^}]*)\}\s*from\s*['"]([^'"]+)['"];?/g,
        (_, fields, key) => 'const {' + fields.replace(/\bas\b/g, ':') + '} = stubs[' + JSON.stringify(key) + '] ?? {};')
      .replace(/export\s+(?:async\s+)?(?:function|class|const)\s+(\w+)/g,
        (decl, key) => { names.push(key); return decl.slice(7); })
      .replace(/export\s*\{\s*\};?/g, '');
    if (/^\s*import\b/m.test(js)) throw Error('Unstubbed import '+name);
    sources.set(name, {js, names});
  }
  const {js,names} = sources.get(name);
  const process = {pid:9000, ppid:1, env:{}, platform:opts.platform ?? 'linux', arch:opts.arch ?? 'x64',
    availableMemory:()=>0,...opts.process};
  class Clock extends Date { static now() {return opts.now ?? 1790000000000;} }
  return runInNewContext(js+'\n;({'+[...names,...(opts.expose??[])].join(',')+'})',
    {process, Date:Clock, URL, AbortSignal, Buffer, stubs:opts.stubs??{}, ...opts.globals}, {filename:name+'.ts'});
}
for (const piece of pieces) {
  const seen = new Set();
  const generate = (await import(pathToFileURL(resolve(piece,'cases.mjs')))).default;
  await generate(load, (name,input,expected)=>{
    if (seen.has(name) || expected === undefined) throw Error(piece+'/'+name);
    seen.add(name);
    console.log(JSON.stringify({piece,name,input,expected}));
  });
  if (!seen.size) throw Error('No cases for '+piece);
}
