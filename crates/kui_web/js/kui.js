const canvas = document.querySelector('canvas');
const main = document.querySelector('main');
const ATLAS = 2048;
const QUAD_BYTES = 64;

const VERTEX = `#version 300 es
layout(location = 0) in vec4 rect;
layout(location = 1) in vec4 params;
layout(location = 2) in vec4 color;
layout(location = 3) in vec4 uv;
uniform vec2 view;
out vec2 from_center;
out vec2 at_uv;
flat out vec2 half_size;
flat out vec4 fill;
flat out vec4 kind;
void main() {
  vec2 corner = vec2(gl_VertexID & 1, gl_VertexID >> 1);
  half_size = rect.zw * 0.5;
  float margin = params.z > 0.5 ? 0.0 : params.y * 1.5 + 1.0;
  from_center = (corner * 2.0 - 1.0) * (half_size + margin);
  vec2 at = rect.xy + half_size + from_center;
  gl_Position = vec4(at / view * vec2(2, -2) + vec2(-1, 1), 0, 1);
  at_uv = uv.xy + corner * uv.zw;
  fill = color;
  kind = params;
}`;
const FRAGMENT = `#version 300 es
precision highp float;
in vec2 from_center;
in vec2 at_uv;
flat in vec2 half_size;
flat in vec4 fill;
flat in vec4 kind;
uniform sampler2D atlas;
uniform float scale;
out vec4 result;
void main() {
  float coverage;
  if (kind.z > 0.5) {
    coverage = texture(atlas, at_uv).r;
  } else {
    vec2 corner = abs(from_center) - half_size + kind.x;
    float distance = length(max(corner, 0.0)) + min(max(corner.x, corner.y), 0.0) - kind.x;
    coverage = kind.y > 0.0 ? 1.0 - smoothstep(-kind.y, kind.y * 1.5, distance) : clamp(0.5 - distance * scale, 0.0, 1.0);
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
  for (let i = 0; i < 4; i++) {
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
function schedule() {
  if (scheduled) return;
  scheduled = true;
  requestAnimationFrame((now) => {
    scheduled = false;
    if (app.kui_frame(now)) schedule();
  });
}

const elements = new Map();
function describe(items) {
  const old = new Map(elements);
  items.forEach(([id, role, x, y, w, h, fontSize, label], i) => {
    let element = elements.get(id);
    if (!element) {
      element = document.createElement(role === 'button' ? 'button' : 'span');
      element.dataset.id = id;
      elements.set(id, element);
    }
    old.delete(id);
    if (element.textContent !== label) element.textContent = label;
    const line = fontSize ? `font-size:${fontSize}px;line-height:1.5;` : '';
    element.style.cssText = `left:${x}px;top:${y}px;width:${Math.ceil(w)}px;height:${h}px;${line}`;
    if (main.children[i] !== element) main.insertBefore(element, main.children[i] ?? null);
  });
  for (const [id, element] of old) {
    element.remove();
    elements.delete(id);
  }
}

const imports = {
  wake: schedule,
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
  describe: (at, length) => describe(JSON.parse(readText(at, length))),
};

const { instance } = await WebAssembly.instantiateStreaming(fetch('app.wasm'), { kui: imports });
app = instance.exports;
app.main(0, 0);

function resize() {
  app.kui_resize(innerWidth, innerHeight, devicePixelRatio);
  schedule();
}
resize();
addEventListener('resize', resize);

const pointer = (kind) => (event) => {
  if (app.kui_pointer(kind, event.clientX, event.clientY)) schedule();
};
addEventListener('pointermove', pointer(0));
addEventListener('pointerdown', (event) => { if (event.button === 0) pointer(1)(event); });
addEventListener('pointerup', (event) => {
  pointer(2)(event);
  if (event.pointerType !== 'mouse') pointer(3)(event);
});
addEventListener('pointercancel', pointer(3));
document.documentElement.addEventListener('pointerleave', pointer(3));

const buttonId = (event) => Number(event.target.closest?.('button')?.dataset.id ?? 0);
main.addEventListener('click', (event) => {
  const id = buttonId(event);
  if (id) app.kui_activate(id);
});
// The browser can fire focus events while a frame is removing an element, and the app cannot be entered twice.
const setFocus = (id) => queueMicrotask(() => {
  app.kui_focus(id);
  schedule();
});
main.addEventListener('focusin', (event) => setFocus(event.target.matches(':focus-visible') ? buttonId(event) : 0));
main.addEventListener('focusout', () => setFocus(0));

canvas.addEventListener('webglcontextlost', (event) => event.preventDefault());
canvas.addEventListener('webglcontextrestored', () => {
  setUpGpu();
  app.kui_restore();
  resize();
});
