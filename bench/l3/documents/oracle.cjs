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
    case 'chunker': {
      const s=c.lines.join('\n'), n=c.limit, ocr=c.ocr?{confidence:57.5,blurry:true}:undefined;
      return [api.splitText(s,n),api.chunkPage(7,s,n,ocr),api.chunkImage(s,n,ocr),
              api.chunkLines(c.lines,n),api.chunkBlocks(c.lines.map((text,i)=>({n:3*i+2,text})),n)];
    }
    case 'search': {
      const bytes=api.buildIndex(c.texts).toString('utf8');
      return [api.needsCodePointIndex(c.legacy),api.tokenize(c.query),bytes,
        [...api.scoreIndex(JSON.parse(bytes),c.query)].map(([n,v])=>[n,Math.round(v*1e10)])];
    }
    case 'png': {
      const out=api.encodePng({width:c.w,height:c.h,kind:c.k,data:Buffer.from(c.hex,'hex')},c.cap);
      return out?.toString('hex') ?? '';
    }
    default: throw Error(piece);
  }
}
(async () => {
  for await (const line of createInterface({input:process.stdin}))
    console.log(JSON.stringify(await oracle(JSON.parse(line))));
})();
