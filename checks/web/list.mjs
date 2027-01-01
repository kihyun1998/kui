import { check, sleep } from './browser.mjs';

const ROWS = 10_000;
const ROW_HEIGHT = 72;
const ROW_PADDING = 12;

await check('list', { width: 560, height: 640 }, async (page) => {
  const { run, ok, button, shows, send } = page;
  const area = `document.querySelector('main .scroll')`;
  const dialog = `document.querySelector('[role=dialog]')`;
  const question = (n) => shows(`편지 ${n}을(를) 지울까요?`);
  ok('few elements', await run(`document.querySelectorAll('main *').length < 50`));
  ok('height of all rows', await run(`${area}.scrollHeight`), ROWS * ROW_HEIGHT);

  const work = async () => Object.fromEntries((await send('Performance.getMetrics')).metrics.map((m) => [m.name, m.value]));
  await run(`window.gaps = []; window.timing = true; (function next(before) { requestAnimationFrame((now) => { if (before) gaps.push(now - before); if (timing) next(now) }) })(0)`);
  const before = await work();
  await send('Input.synthesizeScrollGesture', { x: 250, y: 350, yDistance: -24000, speed: 6000, gestureSourceType: 'mouse' });
  const after = await work();
  await run('timing = false');
  const gaps = (await run('gaps')).slice(2).sort((a, b) => a - b);
  const fps = (1000 * gaps.length) / gaps.reduce((a, b) => a + b, 0);
  const task = ((after.TaskDuration - before.TaskDuration) * 1000) / gaps.length;
  console.log(`     list: ${gaps.length} frames, ${fps.toFixed(1)} fps, longest gap ${gaps.at(-1).toFixed(1)} ms, main thread ${task.toFixed(2)} ms a frame`);
  if (process.env.GITHUB_ACTIONS) console.log('     list: the frame rate is not judged on a GitHub runner, which has no graphics card');
  else ok('scrolling keeps up with the display', fps > 58);

  await sleep(200);
  const top = await run(`${area}.scrollTop`);
  const row = Math.ceil(top / ROW_HEIGHT) + 3;
  ok(`row ${row} is in view`, await shows(`편지 ${row}`));
  const text = await page.box(`[...document.querySelectorAll('main span')].find((e) => e.textContent === '편지 ${row}')`);
  const view = await page.box(area);
  ok('its text element sits on its row', Math.abs(text.y - (view.y + (row - 1) * ROW_HEIGHT - top + ROW_PADDING)) < 8);
  const edge = await page.box(button('지우기', 3));
  ok('the button of a row ends at the right edge', Math.abs(edge.x + edge.w - (view.x + view.w - ROW_PADDING)) < 0.1);
  await page.shot('middle');

  await run(`${area}.scrollTop = 0`);
  await sleep(200);
  const bar = view.x + view.w - 5;
  await page.hover(bar, view.y + 10);
  await page.mouse('mousePressed', bar, view.y + 10);
  await page.mouse('mouseMoved', bar - 60, view.y + view.h + 50);
  await sleep(200);
  await page.mouse('mouseReleased', bar - 60, view.y + view.h + 50);
  await sleep(200);
  ok('dragging the scrollbar reaches the end and selects nothing', [await shows(`편지 ${ROWS}`), await run('getSelection().toString()')], [true, '']);
  await page.shot('end');
  await run(`${area}.scrollTop = 0`);
  await sleep(250);

  const focused = () => run('document.activeElement.textContent');
  await page.press(button('지우기', 1));
  await sleep(400);
  await page.shot('dialog');
  ok('the dialog opens with the keyboard inside', [await question(2), await run(`${dialog}.contains(document.activeElement)`)], [true, true]);
  await page.key('Tab', 9);
  ok('Tab goes to its next button', await focused(), '취소');
  await page.key('Tab', 9);
  await page.key('Tab', 9);
  ok('Tab never reaches the page behind', await run(`document.activeElement === document.body || ${dialog}.contains(document.activeElement)`));
  await page.key('Escape', 27);
  ok('Escape closes it and gives the keyboard back', [await question(2), await focused()], [false, '지우기']);
  await page.press(button('지우기', 1));
  await page.press(`${dialog}.querySelector('button')`);
  ok('its button deletes the letter', await shows(`받은 편지 ${ROWS - 1}통`));

  await page.press(button('메뉴'));
  await sleep(400);
  await page.shot('menu');
  ok('the menu opens', await run(`!!(${button('어둡게 보기')})`));
  await page.press(button('지우기', 2));
  ok('a press outside only closes the menu', [await run(`!!(${button('어둡게 보기')})`), await run(`!!${dialog}`)], [false, false]);
  await page.press(button('메뉴'));
  await page.press(button('어둡게 보기'));
  await page.press(button('지우기', 2));
  await sleep(400);
  await page.shot('dark');
  await page.key('Escape', 27);
  await sleep(700);
  ok('frames while idle', await page.framesDuring(600), 0);
});
