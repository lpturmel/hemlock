# Hemlock Native on Apple silicon

This package owns AppKit windows, input, menus, file URLs, pasteboard integration and Metal presentation. Blood sends Objective-C messages with typed signatures and links the system frameworks listed in `package.blood`. No custom bridge is required.

Add the native and ink packages to your Blood workspace and declare both as dependencies with `allow_ffi: true`. For a Git dependency, authorize the four entry points `hemlock_native_open_urls`, `hemlock_native_drag_source`, `hemlock_native_drag_enter` and `hemlock_native_drop` in `allow_callbacks` on the native dependency.

## Smoke test

Use this as `main.blood` in a workspace member named `smoke`. Build with `blood build smoke.main --release -o ./smoke`. Run `/usr/bin/time -l ./smoke` to measure a cold launch and 60 presentations, including time spent waiting for the compositor. This is a smoke workload, not a measure of independent GPU throughput.

```blood
namespace smoke

pub fn main() {
    provide { hemlock.native.Mac, hemlock.ink.Graphics } {
        let app = hemlock.native.start(true)
        let win = hemlock.native.open(app, hemlock.native.Options {
            title: "Hemlock", width: 900, height: 560
        })
        let i = 0u32
        while i < 60 && hemlock.native.visible(win) {
            let _ = hemlock.native.refresh(mut win)
            assert win.pixels != 0
            let c = hemlock.ink.begin(win.pixels, win.pixel_width, win.pixel_height, win.stride, win.scale)
            c.clear()
            c.fill(0.0, 0.0, 220.0, 560.0, 0.0, 0x13131659)
            c.fill(225.0, 7.0, 668.0, 546.0, 8.0, 0x1c1c1fff)
            c.fill(240.0, 270.0, 10.0 * (i+1).to_f32(), 12.0, 5.0, 0x0a84ffff)
            c.end()
            hemlock.native.present(mut win)
            let _ = hemlock.native.poll(mut app, 0.0)
            i += 1
        }
        hemlock.native.close(mut win)
        hemlock.native.stop(mut app)
    }
}
```

## Lifecycle and input

- Run on the main thread. Use `start(false)` for interactive windows. The example uses capture mode, which ignores mouse events, avoids activation and refuses modal prompts. One application owns the device, command queue and autorelease pool. Close each window once, then stop the application.
- `refresh` returns true on a resize or backing-scale change. The framebuffer is a shared Metal buffer with a 256-byte-aligned row stride. Draw premultiplied BGRA8 into its mapping and finish drawing before presentation. Each blit covers the visible pixels. Call `refresh` before each paint. It waits only when the previous transfer is still in flight. Reacquire the pointer after resize.
- Paint only dirty frames. `poll` waits up to the requested number of seconds and returns a single event. Check its window ID when using multiple windows. Kind 0 means an idle or system event. Keyboard and mouse kinds follow NSEventType. Positions are in points relative to the top left. Positive wheel Y moves toward the start of a list.
- Menu shortcuts arrive as key-down events. Kind 102 carries a command ID in `key`. Kind 100 contains paths opened by Finder. Kind 101 carries dropped files in `paths`, with `option` set when a copy is required. The app chooses the destination and performs file operations. Call `drag_files` from a primary drag event.
- `request_folder_viewer` requires confirmation with Cancel selected by default. A true result means NSWorkspace received a request. macOS can decline or ask again. `folder_viewer` reads the current association.

Run `blood test hemlock.native` for the headless cases. They never modify the pasteboard or the system folder association.
