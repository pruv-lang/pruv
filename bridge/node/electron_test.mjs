// Runs test.mjs inside the Electron main process, so the same Node-API module and the same expectations are
// checked under Electron's embedded Node. Usage (ELECTRON_RUN_AS_NODE must be unset):
//   electron bridge/node/electron_test.mjs [--cases N] [--seed S]
// Linux CI: xvfb-run -a electron --no-sandbox bridge/node/electron_test.mjs
// Exit code is test.mjs's (0 = all native results match the oracles), or 1 if loading fails.
import { app } from 'electron';
import { fileURLToPath, pathToFileURL } from 'node:url';
import path from 'node:path';

const fail = (msg) => {
  console.error(`electron_test: ${msg}`);
  app.exit(1);
};

if (!process.versions.electron || process.env.ELECTRON_RUN_AS_NODE) {
  console.error('electron_test: must run in the Electron main process with ELECTRON_RUN_AS_NODE unset');
  process.exit(1);
}

app.whenReady().then(async () => {
  console.log(JSON.stringify({
    electron: process.versions.electron,
    node: process.versions.node,
    napi: process.versions.napi,
    modules: process.versions.modules,
    platform: process.platform,
    arch: process.arch,
  }));
  const dir = path.dirname(fileURLToPath(import.meta.url));
  // test.mjs ends with process.exit(code). Electron's process.exit only schedules a quit, so capture the code and
  // exit with it once the import settles.
  let code = null;
  process.exit = (c) => {
    code = c ?? 0;
    throw Object.assign(new Error('exit'), { exitCode: code });
  };
  try {
    await import(pathToFileURL(path.join(dir, 'test.mjs')).href);
    if (code === null) return fail('test.mjs returned without exiting');
    app.exit(code);
  } catch (e) {
    if (code !== null) return app.exit(code);
    fail(e && e.stack ? e.stack : String(e));
  }
}, (e) => fail(String(e)));
