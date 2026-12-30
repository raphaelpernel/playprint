// Drives the page of a validation build through the WebView2 debugging port.
// The port exists only when the validation script asks for it at launch.
//   node scripts/page.mjs <port> eval "<expression>"
//   node scripts/page.mjs <port> shot <file.png>
import { writeFileSync } from "node:fs";

const [port, action, argument] = process.argv.slice(2);

async function findPage() {
  for (let attempt = 0; attempt < 60; attempt++) {
    try {
      const pages = await (await fetch(`http://127.0.0.1:${port}/json`)).json();
      const page = pages.find((candidate) => candidate.type === "page");
      if (page) return page.webSocketDebuggerUrl;
    } catch {
      // Not listening yet.
    }
    await new Promise((resolve) => setTimeout(resolve, 250));
  }
  throw new Error("The page did not answer.");
}

const socket = new WebSocket(await findPage());
await new Promise((resolve, reject) => {
  socket.onopen = resolve;
  socket.onerror = reject;
});
const [method, params] =
  action === "shot"
    ? ["Page.captureScreenshot", { captureBeyondViewport: true }]
    : [
        "Runtime.evaluate",
        {
          expression: argument,
          awaitPromise: true,
          returnByValue: true,
          userGesture: true,
        },
      ];
const answer = await new Promise((resolve) => {
  socket.onmessage = (event) => resolve(JSON.parse(event.data));
  socket.send(JSON.stringify({ id: 1, method, params }));
});
socket.close();
if (answer.error || answer.result.exceptionDetails) {
  console.error(JSON.stringify(answer.error ?? answer.result.exceptionDetails));
  process.exitCode = 1;
} else if (action === "shot") {
  writeFileSync(argument, Buffer.from(answer.result.data, "base64"));
} else {
  console.log(JSON.stringify(answer.result.result.value ?? null));
}
