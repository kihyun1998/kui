const canvas = document.querySelector('canvas');
const main = document.querySelector('main');
const ATLAS = 2048;
const QUAD_BYTES = 80;

const VERTEX = `#version 300 es
layout(location = 0) in vec4 rect;
layout(location = 1) in vec4 params;
layout(location = 2) in vec4 color;
layout(location = 3) in vec4 uv;
layout(location = 4) in vec4 clip;
uniform vec2 view;
out vec2 from_center;
out vec2 at_uv;
flat out vec2 half_size;
flat out vec4 fill;
flat out vec4 kind;
flat out vec4 cut;
out vec2 place;
void main() {
  vec2 corner = vec2(gl_VertexID & 1, gl_VertexID >> 1);
  half_size = rect.zw * 0.5;
  float margin = params.z > 0.5 ? 0.0 : params.y * 1.5 + 1.0;
  vec2 center = rect.xy + half_size;
  vec2 at = clamp(center + (corner * 2.0 - 1.0) * (half_size + margin), clip.xy, clip.zw);
  from_center = at - center;
  gl_Position = vec4(at / view * vec2(2, -2) + vec2(-1, 1), 0, 1);
  at_uv = uv.xy + (at - rect.xy) / max(rect.zw, vec2(1e-6)) * uv.zw;
  fill = color;
  kind = params;
  cut = clip;
  place = at;
}`;
const FRAGMENT = `#version 300 es
precision highp float;
in vec2 from_center;
in vec2 at_uv;
flat in vec2 half_size;
flat in vec4 fill;
flat in vec4 kind;
flat in vec4 cut;
in vec2 place;
uniform sampler2D atlas;
uniform float scale;
out vec4 result;
float to_edge(vec2 from_center, vec2 half_size, float radius) {
  vec2 corner = abs(from_center) - half_size + radius;
  return length(max(corner, 0.0)) + min(max(corner.x, corner.y), 0.0) - radius;
}
void main() {
  float coverage;
  if (kind.z > 0.5) {
    coverage = texture(atlas, at_uv).r;
  } else {
    float distance = to_edge(from_center, half_size, kind.x);
    coverage = kind.y > 0.0 ? 1.0 - smoothstep(-kind.y, kind.y * 1.5, distance) : clamp(0.5 - distance * scale, 0.0, 1.0);
  }
  if (kind.w > 0.0) {
    float outside = to_edge(place - (cut.xy + cut.zw) * 0.5, (cut.zw - cut.xy) * 0.5, kind.w);
    coverage *= clamp(0.5 - outside * scale, 0.0, 1.0);
  }
  result = vec4(fill.rgb, 1) * fill.a * coverage;
}`;

const gl = canvas.getContext('webgl2', { antialias: false, alpha: false });
if (!gl) {
  main.textContent = 'This page needs WebGL2.';
  main.style.color = 'black';
  throw new Error('WebGL2 is not available');
}

let uniforms;
function setUpGpu() {
  const program = gl.createProgram();
  for (const [type, source] of [[gl.VERTEX_SHADER, VERTEX], [gl.FRAGMENT_SHADER, FRAGMENT]]) {
    const shader = gl.createShader(type);
    gl.shaderSource(shader, source);
    gl.compileShader(shader);
    gl.attachShader(program, shader);
  }
  gl.linkProgram(program);
  if (!gl.getProgramParameter(program, gl.LINK_STATUS) && !gl.isContextLost()) throw new Error(gl.getProgramInfoLog(program));
  gl.useProgram(program);
  uniforms = { view: gl.getUniformLocation(program, 'view'), scale: gl.getUniformLocation(program, 'scale') };
  gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
  for (let i = 0; i < 5; i++) {
    gl.enableVertexAttribArray(i);
    gl.vertexAttribPointer(i, 4, gl.FLOAT, false, QUAD_BYTES, i * 16);
    gl.vertexAttribDivisor(i, 1);
  }
  gl.enable(gl.BLEND);
  gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
  gl.bindTexture(gl.TEXTURE_2D, gl.createTexture());
  gl.pixelStorei(gl.UNPACK_ALIGNMENT, 1);
  gl.texStorage2D(gl.TEXTURE_2D, 1, gl.R8, ATLAS, ATLAS);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.NEAREST);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.NEAREST);
}
setUpGpu();

const decoder = new TextDecoder();
const bytes = (at, length) => new Uint8Array(app.memory.buffer, at, length);
const readText = (at, length) => decoder.decode(bytes(at, length));

let app;
let scheduled = false;
let timer = 0;
function schedule() {
  if (scheduled) return;
  scheduled = true;
  clearTimeout(timer);
  requestAnimationFrame((now) => {
    scheduled = false;
    const wait = app.kui_frame(now);
    if (wait === 0) schedule();
    else if (wait > 0) timer = setTimeout(schedule, wait);
  });
}

const encoder = new TextEncoder();
let composing = null;

function sendInput(input) {
  const { value, selectionStart, selectionEnd, selectionDirection, scrollLeft } = input;
  const text = encoder.encode(value);
  bytes(app.kui_typed(text.length), text.length).set(text);
  const at = (index) => encoder.encode(value.slice(0, index)).length;
  const [anchor, caret] = selectionDirection === 'backward' ? [selectionEnd, selectionStart] : [selectionStart, selectionEnd];
  const [start, end] = composing?.input === input ? [composing.start, composing.end] : [0, 0];
  app.kui_edit(Number(input.dataset.id), at(anchor), at(caret), at(start), at(end), scrollLeft);
  schedule();
}

function connectInput(input) {
  input.type = 'text';
  input.autocomplete = 'off';
  input.addEventListener('compositionstart', () => {
    composing = { input, start: input.selectionStart, end: input.selectionStart };
  });
  input.addEventListener('compositionupdate', (event) => {
    composing.end = composing.start + event.data.length;
  });
  input.addEventListener('compositionend', () => {
    composing = null;
    queueMicrotask(() => sendInput(input));
  });
  input.addEventListener('input', () => sendInput(input));
  input.addEventListener('scroll', () => sendInput(input));
  input.addEventListener('keydown', (event) => {
    if (event.key !== 'Enter' || event.repeat || event.isComposing || event.keyCode === 229) return;
    app.kui_submit(Number(input.dataset.id));
    schedule();
  });
}
document.addEventListener('selectionchange', () => {
  const input = document.activeElement;
  if (input.matches('main input') && composing?.input !== input) sendInput(input);
});

const elements = new Map();
const TAGS = { scroll: 'div', layer: 'div', modal: 'div', menu: 'div', tablist: 'div', tabpanel: 'div' };
const CONTROLS = { checkbox: 'ariaChecked', switch: 'ariaChecked', tab: 'ariaSelected', menuitem: 'ariaChecked' };
const NOTES = { tooltip: 'div', status: 'div' };
// Assistive technology announces what is added to a region that was there before.
const notices = document.createElement('div');
notices.setAttribute('role', 'status');
notices.ariaAtomic = 'false';
main.append(notices);
const htmlId = (id) => `kui-${id}`;
function create(id, kind) {
  const element = document.createElement(TAGS[kind] ?? NOTES[kind] ?? (CONTROLS[kind] ? 'button' : kind));
  element.dataset.id = id;
  if (CONTROLS[kind] || kind === 'tablist' || kind === 'tabpanel' || kind === 'menu' || kind === 'tooltip') {
    element.id = htmlId(id);
    element.setAttribute('role', kind);
  }
  if (kind === 'input') connectInput(element);
  if (kind === 'modal') {
    element.setAttribute('role', 'dialog');
    element.ariaModal = 'true';
  }
  if (kind === 'layer') element.setAttribute('role', 'group');
  if (kind === 'status') {
    element.className = 'toast';
    element.append(document.createElement('span'));
  }
  if (kind === 'scroll') {
    element.className = 'scroll';
    element.append(document.createElement('i'));
    element.addEventListener('scroll', () => {
      if (Math.abs(element.scrollTop - element.sentTop) < 1) return;
      element.sentTop = NaN;
      app.kui_scrolled(id, element.scrollTop);
      schedule();
    });
  }
  return element;
}

function describe(items) {
  const present = new Set(items.map(([id]) => id));
  for (const [id, element] of elements) {
    if (present.has(id)) continue;
    element.remove();
    elements.delete(id);
  }
  const filled = new Map();
  for (const [id, kind, container, inert, stop, disabled, readOnly, content, x, y, w, h, fontSize, weight, on, open, pair, tooltip, label, value, placeholder, description] of items) {
    let element = elements.get(id);
    if (!element) elements.set(id, element = create(id, kind));
    if (kind === 'input') {
      if (element.placeholder !== placeholder) element.placeholder = placeholder;
      if (element.value !== value && composing?.input !== element) element.value = value;
      element.readOnly = disabled || readOnly;
      element.classList.toggle('bare', !!readOnly);
    }
    // The attribute `disabled` would take the keyboard away from what has it.
    element.ariaDisabled = disabled ? 'true' : null;
    if (kind === 'menuitem') element.setAttribute('role', on < 0 ? 'menuitem' : 'menuitemradio');
    if (CONTROLS[kind]) element[CONTROLS[kind]] = on < 0 ? null : on === 1;
    if (CONTROLS[kind] || kind === 'button' || kind === 'input') element.tabIndex = stop === 1 ? 0 : -1;
    if (open >= 0) {
      element.ariaHasPopup = 'menu';
      element.ariaExpanded = open === 1;
    }
    if (element.ariaDescription !== (description || null)) element.ariaDescription = description || null;
    if (tooltip) element.setAttribute('aria-describedby', htmlId(tooltip));
    else element.removeAttribute('aria-describedby');
    if (kind === 'tab') {
      if (pair) element.setAttribute('aria-controls', htmlId(pair));
      else element.removeAttribute('aria-controls');
    }
    if (kind === 'tabpanel') {
      element.setAttribute('aria-labelledby', htmlId(pair));
      if (stop) element.tabIndex = 0;
      else element.removeAttribute('tabindex');
    } else if (TAGS[kind] || kind === 'input') {
      if (label) element.ariaLabel = label;
    } else {
      const words = kind === 'status' ? element.firstChild : element;
      // Chrome begins a new step of undo when a node goes away anywhere on the page, and setting `textContent` takes one away.
      const line = words.firstChild ?? words.appendChild(new Text());
      if (line.data !== label) line.data = label;
    }
    if (kind === 'scroll') element.firstChild.style.height = `${content}px`;
    element.inert = inert === 1;
    const line = fontSize ? `font-size:${fontSize}px;font-weight:${weight};line-height:1.5;` : '';
    const style = `left:${x}px;top:${y}px;width:${kind === 'span' ? Math.ceil(w) : w}px;height:${h}px;${line}`;
    if (element.placed !== style) element.style.cssText = element.placed = style;
    const parent = kind === 'status' ? notices : elements.get(container) ?? main;
    const at = filled.get(parent) ?? (parent.className ? 1 : 0);
    filled.set(parent, at + 1);
    if (parent.children[at] !== element) parent.insertBefore(element, parent.children[at] ?? null);
  }
}

const fontNames = [];

const imports = {
  wake: schedule,
  load_font(at, length) {
    const name = `kui-${fontNames.length}`;
    fontNames.push(name);
    document.fonts.add(new FontFace(name, bytes(at, length).slice(), { weight: '1 1000' }));
    document.documentElement.style.setProperty('--fonts', fontNames.join(','));
  },
  set_title: (at, length) => { document.title = readText(at, length); },
  resize_canvas(width, height, scale) {
    canvas.width = width;
    canvas.height = height;
    gl.viewport(0, 0, width, height);
    gl.uniform2f(uniforms.view, width / scale, height / scale);
    gl.uniform1f(uniforms.scale, scale);
  },
  upload_atlas(at, start, end) {
    gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, start, ATLAS, end - start, gl.RED, gl.UNSIGNED_BYTE, bytes(at + start * ATLAS, (end - start) * ATLAS));
  },
  draw_quads(at, length, count, r, g, b) {
    gl.clearColor(r, g, b, 1);
    gl.clear(gl.COLOR_BUFFER_BIT);
    gl.bufferData(gl.ARRAY_BUFFER, bytes(at, length), gl.STREAM_DRAW);
    gl.drawArraysInstanced(gl.TRIANGLE_STRIP, 0, 4, count);
  },
  scroll_to(id, offset) {
    const element = elements.get(id);
    if (element) element.scrollTop = element.sentTop = offset;
  },
  focus(id) {
    const element = elements.get(id);
    if (element) element.focus({ preventScroll: true });
    else document.activeElement?.blur();
  },
  describe: (at, length) => describe(JSON.parse(readText(at, length))),
};

const { instance } = await WebAssembly.instantiateStreaming(fetch('app.wasm'), { kui: imports });
app = instance.exports;
app.main(0, 0);

const reducedMotion = matchMedia('(prefers-reduced-motion: reduce)');
const sendReducedMotion = () => app.kui_reduce_motion(reducedMotion.matches ? 1 : 0);
sendReducedMotion();
reducedMotion.addEventListener('change', sendReducedMotion);

function resize() {
  app.kui_resize(innerWidth, innerHeight, devicePixelRatio);
  schedule();
}
resize();
addEventListener('resize', resize);

const NEEDS_FRAME = 1;
const USED_UP = 2;
const DRAGS = 4;
let press = 0;
const isDisabled = ({ target }) => target.closest?.('[aria-disabled=true]');
const pointer = (kind) => (event) => {
  const result = app.kui_pointer(kind, event.clientX, event.clientY);
  if (result & NEEDS_FRAME) schedule();
  return result;
};
addEventListener('pointermove', (event) => {
  if (!(pointer(0)(event) & DRAGS) || press & DRAGS) return;
  press |= DRAGS;
  event.target.setPointerCapture?.(event.pointerId);
});
addEventListener('pointerdown', (event) => { press = event.button === 0 ? pointer(1)(event) : 0; });
addEventListener('mousedown', (event) => {
  if (press & (USED_UP | DRAGS) || event.target.closest?.('[role=menu], .toast') || isDisabled(event)) event.preventDefault();
});
for (const kind of ['contextmenu', 'copy']) {
  addEventListener(kind, (event) => {
    if (isDisabled(event) && event.target.matches('input')) event.preventDefault();
  });
}
addEventListener('click', (event) => {
  if (!(press & (USED_UP | DRAGS)) || event.detail === 0) return;
  event.preventDefault();
  event.stopPropagation();
}, true);
addEventListener('pointerup', (event) => {
  pointer(2)(event);
  if (event.pointerType !== 'mouse') pointer(3)(event);
});
addEventListener('pointercancel', pointer(3));
document.documentElement.addEventListener('pointerleave', pointer(3));
addEventListener('keydown', (event) => {
  if (event.key !== 'Escape' || event.isComposing || !app.kui_dismiss()) return;
  event.preventDefault();
  schedule();
});

main.addEventListener('click', (event) => {
  const button = event.target.closest('button');
  if (!button) return;
  app.kui_activate(Number(button.dataset.id));
  schedule();
});
const KEYS = { ArrowLeft: 0, ArrowRight: 1, Home: 2, End: 3, ArrowUp: 4, ArrowDown: 5, Tab: 6 };
const STEPS = { Home: 0, End: 1, ArrowUp: 2, ArrowDown: 3, PageUp: 4, PageDown: 5 };
main.addEventListener('keydown', (event) => {
  const role = event.target.getAttribute('role');
  if (event.key === 'Enter' && (role === 'checkbox' || (event.repeat && event.target.matches('button')))) event.preventDefault();
  if (event.ctrlKey || event.altKey || event.metaKey || (event.shiftKey && event.key !== 'Tab')) return;
  const isUsed = event.key in KEYS && event.target.matches('[role=tab], [role^=menuitem], [aria-haspopup]') && app.kui_key(KEYS[event.key]);
  const scrolls = () => event.key in STEPS && !event.target.matches('input') && app.kui_scroll_dialog(STEPS[event.key]);
  if (!isUsed && !scrolls()) return;
  event.preventDefault();
  schedule();
});
// The browser can fire focus events while a frame is removing an element, and the app cannot be entered twice.
const setFocus = (id, ring) => queueMicrotask(() => {
  app.kui_focus(id, ring);
  schedule();
});
// An input matches :focus-visible after a click as well.
let byKeyboard = false;
addEventListener('keydown', () => { byKeyboard = true; }, true);
addEventListener('pointerdown', () => { byKeyboard = false; }, true);
const showsFocus = (target) => target.matches('input') ? byKeyboard : target.matches(':focus-visible');
main.addEventListener('focusin', ({ target }) => setFocus(Number(target.dataset.id), showsFocus(target) ? 1 : 0));
main.addEventListener('focusout', ({ relatedTarget }) => {
  if (!main.contains(relatedTarget)) setFocus(0, 0);
});
const setActive = (active) => () => {
  app.kui_active(active);
  schedule();
};
addEventListener('focus', setActive(1));
addEventListener('blur', setActive(0));

canvas.addEventListener('webglcontextlost', (event) => event.preventDefault());
canvas.addEventListener('webglcontextrestored', () => {
  setUpGpu();
  app.kui_restore();
  resize();
});
