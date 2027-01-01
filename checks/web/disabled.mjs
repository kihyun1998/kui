import { check, sleep } from './browser.mjs';

await check('disabled', { width: 864, height: 520, seconds: 80 }, async (page) => {
  const { run, ok, shows, named, button } = page;
  const control = (role, name) => `[...document.querySelectorAll('main [role=${role}]')].find((e) => e.textContent === '${name}')`;
  const input = (name) => `[...document.querySelectorAll('main input')].find((e) => e.ariaLabel === '${name}')`;
  const line = (name) => `[...document.querySelectorAll('[role^=menuitem]')].find((e) => e.textContent.startsWith('${name}'))`;
  const focused = () => run(`document.activeElement === document.body ? 'nothing' : document.activeElement.textContent || document.activeElement.ariaLabel`);
  const focus = (element) => run(`(${element}).focus()`).then(() => sleep(150));
  const heard = async () => Number(await run(`[...document.querySelectorAll('main span')].find((e) => e.textContent.startsWith('들은 횟수')).textContent.split(': ')[1]`));
  const value = (name) => run(`(${input(name)}).value`);
  const cursor = (element) => run(`getComputedStyle(${element}).cursor`);
  const lock = () => run(`(${control('switch', '잠그기')}).click()`).then(() => sleep(400));
  const settle = () => sleep(700);
  const TAB = ['Tab', 9];
  const ENTER = ['Enter', 13, '\r'];
  const SPACE = [' ', 32, ' '];
  const back = async () => {
    const event = { key: 'Tab', code: 'Tab', windowsVirtualKeyCode: 9, modifiers: 8 };
    for (const type of ['keyDown', 'keyUp']) await page.send('Input.dispatchKeyEvent', { type, ...event });
    await sleep(150);
  };
  const press = async (name) => {
    const { cx, cy } = await page.box(input(name));
    await page.click(cx, cy);
  };

  await run(`for (const kind of ['copy', 'contextmenu']) addEventListener(kind, (event) => { window[kind + '_'] = !event.defaultPrevented; event.preventDefault(); })`);
  const copies = () => run(`(() => { document.execCommand('copy'); return window.copy_ })()`);
  const offersMenu = async (name) => {
    const { cx, cy } = await page.box(input(name));
    for (const type of ['mousePressed', 'mouseReleased']) await page.mouse(type, cx, cy, { button: 'right', buttons: 2 });
    await sleep(150);
    return run('window.contextmenu_');
  };
  await page.shot('light');
  const on = (names) => names.map((name) => [name, 'true']);
  const marked = async (role) => (await named(role, 'disabled')).filter(([, off]) => off === 'true');
  ok('buttons that are marked as disabled', await marked('button'), on(['보내기', '취소', '지우기']));
  ok('checkboxes', await marked('checkbox'), on(['알림 받기', '요약 메일']));
  ok('switches', await marked('switch'), on(['공개', '보관']));
  ok('inputs', await marked('textbox'), on(['이름', '메모']));
  ok('one tab', await marked('tab'), on(['활동']));
  ok('the read-only input is marked as that and not as disabled', (await named('textbox', 'readonly')).at(-1), ['주소', 'true']);

  const all = [button('보내기'), button('취소'), button('지우기'), control('checkbox', '알림 받기'), control('checkbox', '요약 메일'), control('switch', '공개'), control('switch', '보관'), control('tab', '활동')];
  const pointed = [];
  for (const element of all) {
    await page.press(element);
    pointed.push(await cursor(element));
    await run(`(${element}).click()`);
  }
  await press('이름');
  await press('메모');
  await sleep(150);
  ok('no press is heard, also from assistive technology', [await heard(), await focused()], [0, 'nothing']);
  ok('the cursor stays the usual one', [...new Set([...pointed, await cursor(input('이름'))])], ['default']);
  const shared = await page.box(control('switch', '보관'));
  await page.hover(shared.x + shared.w - 30, shared.cy);
  await page.mouse('mousePressed', shared.x + shared.w - 30, shared.cy);
  for (let i = 1; i <= 5; i++) await page.mouse('mouseMoved', shared.x + shared.w - 30 + 5 * i, shared.cy);
  await page.mouse('mouseReleased', shared.x + shared.w - 5, shared.cy);
  ok('nor a drag', [await heard(), await run(`(${control('switch', '보관')}).ariaChecked`)], [0, 'false']);
  const send = await page.box(button('보내기'));
  await page.hover(send.cx, send.cy);
  await settle();
  ok('a tooltip says why', await named('tooltip'), ['제목을 먼저 입력하세요']);
  await page.shot('tooltip');
  await page.hover(2, 2);

  await focus(control('switch', '잠그기'));
  const ways = { there: [], back: [] };
  for (let i = 0; i < 6; i++) {
    await page.key(...TAB);
    ways.there.push(await focused());
  }
  for (let i = 0; i < 6; i++) {
    await back();
    ways.back.push(await focused());
  }
  ok('Tab passes over what is disabled', ways.there, ['어두운 화면', '초대하기', '주소', '개요', '개요 내용입니다', '더 보기']);
  ok('and so does Shift+Tab', ways.back, ['개요 내용입니다', '개요', '주소', '초대하기', '어두운 화면', '잠그기']);

  await focus(button('초대하기'));
  await page.key(...ENTER);
  ok('a button that disables itself keeps the keyboard', [await heard(), await focused(), await run('document.activeElement.ariaDisabled')], [1, '초대하기', 'true']);
  await page.key(...ENTER);
  await page.key(...SPACE);
  ok('pressing it does nothing', [await heard(), await focused()], [1, '초대하기']);
  await page.press(button('초대하기'));
  ok('also with the mouse, which leaves the keyboard there', [await heard(), await focused()], [1, '초대하기']);
  await page.key(...TAB);
  ok('Tab goes on from it', await focused(), '주소');

  await lock();
  for (const [element, name] of [[button('보내기'), '보내기'], [control('switch', '공개'), '공개']]) {
    await focus(element);
    await lock();
    const before = await heard();
    await page.key(...SPACE);
    ok(`${name} keeps the keyboard while it is disabled`, [await heard(), await focused()], [before, name]);
    await lock();
    await page.key(...SPACE);
    ok('and works at once when it is not any more', await heard(), before + 1);
  }

  await focus(input('이름'));
  await page.key('End', 35);
  await page.type('ab');
  await page.compose('하');
  ok('a syllable is composed', await value('이름'), '한글 입력ab하');
  const typed = await heard();
  await lock();
  ok('it is finished when the input is disabled, which keeps the keyboard', [await value('이름'), await heard(), await focused()], ['한글 입력ab하', typed, '이름']);
  const write = async (name) => {
    await page.type('x');
    await page.key('Backspace', 8);
    await page.key('Delete', 46);
    await page.compose('가');
    await page.insert('각');
    await page.edit('undo');
    await page.edit('redo');
    await run(`document.execCommand('cut')`);
    await run(`document.execCommand('insertText', false, 'pasted')`);
    await sleep(150);
    return [await value(name), await heard(), await focused()];
  };
  ok('nothing can be written there', await write('이름'), ['한글 입력ab하', typed, '이름']);
  await page.key(...ENTER);
  ok('nor sent', await heard(), typed);
  await run('document.activeElement.select()');
  ok('nor copied, and a right click opens no menu', [await copies(), await offersMenu('이름'), await focused()], [false, false, '이름']);
  await page.key(...TAB);
  ok('Tab goes on from it', await focused(), '주소');

  const ADDRESS = 'https://github.com/kihyun1998/kui.git';
  const selected = () => run('getSelection().toString()');
  ok('a read-only input is selected when Tab comes to it', await selected(), ADDRESS);
  await settle();
  await page.shot('read-only');
  ok('nothing can be written there', await write('주소'), [ADDRESS, typed, '주소']);
  ok('and nothing is taken back in the other one', await value('이름'), '한글 입력ab하');
  const address = await page.box(input('주소'));
  await page.mouse('mousePressed', address.x + 1, address.cy);
  await page.mouse('mouseMoved', address.x + 48, address.cy);
  await page.mouse('mouseReleased', address.x + 48, address.cy);
  await sleep(150);
  ok('the mouse selects in it', await selected(), 'https://');
  ok('and it can be copied, also from the menu of the browser', [await copies(), await offersMenu('주소')], [true, true]);
  await settle();
  ok('without a caret it asks for no frames', await page.framesDuring(1200), 0);
  ok('its text is where the canvas draws it', [await cursor(input('주소')), await run(`getComputedStyle(${input('주소')}).paddingLeft`)], ['text', '0px']);

  await focus(control('tab', '개요'));
  const chosen = async () => (await named('tab', 'selected')).filter(([, is]) => is === 'true').map(([name]) => name);
  await page.key('ArrowRight', 39);
  ok('an arrow reaches a disabled tab and does not choose it', [await focused(), await chosen(), await heard()], ['활동', ['개요'], typed]);
  await settle();
  await page.shot('reached-tab');
  await page.key(...ENTER);
  await page.key(...SPACE);
  ok('nor does a key', [await focused(), await chosen(), await heard()], ['활동', ['개요'], typed]);
  await page.key('ArrowRight', 39);
  ok('the next one is chosen', [await focused(), await chosen(), await heard()], ['설정', ['설정'], typed + 1]);
  await settle();
  const [far, near] = [await page.box(control('tab', '설정')), await page.box(control('tab', '활동'))];
  await page.hover(far.cx, far.cy);
  await page.mouse('mousePressed', far.cx, far.cy);
  for (let i = 1; i <= 5; i++) {
    await page.mouse('mouseMoved', far.cx + ((near.cx - 4 - far.cx) * i) / 5, far.cy);
    await sleep(60);
  }
  await sleep(150);
  await page.mouse('mouseReleased', near.cx - 4, far.cy);
  await settle();
  ok('a marker let go over a disabled tab goes on to one that is not', await chosen(), ['개요']);

  const more = button('더 보기');
  const before = await heard();
  await focus(more);
  await page.key(...ENTER);
  await page.key('ArrowDown', 40);
  ok('the arrows reach a disabled item', await focused(), '옮기기 Ctrl+M');
  ok('which is marked as disabled', await marked('menuitem'), on(['옮기기 Ctrl+M']));
  await settle();
  await page.shot('menu');
  await page.key(...ENTER);
  ok('Enter does not choose it and leaves the menu open', [await named('menu'), await heard()], [['더 보기'], before]);
  await page.press(line('옮기기'));
  ok('nor does a click', [await named('menu'), await heard(), await cursor(line('옮기기'))], [['더 보기'], before, 'default']);
  await page.key('ArrowDown', 40);
  await page.key(...ENTER);
  ok('the next one works', [await named('menu'), await heard()], [[], before + 1]);

  await page.press(control('switch', '어두운 화면'));
  await page.hover(2, 2);
  await settle();
  await page.shot('dark');
  await page.press(more);
  await page.hover(2, 2);
  await settle();
  await page.shot('dark-menu');
  await page.key('Escape', 27);
  await lock();
  await settle();
  await page.shot('dark-usable');
  const last = await heard();
  await press('이름');
  await page.key('End', 35);
  await page.type('c');
  await page.key(...ENTER);
  ok('the input whose syllable was cut short works again', [await value('이름'), await heard()], ['한글 입력ab하c', last + 2]);
  await page.press(button('취소'));
  await page.hover(2, 2);
  await settle();
  ok('frames while idle', await page.framesDuring(600), 0);
});
