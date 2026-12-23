const { createWorker, OEM } = require('tesseract.js');
const fs = require('node:fs');
const { performance } = require('node:perf_hooks');
const count = Number(process.argv[3]);
const bytes = fs.readFileSync(process.argv[2]);

(async () => {
  const start = performance.now();
  const worker = await createWorker(['kor', 'eng'], OEM.LSTM_ONLY, {
    langPath: process.env.PRUV_OCR_DATA, gzip: false, cacheMethod: 'none',
  });
  const init = performance.now() - start;
  let body = '';
  const opened = performance.now();
  if (!count) {
    worker.recognize(bytes).catch(() => {});
    await new Promise(resolve => setTimeout(resolve, 30));
    const exited = require("node:events").once(worker.worker, "exit");
    const sent = performance.now();
    await worker.terminate();
    await exited;
    console.log(init, performance.now() - sent, process.resourceUsage().maxRSS);
    return;
  }
  for (let i = 0; i < count; i++) {
    const next = (await worker.recognize(bytes)).data.text;
    if (i && body !== next) throw Error("unstable text");
    body = next;
  }
  console.log(init, (performance.now() - opened) / count, process.resourceUsage().maxRSS);
  process.stdout.write(body);
  await worker.terminate();
})().catch(e => { console.error(e); process.exit(1); });
