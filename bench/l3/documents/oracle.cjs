// Load the archived source only, letting Node strip types and resolve TS imports.
const fs = require('node:fs');
const path = require('node:path');
const {stripTypeScriptTypes} = require('node:module');
const {createInterface} = require('node:readline');
const [dir, piece] = process.argv.slice(2);
const load = name => require(path.join(dir, name + '.ts'));
require.extensions['.ts'] = (m, file) => {
  const src = stripTypeScriptTypes(fs.readFileSync(file, 'utf8'));
  m._compile(src, file);
};
const api = load(piece);
async function oracle(c) {
  switch (piece) {
    case 'zip': {
      const n = api.zipUncompressedTotal(Buffer.from(c.hex, 'hex'));
      return n === Infinity ? 'Infinity' : n;
    }
    case 'decode': {
      const b = Buffer.from(c.hex, 'hex');
      return [api.decodeBytes(b),api.looksBinary(b)];
    }
    default: throw Error(piece);
  }
}
(async () => {
  for await (const line of createInterface({input:process.stdin}))
    console.log(JSON.stringify(await oracle(JSON.parse(line))));
})();
