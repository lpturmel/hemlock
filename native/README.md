# Hemlock Native on Apple silicon

This package owns AppKit windows, input, menus, file URLs, pasteboard integration and Metal compute dispatch. Blood sends Objective-C messages with typed signatures and links the system frameworks listed in `package.blood`. No custom bridge is required.

Add the native and ink packages to your Blood workspace and declare both as dependencies with `allow_ffi: true`. For a Git dependency, authorize the four entry points `hemlock_native_open_urls`, `hemlock_native_drag_source`, `hemlock_native_drag_enter` and `hemlock_native_drop` in `allow_callbacks` on the native dependency.

## GPU windows

`open_gpu` compiles the supplied Metal source and keeps the last pipeline on the app delegate for reuse by other windows. Each window owns a shared command buffer and its own Metal layer. The `hemlock_frame` kernel consumes commands at buffer index 0 and writes BGRA8Unorm pixels into the drawable at texture index 0. It runs in 16 × 16 threadgroups and must reject out-of-bounds threads. The CPU neither maps the window pixels nor uploads a completed frame.

Call `refresh` before recording. It waits for any previous command buffer that still owns the mapping and updates the drawable size. After `present_gpu` accepts a frame, `gpu_buffer()` returns zero until the next refresh. A transient drawable failure marks the window dirty for a later retry. The app should close the window on shutdown even if the last command buffer is still in flight.

The initial mapping holds 1 MiB. Use `win.reserve_gpu(bytes)` to grow it and keep the existing data. If you will rebuild the entire atlas, use `win.replace_gpu(bytes)` to skip copying the old mapping on growth. Both calls leave the existing mapping intact on failure. Reacquire the address after a successful call. Initialize the Ink atlas with `reset_gpu` after allocating or replacing a mapping. Check `c.gpu_ok()` after `c.end()`. On overflow, reset the atlas or grow the buffer and record the entire frame again before submitting it.

## Compile during startup

An application with other startup work can overlap Metal compilation with AppKit initialization. Include `hemlock.native.Compiler`, `hemlock.native.Mac` and `std.tasks.PoolTasks` in the root provider. Only the compiler service is shared with the worker. It creates its own autorelease pool and never accesses the app or a window.

```blood
scope {
    let compile = fork { hemlock.native.prepare_gpu(hemlock.ink.shader()) }
    let app = hemlock.native.start(false)
    // Install menus or set up other main-thread state here.
    let prepared = std.tasks.Task.join_ok(move compile)
    let _ = hemlock.native.install_gpu(app, move prepared)
    // Use open_gpu and run the event loop as usual.
    hemlock.native.stop(mut app)
}
```

Consume the result once. If startup is abandoned, call `hemlock.native.discard_gpu(move prepared)`. Installation on the main thread accepts a pipeline only when it belongs to the app's exact Metal device. Empty input, a missing device, compilation failure and device changes all leave the cache untouched. `open_gpu` checks the complete source string and compiles on demand if it cannot reuse the cached pipeline. Install the result before opening the first window to avoid duplicate work.

## Smoke test

Use this as `main.blood` in a workspace member named `smoke`. Build with `blood build smoke.main --release -o ./smoke`. Run `/usr/bin/time -l ./smoke` to measure a cold launch and 60 presentations, including time spent waiting for the compositor. Use the offscreen path below for GPU execution time.

```blood
namespace smoke

pub fn main() {
    provide { hemlock.native.Mac, hemlock.ink.Graphics } {
        let app = hemlock.native.start(true)
        let win = hemlock.native.open_gpu(app, hemlock.native.Options {
            title: "Hemlock", width: 900, height: 560
        }, hemlock.ink.shader())
        assert win.gpu_ready()
        hemlock.ink.reset_gpu(win.gpu_buffer(), win.gpu_capacity())
        let i = 0u32
        while i < 60 && hemlock.native.visible(win) {
            let _ = hemlock.native.refresh(mut win)
            let c = hemlock.ink.begin_gpu(win.gpu_buffer(), win.gpu_capacity(),
                win.pixel_width, win.pixel_height, win.scale)
            c.clear()
            c.fill(0.0, 0.0, 220.0, 560.0, 0.0, 0x13131659)
            c.fill(225.0, 7.0, 668.0, 546.0, 8.0, 0x1c1c1fff)
            c.fill(240.0, 270.0, 10.0 * (i+1).to_f32(), 12.0, 5.0, 0x0a84ffff)
            c.end()
            assert c.gpu_ok()
            if hemlock.native.present_gpu(mut win) { i += 1 }
            let _ = hemlock.native.poll(mut app, 0.0)
        }
        hemlock.native.close(mut win)
        hemlock.native.stop(mut app)
    }
}
```

## Offscreen verification

`gpu_target(width, height, shader)` uses the same kernel and command mapping as a window, with a shared texture for readback. Call `draw_gpu(mut target)` to submit and wait, then use `target.gpu_time_ns()` for command-buffer execution time. A zero value means timestamps were unavailable. CPU recording, queueing and waiting are outside that interval. Wall time around `draw_gpu` includes submission, completion and two boxed timestamp queries. Only the offscreen path queries these counters. To inspect pixels separately, call `read_gpu(target, address, stride)` with a writable BGRA8 destination of at least `stride * height` bytes. Use `close(mut target)` when finished.

## Lifecycle and input

- Run on the main thread. Use `start(false)` for interactive windows. The example uses capture mode, which ignores mouse events, avoids activation and refuses modal prompts. One application owns the device, command queue and autorelease pool. Close each window once, then stop the application.
- `refresh` returns true on a resize or backing-scale change. The separate compatibility path for existing bitmap clients uses `open`, `win.pixels` and `present` with a 256-byte-aligned row stride. GPU windows leave this bitmap address and stride at zero.
- Paint only dirty frames. `poll` waits up to the requested number of seconds and returns a single event. Check its window ID when using multiple windows. Kind 0 means an idle or system event. Keyboard and mouse kinds follow NSEventType. Positions are in points relative to the top left. Positive wheel Y moves toward the start of a list.
- Menu shortcuts arrive as key-down events. Kind 102 carries a command ID in `key`. Kind 100 contains paths opened by Finder. Kind 101 carries dropped files in `paths`, with `option` set when a copy is required. The app chooses the destination and performs file operations. Call `drag_files` from a primary drag event.
- `request_folder_viewer` requires confirmation with Cancel selected by default. A true result means NSWorkspace received a request. macOS can decline or ask again. `folder_viewer` reads the current association.

Run `blood test hemlock.native` for the headless cases. They never modify the pasteboard or the system folder association. The offscreen test exercises dispatch, growth, readback and cleanup wherever a device is present. To require hardware even on a headless runner, disable cached test results and run the following command.

```sh
HEMLOCK_REQUIRE_METAL=1 BLOOD_NO_VERDICT_CACHE=1 blood test hemlock.native --release
```
