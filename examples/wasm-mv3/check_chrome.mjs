// Loads this folder as an unpacked extension in headless Chrome (CDP Extensions.loadUnpacked over
// --remote-debugging-pipe; branded Chrome ignores --load-extension) and prints the demo page result.
// Usage: node examples/wasm-mv3/check_chrome.mjs <absolute extension dir> <fresh profile dir>   (env CHROME = binary)
import { spawn } from 'node:child_process';
const [ext, profile] = process.argv.slice(2);
const chrome = spawn(process.env.CHROME || '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome', [
  '--headless=new', `--user-data-dir=${profile}`, '--no-first-run', '--remote-debugging-pipe',
  '--enable-unsafe-extension-debugging', 'about:blank'], { stdio: ['ignore', 'ignore', 'ignore', 'pipe', 'pipe'] });
const w = chrome.stdio[3], r = chrome.stdio[4];
let id = 0, buf = '';
const pending = new Map(), events = [];
r.on('data', d => {
  buf += d.toString();
  let i;
  while ((i = buf.indexOf('\0')) >= 0) {
    const m = JSON.parse(buf.slice(0, i)); buf = buf.slice(i + 1);
    if (m.id && pending.has(m.id)) { pending.get(m.id)(m); pending.delete(m.id); } else events.push(m);
  }
});
const send = (method, params = {}, sessionId) => new Promise(res => {
  const m = { id: ++id, method, params }; if (sessionId) m.sessionId = sessionId;
  pending.set(m.id, res); w.write(JSON.stringify(m) + '\0');
});
const done = (code, msg) => { console.log(msg); chrome.kill(); process.exit(code); };
setTimeout(() => done(2, 'timeout'), 40000);
const lr = await send('Extensions.loadUnpacked', { path: ext });
if (lr.error) done(1, 'loadUnpacked: ' + JSON.stringify(lr.error));
const extId = lr.result.id;
console.log('extension id', extId);
const t = await send('Target.createTarget', { url: `chrome-extension://${extId}/demo.html` });
const at = await send('Target.attachToTarget', { targetId: t.result.targetId, flatten: true });
const sid = at.result.sessionId;
for (let k = 0; k < 50; k++) {
  const v = await send('Runtime.evaluate', { expression: 'document.title + "\\n" + document.getElementById("out").textContent', returnByValue: true }, sid);
  const s = v.result && v.result.result && v.result.result.value;
  if (s && (s.startsWith('ok') || s.startsWith('error'))) done(s.startsWith('ok') ? 0 : 1, s);
  await new Promise(r => setTimeout(r, 300));
}
done(1, 'no result');
