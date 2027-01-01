# Own the renderer and the web, borrow the desktop platform and fonts

kui writes its own 2D renderer, layout, state and widgets, and its own WebGL2 and hidden-DOM layer for the web. On the desktop it uses wgpu for the GPU, winit for windows and AccessKit to describe a window to assistive technology, and everywhere it uses HarfRust and skrifa for fonts. We own what decides how kui looks and feels, and borrow what would end up the same if we rewrote it.

The web is ours because the borrowed parts are weakest there. One triangle compressed to 536 KB with wgpu's WebGL2 support and 20 KB with glow, and winit 0.30 has no text composition in a browser.

## Consequences

- `kui_core` describes the screen once, for the hidden DOM and for AccessKit, and depends on neither.
- A GPU API is reached only through the `Backend` trait in `kui_core`, so a hand-written Metal or GLES backend can replace wgpu without touching the rest.
- The two backends hold the same shader twice, in WGSL and GLSL. They must be changed together.
- winit has open Korean composition issues on the desktop ([#3095](https://github.com/rust-windowing/winit/issues/3095), [#4905](https://github.com/rust-windowing/winit/issues/4905)) and none of the composition support iOS needs ([#4592](https://github.com/rust-windowing/winit/issues/4592)). Revisit winit before mobile.
