# Desktop platforms

## What it is

What Windows and Linux need from `kui_desktop` that macOS does not: how a window reaches the GPU, where the setting for less motion is read, and how both are checked on GitHub's runners.

## Governing decisions

- [ADR 0002](../adr/0002-own-the-renderer-borrow-the-platform.md): winit and wgpu are borrowed, so what they ask for is followed here.
- [Issue #10](https://github.com/kihyun1998/kui/issues/10): which systems are checked, and what is left for a person ([issue #11](https://github.com/kihyun1998/kui/issues/11)).

## Design model

Chosen while building it, on 2027-01-01:

- wgpu gets winit's display handle. `render_to_pixels` has no window and gives none.
- `motion::is_reduced` and `motion::on_change` have one version per system and mean the same on each: one reads the setting now, the other calls back, on any thread, when it may have changed.
- On Linux both settings count: `reduced-motion` being 1, or `enable-animations` being false. A desktop may offer only one of them.
- Opening a window asks the desktop about up to two settings and waits at most three seconds for each answer. A desktop that gives no answer to the first is not asked about the second. The thread that watches for changes asks once more without a limit, so a later answer arrives as a change. One second was too short: on a runner the portal took longer than that to start for the first time, and the first frames moved.
- On Windows the setting is read and watched through Win32. `UISettings` of WinRT needs less code, but on a runner its `AnimationsEnabledChanged` did not bring motion back within ten seconds of the setting being changed with `SystemParametersInfoW`.
- winit is told that a frame is coming only right before it is presented, and a frame whose surface no longer fits the window is still shown before the surface is set up again. Both are described below, under *Reference behaviour*.
- `kui_web` builds no test program. It has no tests, and on Windows its test program does not link, because the functions it calls are given by the browser.
- `App::font` takes a reference or a `Vec` and no array by value. Every example passed its font as an array of 4.1 MB, which a debug build puts on the stack, and six of the seven ended at once on Windows with a stack overflow.

## Code

- `crates/kui_desktop/src/gpu.rs`: `Gpu::new`, `Gpu::draw`
- `crates/kui_desktop/src/motion.rs`: `is_reduced`, `on_change`
- `crates/kui/src/lib.rs`: `App::font`
- `checks/window/src/main.rs`, `checks/window/src/setting.rs`: the check
- `.github/workflows/check.yml`: what runs on GitHub

## Reference behaviour

Read on 2027-01-01 in the sources of `wgpu` 31.0.1, `winit` 0.30.13, `zbus` 5.19.3 and the main branches of the portals:

- wgpu needs the display handle for OpenGL. Without it, with OpenGL only, there was no adapter and the app panicked, under Wayland and under X11.
- xdg-desktop-portal has `org.freedesktop.appearance` `reduced-motion` since 1.21. It passes on what the desktop's own part answers. Those of GNOME and KDE answer it; the GTK one answers only `org.gnome.desktop.interface` `enable-animations`, and so do older desktops.
- `Read` of the portal is deprecated for `ReadOne`, which older portals do not have. It wraps the value twice.
- Under Wayland, after `Window::pre_present_notify`, winit sends no `RedrawRequested` until the compositor has answered the next frame. Called for a frame that was then not presented, it stops the window. With one draw made to fail, the knob of a switch stopped on its way.
- wgpu panics when a surface is configured while a texture taken from it is still held. `CurrentSurfaceTexture::Suboptimal` brings such a texture. Mesa returns it under X11 when the window no longer has the size of the surface, which was read in its source; 400 size changes on a runner did not bring it up.
- winit on Windows looks at `exit()` from `about_to_wait` only after the wait that follows. The watcher of a check therefore keeps its short wait when it closes the window.
- The main thread of a program has a stack of 1 MB on Windows by default. On macOS and Linux it is 8 MB.
- Windows sends `WM_SETTINGCHANGE` only to windows at the top level, and a window that is never shown counts.

Measured on the runners, on 2027-01-01:

- The software drivers (WARP on Windows, lavapipe on Linux) pass the pixel tests as they are, with no added tolerance.
- Chrome 159 makes no WebGL context without a graphics card unless it is started with SwiftShader. With SwiftShader only for WebGL it writes a warning to the console for every read of the canvas; as the driver for everything it does not. Its first start took over ten seconds.
- Five browser checks at once on the four processors of a runner failed the animation checks. One after another they pass.
- After an input the browser checks wait 150 ms and then for two animation frames. With a fixed wait alone, the dialog was once not there yet on a runner. Frames held back by 200 ms on a Mac gave the same failure, and failed "the app sees … while it is composed" in `form` too, which [issue #9](https://github.com/kihyun1998/kui/issues/9) had seen once without finding why.
- macOS sent three resize events with an unchanged size right after the first frame of a window. kui animates nothing in a frame in which the window was resized, so `cargo check-window moves` presses the switch again until the knob moves, for ten seconds at most.
- At the end of a page, Tab in headless Chrome sometimes stops at `body` before it starts over, on a plain page with two buttons as well.

`zbus` and the `windows` crate were in the dependency tree already, through `accesskit_unix` and `wgpu-hal`. Using them directly added no crate.

## Cross-cutting invariants

**None.**

## Blast radius

- The `watch` feature of `kui_desktop`: the Mac checks and the window check both close or end through it.

## Known holes / open

- A portal that takes longer than three seconds to start lets the first frames move. They stop once it answers.
- A surface that wgpu reports as lost is configured again and not created again, which wgpu asks for. No runner lost one.
- `cargo check-window follows` presses the switch in the first frame. A resize event right after it would hide an animation that should not be there. On the runners none did: with the setting ignored on purpose, the check failed on both systems.
- Linux desktops that do not answer through the portal are not asked in any other way.
- Under the bare compositor of the check, the example's window is 35 pixels shorter than the screen, which is the height of a title bar. None was seen, and no whole desktop was tried. It is on the list of [issue #11](https://github.com/kihyun1998/kui/issues/11).
