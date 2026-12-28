// A real client for the loopback test: Node's built-in WebSocket, which offers permessage-deflate.
if (typeof WebSocket !== "function") {
  console.log("node has no WebSocket");
  process.exit(77);
}

let seed = 1;
const noise = new Uint8Array(100000).map(() => (seed = (seed * 48271) % 2147483647) & 255);
const sent = ["hello", "line of text\n".repeat(2000), noise, "", "é€😀".repeat(500), "line of text\n".repeat(2000)];
const ws = new WebSocket(`ws://127.0.0.1:${process.argv[2]}/`, ["lair.web.v1"]);
ws.binaryType = "arraybuffer";
let next = 0;

const fail = (why) => {
  console.error(why);
  process.exit(1);
};
setTimeout(() => fail("timed out"), 30000).unref();

ws.onopen = () => {
  if (ws.protocol !== "lair.web.v1") fail(`protocol ${ws.protocol}`);
  if (!ws.extensions.includes("permessage-deflate")) fail(`extensions ${ws.extensions}`);
  for (const m of sent) ws.send(m);
};
ws.onmessage = ({ data }) => {
  const want = sent[next++];
  const same = typeof want === "string"
    ? data === want
    : data instanceof ArrayBuffer && Buffer.from(data).equals(Buffer.from(want));
  if (!same) fail(`message ${next - 1} differs`);
  if (next === sent.length) ws.close(1000, "done");
};
ws.onclose = ({ code }) => {
  if (code !== 1000 || next !== sent.length) fail(`closed ${code} after ${next} messages`);
  process.exit(0);
};
