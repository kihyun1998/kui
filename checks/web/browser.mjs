import { spawn } from 'node:child_process';
import fs from 'node:fs';
import http from 'node:http';
import os from 'node:os';
import path from 'node:path';

const root = path.resolve(import.meta.dirname, '../..');
const chrome = process.env.CHROME ?? '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome';
const types = { html: 'text/html; charset=utf-8', js: 'text/javascript', wasm: 'application/wasm' };
export const TAB = ['Tab', 9];
export const ENTER = ['Enter', 13, '\r'];
export const SPACE = [' ', 32, ' '];
export const ESCAPE = ['Escape', 27];
export const sleep = (ms) => new Promise((done) => setTimeout(done, ms));

function serve(folder) {
  const server = http.createServer((request, response) => {
    const file = path.join(folder, request.url === '/' ? 'index.html' : path.basename(request.url));
    if (!fs.existsSync(file)) return response.writeHead(404).end();
    response.writeHead(200, { 'content-type': types[file.split('.').pop()] }).end(fs.readFileSync(file));
  });
  return new Promise((done) => server.listen(0, '127.0.0.1', () => done(server)));
}

async function connect(profile) {
  const file = path.join(profile, 'DevToolsActivePort');
  for (let i = 0; i < 300; i++) {
    await sleep(100);
    if (!fs.existsSync(file)) continue;
    const port = fs.readFileSync(file, 'utf8').split('\n')[0];
    const pages = await fetch(`http://127.0.0.1:${port}/json`).then((r) => r.json()).catch(() => []);
    const page = pages.find((p) => p.type === 'page');
    if (page) return page.webSocketDebuggerUrl;
  }
  throw new Error('Chrome did not start');
}

/** Opens a built example in headless Chrome, runs `body` on it and exits with 1 if a check failed. */
export async function check(example, { width, height, seconds = 50 }, body) {
  const server = await serve(path.join(root, 'target/web', example));
  const profile = fs.mkdtempSync(path.join(os.tmpdir(), 'kui-check-'));
  const shots = path.join(root, 'target/checks');
  fs.mkdirSync(shots, { recursive: true });
  const drawing = process.platform === 'darwin'
    ? ['--use-angle=metal', '--enable-gpu']
    : ['--use-gl=angle', '--use-angle=swiftshader', '--enable-unsafe-swiftshader', '--ignore-gpu-blocklist'];
  const flags = ['--headless=new', '--no-first-run', '--remote-debugging-port=0', `--user-data-dir=${profile}`, ...drawing];
  const browser = spawn(chrome, [...flags, 'about:blank'], { stdio: 'ignore' });
  let failed = 0;
  const finish = async () => {
    const closed = new Promise((done) => browser.once('exit', done));
    browser.kill();
    await closed;
    fs.rmSync(profile, { recursive: true, force: true, maxRetries: 5, retryDelay: 100 });
    process.exit(failed ? 1 : 0);
  };
  setTimeout(() => {
    console.log(`FAIL ${example}: still running after ${seconds} seconds`);
    failed++;
    finish();
  }, seconds * 1000);

  try {
    const socket = new WebSocket(await connect(profile));
    await new Promise((done) => { socket.onopen = done; });
    const waiting = new Map();
    const errors = [];
    let last = 0;
    socket.onmessage = ({ data }) => {
      const message = JSON.parse(data);
      if (message.id) {
        waiting.get(message.id)(message.result ?? message);
        waiting.delete(message.id);
      } else if (/exceptionThrown|entryAdded/.test(message.method)) {
        errors.push(JSON.stringify(message.params).slice(0, 500));
      }
    };
    const send = (method, params = {}) => new Promise((done) => {
      waiting.set(++last, done);
      socket.send(JSON.stringify({ id: last, method, params }));
    });
    const run = async (expression) => {
      const { result, exceptionDetails } = await send('Runtime.evaluate', { expression, returnByValue: true, awaitPromise: true });
      if (exceptionDetails) throw new Error(`${exceptionDetails.exception?.description}\nin ${expression}`);
      return result.value;
    };
    const settled = async () => {
      await sleep(150);
      await run('new Promise((done) => nativeFrame(() => nativeFrame(done)))');
    };
    const ok = (name, value, wanted = true) => {
      const same = JSON.stringify(value) === JSON.stringify(wanted);
      if (!same) failed++;
      console.log(`${same ? 'ok  ' : 'FAIL'} ${example}: ${name}${same ? '' : ` is ${JSON.stringify(value)}, not ${JSON.stringify(wanted)}`}`);
    };
    const mouse = (type, x, y, more = {}) => send('Input.dispatchMouseEvent', { type, x, y, button: 'left', buttons: 1, clickCount: 1, ...more });
    const page = {
      send,
      run,
      ok,
      mouse,
      hover: (x, y) => mouse('mouseMoved', x, y, { button: 'none', buttons: 0 }),
      async click(x, y, count = 1) {
        await page.hover(x, y);
        for (let clickCount = 1; clickCount <= count; clickCount++) {
          await mouse('mousePressed', x, y, { clickCount });
          await mouse('mouseReleased', x, y, { clickCount });
        }
        await settled();
      },
      async rightClick(x, y) {
        for (const type of ['mousePressed', 'mouseReleased']) await mouse(type, x, y, { button: 'right', buttons: 2 });
        await settled();
      },
      async drag({ x, cy }, from, to) {
        await page.hover(x + from, cy);
        await mouse('mousePressed', x + from, cy);
        for (let i = 1; i <= 5; i++) await mouse('mouseMoved', x + from + ((to - from) * i) / 5, cy);
        await sleep(150);
        return () => mouse('mouseReleased', x + to, cy).then(() => sleep(150));
      },
      async key(key, keyCode, text, { autoRepeat = false, modifiers = 0 } = {}) {
        const event = { key, code: key, windowsVirtualKeyCode: keyCode, modifiers };
        await send('Input.dispatchKeyEvent', { type: 'keyDown', text, autoRepeat, ...event });
        await send('Input.dispatchKeyEvent', { type: 'keyUp', ...event });
        await settled();
      },
      async type(text) {
        for (const key of text) await page.key(key, key.toUpperCase().charCodeAt(0), key);
      },
      async edit(command) {
        const mac = process.platform === 'darwin';
        const event = { key: 'z', code: 'KeyZ', windowsVirtualKeyCode: 90, modifiers: (mac ? 4 : 2) | (command === 'redo' ? 8 : 0) };
        await send('Input.dispatchKeyEvent', { type: 'rawKeyDown', commands: [command], ...event });
        await send('Input.dispatchKeyEvent', { type: 'keyUp', ...event });
        await settled();
      },
      /** Holds Enter down until it has repeated three times. */
      async holdEnter() {
        const event = { key: 'Enter', code: 'Enter', windowsVirtualKeyCode: 13 };
        for (const autoRepeat of [false, true, true, true]) await send('Input.dispatchKeyEvent', { type: 'keyDown', text: '\r', autoRepeat, ...event });
        await send('Input.dispatchKeyEvent', { type: 'keyUp', ...event });
        await settled();
      },
      async compose(text) {
        await send('Input.imeSetComposition', { text, selectionStart: text.length, selectionEnd: text.length });
        await settled();
      },
      async insert(text) {
        await send('Input.insertText', { text });
        await settled();
      },
      box: (element) => run(`(() => { const r = (${element}).getBoundingClientRect(); return { x: r.x, y: r.y, w: r.width, h: r.height, cx: r.x + r.width / 2, cy: r.y + r.height / 2 } })()`),
      button: (label, n = 0) => `[...document.querySelectorAll('main button')].filter((b) => b.textContent === '${label}')[${n}]`,
      control: (role, name) => `[...document.querySelectorAll('main [role=${role}]')].find((e) => e.textContent === '${name}')`,
      shows: (text) => run(`[...document.querySelectorAll('main span')].some((e) => e.textContent === '${text}')`),
      focus: (element) => run(`(${element}).focus()`).then(() => sleep(150)),
      settle: () => sleep(700),
      async press(element) {
        const { cx, cy } = await page.box(element);
        await page.click(cx, cy);
      },
      /** The names of what Chrome exposes with `role`, each with its `state` if one is asked for. */
      async named(role, state) {
        const { nodes } = await send('Accessibility.getFullAXTree');
        const found = nodes.filter((n) => !n.ignored && n.role?.value === role);
        return found.map((n) => (state ? [n.name.value, String(n.properties.find((p) => p.name === state)?.value.value)] : n.name.value));
      },
      chosenTabs: async () => (await page.named('tab', 'selected')).filter(([, selected]) => selected === 'true').map(([name]) => name),
      async framesDuring(ms) {
        await run(`(() => { window.realFrame ??= requestAnimationFrame; window.frames_ = 0; window.requestAnimationFrame = (f) => { window.frames_++; return realFrame(f) } })()`);
        await sleep(ms);
        return run('window.frames_');
      },
      resize: (width, height) => send('Emulation.setDeviceMetricsOverride', { width, height, deviceScaleFactor: 2, mobile: false }),
      async shot(name) {
        const { data } = await send('Page.captureScreenshot');
        fs.writeFileSync(path.join(shots, `${example}-${name}.png`), Buffer.from(data, 'base64'));
      },
    };
    for (const domain of ['Runtime', 'Log', 'Page', 'Performance']) await send(`${domain}.enable`);
    await page.resize(width, height);
    await send('Page.addScriptToEvaluateOnNewDocument', { source: 'window.nativeFrame = requestAnimationFrame' });
    await send('Page.navigate', { url: `http://127.0.0.1:${server.address().port}/` });
    for (let i = 0; i < 100 && !(await run(`!!document.querySelector('main [data-id]')`)); i++) await sleep(100);
    await sleep(500);
    await body(page);
    ok('no errors in the console', errors, []);
  } catch (error) {
    failed++;
    console.log(`FAIL ${example}: ${error.stack}`);
  }
  await finish();
}
