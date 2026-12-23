import { app } from 'electron';
import { main } from './check.mjs';

app.whenReady().then(() => {
  app.exit(main());
}).catch(error => {
  console.error(error);
  app.exit(2);
});
