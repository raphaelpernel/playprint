// Drives the page of a validation build through the WebView2 debugging port.
// The port exists only when the validation script asks for it at launch.
//   node scripts/page.mjs <port> eval "<expression>"
//   node scripts/page.mjs <port> shot <file.png>
// Never waits for ever: after a while it fails, and says what still answers.
import { writeFileSync } from "node:fs";
import { URL } from "node:url";

const [port, action, argument] = process.argv.slice(2);
/** The page of the app, and no other. */
const origin = process.env.PLAYPRINT_PAGE_ORIGIN ?? "http://tauri.localhost";
const patience = Number(process.env.PLAYPRINT_PAGE_PATIENCE_MS ?? 20_000);

function within(ms, promise) {
  let timer;
  const late = new Promise((_, reject) => {
    timer = setTimeout(() => reject(new Error("no answer")), ms);
  });
  return Promise.race([promise, late]).finally(() => clearTimeout(timer));
}

/** Only this PC answers, itself: no redirection is followed. */
const list = () => fetch(`http://127.0.0.1:${port}/json`, { redirect: "error" });

/** Where the page listens: on this very port. */
function socketOf(page) {
  const { protocol, host } = new URL(page.webSocketDebuggerUrl);
  if (protocol !== "ws:" || host !== `127.0.0.1:${port}`) throw new Error("Another place.");
  return page.webSocketDebuggerUrl;
}

async function findPage() {
  for (let attempt = 0; attempt < 60; attempt++) {
    try {
      const pages = await (await list()).json();
      const page = pages.find(({ type, url }) => type === "page" && new URL(url).origin === origin);
      if (page) return socketOf(page);
    } catch {
      // Not listening yet, or not the page of the app.
    }
    await new Promise((resolve) => setTimeout(resolve, 250));
  }
  throw new Error("The page did not answer.");
}

async function ask(method, params) {
  const socket = new WebSocket(await findPage());
  try {
    return await new Promise((resolve, reject) => {
      socket.onopen = () =>
        socket.send(JSON.stringify({ id: 1, method, params }));
      socket.onmessage = (event) => resolve(JSON.parse(event.data));
      socket.onerror = () => reject(new Error("The page refused."));
      socket.onclose = () => reject(new Error("The page closed."));
    });
  } finally {
    socket.close();
  }
}

const evaluate = (expression) => [
  "Runtime.evaluate",
  { expression, awaitPromise: true, returnByValue: true, userGesture: true },
];

// Which part is stuck: the port, the page, or the commands of the app.
async function whatAnswers() {
  const command = (name) =>
    `window.__TAURI_INTERNALS__.invoke('${name}').then(() => 'answers', () => 'refuses')`;
  const steps = {
    port: async () => (await list()).status,
    page: () =>
      ask(...evaluate("document.readyState + ' ' + document.visibilityState")),
    // Without the data of the tracker, then with it.
    startup: () => ask(...evaluate(command("startup"))),
    overview: () => ask(...evaluate(command("overview"))),
  };
  const said = await Promise.all(
    Object.entries(steps).map(async ([name, step]) => {
      try {
        const answer = await within(3_000, step());
        return `${name}: ${answer.result?.result?.value ?? (typeof answer === "number" ? answer : "error")}`;
      } catch (error) {
        return `${name}: ${error.message}`;
      }
    }),
  );
  return said.join(", ");
}

const request =
  action === "shot"
    ? ["Page.captureScreenshot", { captureBeyondViewport: true }]
    : evaluate(argument);
try {
  const answer = await within(patience, ask(...request));
  if (answer.error || answer.result.exceptionDetails) {
    console.error(
      JSON.stringify(answer.error ?? answer.result.exceptionDetails),
    );
    process.exitCode = 1;
  } else if (action === "shot") {
    writeFileSync(argument, Buffer.from(answer.result.data, "base64"));
  } else {
    console.log(JSON.stringify(answer.result.result.value ?? null));
  }
} catch (error) {
  const late = error.message === "no answer";
  // On the normal output: that is what the scripts read.
  console.log(late ? `no answer; ${await whatAnswers()}` : error.message);
  // A request still waiting would keep this process alive.
  process.exit(late ? 3 : 1);
}
