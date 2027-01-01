import { check, sleep } from './browser.mjs';

await check('form', { width: 520, height: 480 }, async (page) => {
  const { run, ok, button, shows } = page;
  const input = (n) => `document.querySelectorAll('main input')[${n}]`;
  const value = () => run(`${input(0)}.value`);
  await page.shot('light');

  const name = await page.box(input(0));
  await page.click(name.x + 30, name.cy);
  ok('a click focuses the input', await run(`document.activeElement === ${input(0)}`));
  await page.type('abc');
  ok('three letters', [await value(), await shows('abc님, 안녕하세요')], ['abc', true]);
  await page.edit('undo');
  ok('one undo takes back what was typed in one go', [await value(), await shows('이름을 적으면 여기에 바로 나옵니다')], ['', true]);
  await page.edit('redo');
  ok('redo brings it again', [await value(), await shows('abc님, 안녕하세요')], ['abc', true]);
  await page.edit('undo');
  for (const step of ['ㅎ', '하', '한']) {
    await page.compose(step);
    ok(`the app sees ${step} while it is composed`, await shows(`${step}님, 안녕하세요`));
  }
  await page.shot('composing');
  await page.insert('한');
  await page.compose('ㄱ');
  await page.compose('글');
  await page.insert('글');
  ok('two syllables', [await value(), await shows('한글님, 안녕하세요')], ['한글', true]);
  await page.key('Enter', 13, '\r');
  ok('Enter submits', await shows('보낸 이름: 한글'));
  await page.key('ArrowLeft', 37);
  await page.compose('ㅅ');
  await page.compose('새');
  await page.insert('새');
  ok('composing in the middle', await value(), '한새글');
  await page.key('Enter', 13, '\r', true);
  ok('Enter that repeats does not submit again', await shows('보낸 이름: 한글'));

  await page.mouse('mousePressed', name.x + 15, name.cy);
  await page.mouse('mouseMoved', name.x + 200, name.cy);
  await page.mouse('mouseReleased', name.x + 200, name.cy);
  await sleep(150);
  ok('a drag selects', await run('getSelection().toString()'), '한새글');
  await page.shot('selected');
  await page.key('Backspace', 8);
  ok('Backspace deletes the selection', [await value(), await shows('이름을 적으면 여기에 바로 나옵니다')], ['', true]);

  await page.type('abc de');
  await page.click(name.x + 20, name.cy, 2);
  ok('a double click selects a word', (await run('getSelection().toString()')).trim(), 'abc');
  await page.click(name.x + 20, name.cy, 3);
  ok('a triple click selects everything', await run('getSelection().toString()'), 'abc de');
  await run(`addEventListener('contextmenu', (event) => { window.menu_ = event.target.matches('input') && !event.defaultPrevented; event.preventDefault(); })`);
  for (const type of ['mousePressed', 'mouseReleased']) await page.mouse(type, name.x + 20, name.cy, { button: 'right', buttons: 2 });
  await sleep(150);
  ok("a right click leaves the input to the browser's menu", [await run('window.menu_'), await page.named('menu')], [true, []]);
  await page.key('Backspace', 8);

  await page.key('Tab', 9);
  await page.insert('아주 긴 메모를 적어서 입력창이 옆으로 움직이는지 확인합니다 그리고 끝');
  await sleep(100);
  ok('long text scrolls', await run(`${input(1)}.scrollLeft > 20`));
  await page.shot('long');
  await page.press(button('어둡게'));
  await page.hover(2, 2);
  await sleep(900);
  ok('the theme changes and the memo stays', [await run(`!!(${button('밝게')})`), await run(`${input(1)}.value.length > 20`)], [true, true]);
  await page.shot('dark');
  ok('inputs a screen reader sees', await page.named('textbox'), ['이름', '메모', '주소']);
  ok('frames while idle', await page.framesDuring(600), 0);
  await page.click(name.x + 30, name.cy);
  await sleep(700);
  const blinks = await page.framesDuring(2200);
  ok(`only the caret draws while typing pauses (${blinks} frames)`, blinks >= 3 && blinks <= 6);
});
