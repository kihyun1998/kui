import { check, sleep } from './browser.mjs';

const ACCENT = [37, 99, 235];
const QUESTION = '움직이며 열리고 닫힙니다';

await check('motion', { width: 560, height: 640 }, async (page) => {
  const { run, ok, button, shows, send } = page;
  await run(`(() => {
    const gl = document.querySelector('canvas').getContext('webgl2');
    const real = requestAnimationFrame;
    window.requestAnimationFrame = (draw) => real((now) => {
      draw(now);
      window.drawnAt = performance.now();
      if (!window.strip) return;
      const [x, y, w] = strip.map((v) => Math.round(v * devicePixelRatio));
      const row = new Uint8Array(w * 4);
      gl.readPixels(x, gl.drawingBufferHeight - 1 - y, w, 1, gl.RGBA, gl.UNSIGNED_BYTE, row);
      shots.push({ row: [...row], asked: document.querySelector('main').textContent.includes('${QUESTION}') });
    });
    window.still = async () => {
      window.drawnAt = performance.now();
      while (performance.now() - drawnAt < 150) await new Promise((done) => setTimeout(done, 20));
    };
  })()`);
  const settle = () => run('still()');
  await settle();

  const film = async (x, y, w, act) => {
    await run(`window.shots = []; window.strip = [${x}, ${y}, ${w}]`);
    await act();
    await settle();
    const shots = await run('window.strip = null, window.shots');
    const pixels = (row) => Array.from({ length: row.length / 4 }, (_, i) => row.slice(i * 4, i * 4 + 3));
    return shots.map(({ row, asked }) => Object.assign(pixels(row), { asked }));
  };
  const same = (a, b) => a.every((v, i) => Math.abs(v - b[i]) < 6);
  const first = (row, color) => row.findIndex((pixel) => same(pixel, color)) / 2;
  const between = (values, a, b) => new Set(values.filter((v) => v > Math.min(a, b) && v < Math.max(a, b))).size;

  const toggle = await page.box(button('스위치'));
  const track = [toggle.x + toggle.w + 16, toggle.cy, 52];
  const knobs = async (act) => (await film(...track, act)).map((row) => first(row, [255, 255, 255]));
  const on = await knobs(() => page.press(button('스위치')));
  ok('the knob of the switch moves over many frames', [on[0] < 6, Math.abs(on.at(-1) - 28) <= 1, between(on, 6, 26) >= 4], [true, true, true]);
  await page.shot('switch');

  const [tab, third] = [await page.box(button('오늘')), await page.box(button('이번 달'))];
  const lines = (await film(tab.x, tab.y + tab.h + 7.5, third.x + third.w - tab.x, () => page.press(button('이번 달')))).map((row) => first(row, ACCENT));
  ok('the line under the tabs moves to the third', [lines[0], Math.abs(lines.at(-1) - (third.x - tab.x)) <= 0.5, between(lines, 5, 230) >= 5], [0, true, true]);

  const before = await page.box(button('대화상자 열기'));
  await page.press(button('펼치기'));
  await settle();
  await page.shot('open');
  ok('the buttons below make room', (await page.box(button('대화상자 열기'))).y > before.y + 20);

  const corner = [2, 2, 1];
  await page.press(button('대화상자 열기'));
  await settle();
  await page.shot('dialog');
  const closing = await film(...corner, () => page.key('Escape', 27));
  const fading = closing.filter((row) => row[0][0] > closing[0][0][0] && row[0][0] < 246);
  ok('a closed dialog fades', [closing.at(-1)[0][0], new Set(fading.map(String)).size >= 3], [246, true]);
  ok('a screen reader does not see it while it does', fading.every((row) => !row.asked));
  ok('the keyboard is back at the button', await run('document.activeElement.textContent'), '대화상자 열기');

  for (let i = 0; i < 3; i++) await page.press(button('알림 보내기'));
  await settle();
  await page.shot('toasts');
  const middle = await page.box(button('닫기', 1));
  const toast = middle.x - 60;
  const gone = await film(toast, middle.y + 1, 100, () => page.press(button('닫기', 1)));
  ok('closing the middle toast leaves two', [await shows('알림 2'), await run(`[...document.querySelectorAll('main span')].filter((e) => /^알림 /.test(e.textContent)).length`)], [false, 2]);
  ok('it goes over several frames', new Set(gone.map(String)).size >= 4);
  await page.shot('two-toasts');
  ok('frames once everything has settled', await page.framesDuring(600), 0);

  await send('Emulation.setEmulatedMedia', { features: [{ name: 'prefers-reduced-motion', value: 'reduce' }] });
  await sleep(100);
  const reduced = await knobs(() => page.press(button('스위치')));
  ok('with reduced motion the knob is only ever at one end or the other', [reduced.length > 0, reduced.every((x) => x === on[0] || x === on.at(-1)), reduced.at(-1)], [true, true, on[0]]);
  await send('Emulation.setEmulatedMedia', { features: [] });
  await sleep(100);
  const again = await knobs(() => page.press(button('스위치')));
  ok('and it moves again when that is turned off', between(again, 6, 26) >= 4);
});
