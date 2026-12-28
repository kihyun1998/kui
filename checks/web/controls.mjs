import { check, sleep } from './browser.mjs';

await check('controls', { width: 560, height: 700 }, async (page) => {
  const { run, ok, shows, send } = page;
  const control = (role, name) => `[...document.querySelectorAll('main [role=${role}]')].find((e) => e.textContent === '${name}')`;
  const seen = async (role, state) => {
    const { nodes } = await send('Accessibility.getFullAXTree');
    const found = nodes.filter((n) => !n.ignored && n.role?.value === role);
    return found.map((n) => [n.name.value, ...(state ? [String(n.properties.find((p) => p.name === state)?.value.value)] : [])]);
  };
  const focused = () => run('document.activeElement.textContent');
  const drag = async ({ x, cy }, from, to) => {
    await page.hover(x + from, cy);
    await page.mouse('mousePressed', x + from, cy);
    for (let i = 1; i <= 5; i++) await page.mouse('mouseMoved', x + from + ((to - from) * i) / 5, cy);
    await sleep(150);
    return () => page.mouse('mouseReleased', x + to, cy).then(() => sleep(150));
  };
  await page.shot('light');

  ok('checkboxes', await seen('checkbox', 'checked'), [['알림에 동의합니다', 'false'], ['소식도 받습니다', 'true']]);
  ok('switches', await seen('switch', 'checked'), [['어두운 화면', 'false'], ['소리', 'true']]);
  ok('tabs', await seen('tab', 'selected'), [['지구본', 'true'], ['지도', 'false'], ['하루', 'false']]);
  ok('their list and panel', [await seen('tablist'), await seen('tabpanel')], [[['보기']], [['지구본']]]);
  ok('the chosen tab and its panel point at each other', await run(`(() => {
    const [tab, panel] = [${control('tab', '지구본')}, document.querySelector('[role=tabpanel]')];
    return [tab.getAttribute('aria-controls') === panel.id, panel.getAttribute('aria-labelledby') === tab.id, panel.contains([...document.querySelectorAll('main span')].find((e) => e.textContent === '둥근 지구에서 봅니다.'))];
  })()`), [true, true, true]);

  const widths = await run(`['Button · Input', '고른 보기: 지구본'].map((name) => {
    const span = [...document.querySelectorAll('main span')].find((e) => e.textContent === name);
    const range = document.createRange();
    range.selectNodeContents(span);
    return [span.getBoundingClientRect().width, range.getBoundingClientRect().width];
  })`);
  ok(`text of each weight is as wide in the hidden DOM as on the canvas (${widths})`, widths.every(([box, text]) => box - text >= -0.05 && box - text < 1.05));

  const [agreed, dark] = [control('checkbox', '알림에 동의합니다'), control('switch', '어두운 화면')];
  const checked = (element) => run(`(${element}).ariaChecked`);
  const { x, cy } = await page.box(agreed);
  await page.click(x + 8, cy);
  ok('a click on the box ticks it and the app hears it', [await checked(agreed), await shows('0번 보냈습니다')], ['true', true]);
  await page.click(x + 60, cy);
  ok('a click on its label takes the tick away', await checked(agreed), 'false');
  await page.key(' ', 32, ' ');
  ok('Space ticks it', await checked(agreed), 'true');
  await page.key('Enter', 13, '\r');
  ok('Enter does not', await checked(agreed), 'true');

  const [news, sound] = [control('checkbox', '소식도 받습니다'), control('switch', '소리')];
  await run(`(${news}).focus()`);
  await sleep(1500);
  await page.key(' ', 32, ' ');
  ok('Space changes a checkbox that keeps its own value', await checked(news), 'false');
  await run(`(${sound}).focus()`);
  await sleep(1500);
  await run(`(${sound}).click()`);
  await sleep(150);
  ok('a click from assistive technology is shown at once', await checked(sound), 'false');
  const enter = { type: 'keyDown', key: 'Enter', code: 'Enter', windowsVirtualKeyCode: 13, text: '\r' };
  for (const autoRepeat of [false, true, true, true]) await send('Input.dispatchKeyEvent', { ...enter, autoRepeat });
  await send('Input.dispatchKeyEvent', { ...enter, type: 'keyUp', text: undefined });
  await sleep(150);
  ok('Enter held down turns a switch once', await checked(sound), 'true');

  const track = await page.box(dark);
  const [off, on] = [track.w - 30, track.w - 10];
  await page.click(track.x + 10, track.cy);
  ok('a click on the label of a switch turns it on', await checked(dark), 'true');
  await sleep(500);
  await page.shot('dark');
  await page.click(track.x + on, track.cy);
  ok('a click on its track turns it off', await checked(dark), 'false');
  await sleep(300);
  let release = await drag(track, off, on);
  ok('a dragged switch waits', await checked(dark), 'false');
  await page.shot('dragged-switch');
  await release();
  ok('and turns on once when it is let go', await checked(dark), 'true');
  release = await drag(track, on, on - 300);
  await release();
  ok('a drag that ends outside the switch counts', await checked(dark), 'false');

  const own = await page.box(sound);
  release = await drag(own, on, off);
  await release();
  ok('letting go of a drag is not a click as well', await checked(sound), 'false');
  release = await drag(own, off, own.w + 200);
  ok('a drag goes on outside the window', await checked(sound), 'false');
  await release();
  ok('and ends there', await checked(sound), 'true');

  const tab = (name) => control('tab', name);
  const chosen = async () => (await seen('tab', 'selected')).filter(([, selected]) => selected === 'true').map(([name]) => name);
  await page.press(tab('지도'));
  await sleep(400);
  await page.shot('second-tab');
  ok('a click chooses a tab', [await chosen(), await seen('tabpanel'), await shows('둥근 지구에서 봅니다.')], [['지도'], [['지도']], false]);
  ok('what is in it can be used', (await seen('checkbox', 'checked')).at(-1), ['국경 표시', 'true']);
  for (const [key, code, name] of [['ArrowRight', 39, '하루'], ['ArrowRight', 39, '지구본'], ['ArrowLeft', 37, '하루'], ['Home', 36, '지구본'], ['End', 35, '하루']]) {
    await page.key(key, code);
    ok(`${key} chooses ${name} and takes the keyboard along`, [await chosen(), await focused()], [[name], name]);
  }
  await page.shot('focused-tab');
  ok('Tab can only reach the chosen tab', await run(`[...document.querySelectorAll('[role=tab]')].map((e) => e.tabIndex)`), [-1, -1, 0]);
  await page.key('Tab', 9);
  ok('Tab goes on from the chosen tab', await run('document.activeElement.ariaLabel'), '이름');
  await run(`(${control('switch', '소리')}).focus()`);
  await page.key('Tab', 9);
  ok('and comes to the chosen one only', await focused(), '하루');

  const [first, last] = [await page.box(tab('지구본')), await page.box(tab('하루'))];
  release = await drag(last, last.w / 2, first.cx - last.x);
  ok('while the marker is dragged nothing is chosen', await chosen(), ['하루']);
  await page.shot('dragged-tab');
  await release();
  ok('it chooses the tab it is let go on', [await chosen(), await shows('고른 보기: 지구본')], [['지구본'], true]);

  await page.press(page.button('보내기'));
  ok('a click after a drag works', await shows('1번 보냈습니다'));
  await sleep(700);
  ok('frames while idle', await page.framesDuring(600), 0);
});
