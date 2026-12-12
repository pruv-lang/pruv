// Run the checkout's unmodified TypeScript. Observe codec errors before
// shrinkJpeg catches them so an unchanged image is distinct from a fallback.
const fs = require('node:fs');
const path = require('node:path');
const { createRequire } = require('node:module');
const [checkout, input, output] = process.argv.slice(2);
const fromLair = createRequire(path.join(checkout, 'package.json'));
const codec = fromLair('jpeg-js');
const decode = codec.decode;
let error, decoded = false;
codec.decode = (...args) => {
  try {
    const image = decode(...args);
    decoded = true;
    return image;
  } catch (e) {
    error = String(e);
    throw e;
  }
};
const source = fs.readFileSync(path.join(checkout, 'src/documents/image-shrink.ts'), 'utf8');
const { code } = fromLair('esbuild').transformSync(source, {
  loader: 'ts', format: 'cjs', target: 'node24',
});
const ts = { exports: {} };
new Function('require', 'module', 'exports', code)(fromLair, ts, ts.exports);
const bytes = fs.readFileSync(input);
const start = performance.now();
const result = ts.exports.shrinkJpeg(bytes);
const ms = performance.now() - start;
const rss = process.resourceUsage().maxRSS / 1024;
const status = result ? 'encoded' : error ? 'decode' : decoded ? 'unchanged' : 'not_jpeg';
if (result) fs.writeFileSync(output, result);
console.log(JSON.stringify({ ms, rss, status, error }));
