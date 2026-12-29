import { check, sleep } from './browser.mjs';

await check('counter', { width: 480, height: 360 }, async (page) => {
  const { run, ok, button } = page;
  const texts = () => run(`[...document.querySelectorAll('main > [data-id]')].map((e) => e.textContent)`);
  ok('first screen', await texts(), ['0회', '버튼을 눌러 보세요', '증가', '감소', '처음으로']);
  ok('title', await run('document.title'), 'kui 카운터');
  for (let i = 0; i < 3; i++) await page.press(button('증가'));
  ok('three clicks', (await texts())[0], '3회');
  await page.key('Tab', 9);
  await page.key('Enter', 13, '\r');
  ok('Tab then Enter presses the next button', (await texts())[0], '2회');
  ok('buttons a screen reader sees', await page.named('button'), ['증가', '감소', '처음으로']);
  await page.shot('focused');
  await sleep(700);
  ok('frames while idle', await page.framesDuring(600), 0);

  const lost = `document.querySelector('canvas').getContext('webgl2').isContextLost()`;
  await run(`window.loss = document.querySelector('canvas').getContext('webgl2').getExtension('WEBGL_lose_context'); loss.loseContext()`);
  await sleep(200);
  ok('GPU context lost', await run(lost), true);
  await run('loss.restoreContext()');
  await sleep(400);
  ok('GPU context restored', await run(lost), false);
  await page.shot('restored');
});
