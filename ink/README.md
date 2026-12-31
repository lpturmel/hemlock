# Ink on Metal

Ink records frames in Blood and dispatches [Metal Shading Language source](shader.blood) through [Hemlock Native](../native/README.md). The kernel reads commands and source assets from one shared buffer and writes each output pixel once. The window path has no CPU framebuffer, final-frame upload or readback.

## Drawing a frame

1. Create a window with `hemlock.native.open_gpu` and `hemlock.ink.shader()`. Check `win.gpu_ready()`. Initialize its mapping with `hemlock.ink.reset_gpu(win.gpu_buffer(), win.gpu_capacity())`.
2. Call `hemlock.native.refresh(mut win)` before drawing. This fences access to the command buffer and updates the pixel dimensions on resize.
3. Call `hemlock.ink.begin_gpu(win.gpu_buffer(), win.gpu_capacity(), win.pixel_width, win.pixel_height, win.scale)`. Draw in logical points with the same `Canvas` methods used by the bitmap backend. Match each `clip` with a `restore`. Call `end()` once.
4. Submit with `hemlock.native.present_gpu(mut win)` only if `canvas.gpu_ok()` is true. An overflowing frame must be recorded again. First reset to evict stale entries. If the frame still overflows, grow with `win.replace_gpu(bytes)`, reset the new mapping and retry. The application controls the memory limit. A failed reservation preserves the previous allocation.
5. Close the window before stopping its app. Never keep an address across a reservation, presentation, refresh or close.

## How pixels reach the window

- Blood stores a clipped rectangle, its original coordinates and the operation parameters for each draw. At the end of recording it walks the commands backwards, prepending references to intersected tiles. The result preserves the order of overlapping draws. Metal dispatches four 16 × 16 threadgroups per full tile.
- The shader evaluates panel distance, border coverage, text and vector masks, bilinear image filtering, clipping and alpha blending. A thread holds its intermediate color in registers. It rounds each layer to the same byte values as the reference before writing the BGRA8 drawable.
- CoreText shapes text on the CPU and supplies coverage on cache misses. Integer translations reuse the same cached run. Smoothing, scale, fractional position, font, color and truncation parameters affect the key. CoreGraphics supplies small reusable coverage masks for native rounded paths. ImageIO and the icon worker decode image assets. Metal samples and composites these inputs.
- Ordinary text uses a 96 KiB opaque DeviceGray scratchpad. Each glyph track needs one byte of coverage per pixel. A flag per column preserves the drawing order of overlapping stems. Color glyphs keep their native channels. Vector icon masks use 16 bits per pixel to retain the full four-sample sum.
- The shared allocation reserves 104 KiB for the header, filter table and 3,584 lookup slots. Coverage and text replay records grow from the front. Commands grow from the end. Replacing a lookup entry never invalidates another command in the same frame. Changing scale invalidates cached coverage. Each window can use its own scale and atlas.
- `hemlock.ink.begin` and `hemlock.native.open` are explicit bitmap APIs. Use these for CPU image generation or for an independent reference in a regression test.

## Packed icon masks

After the leading `!`, read pairs of digits from `0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz-_`. In a regular pair the high two bits store the run length minus one. The remaining ten bits store the sum of four coverage samples, from 0 to 1020. A `~` followed by one digit encodes a transparent run of five plus the digit value, up to 68 pixels. Runs continue across scanlines. Existing masks keep their original representation. Both the software renderer and the Metal atlas decode the same stream.

## Prefetching icons

While preparing the first frame, call `cache.prefetch_type(kind, size, scale)` for file types, `cache.prefetch_icon(path, size, scale)` for path-specific icons or `cache.prefetch_image(path, side, scale)` for thumbnails. These calls use the same worker and keys as painting. `hemlock.native.display_scale(display)` supplies an initial hint. A window on a different scale requests the right resolution during drawing.

The worker stores the four source texels sampled at each output pixel for square icons displayed below half their source resolution. A 256 × 256 icon at 18 physical pixels needs 5,184 bytes of samples instead of 262,144. The filter uses the original dimensions and unmodified premultiplied color bytes. The worker never scales thumbnails or icons a second time.

For files that can change in place, pass the same `FileVersion` from the directory snapshot to `prefetch_image_at` and `rounded_image_at`, or to `prefetch_icon_at` and `icon_at`. A version change schedules a replacement on the worker. Drawing continues to use the previous pixels until the new decode arrives. A late result for an older request is discarded.

`cache.busy()` covers pending decodes and queued repaint notifications. Drain `cache.poll()` before drawing. Use `cache.misses()` to detect missing fixtures in warmed tests.

## Check on Apple silicon

Run from the repository root with Blood 0.0.25. The operating system compiles the shader through Metal at runtime. An offline shader compiler is unnecessary.

```sh
blood pkg fetch
blood check
HEMLOCK_REQUIRE_METAL=1 BLOOD_NO_VERDICT_CACHE=1 blood test --release
blood build ink_compare.main --release --opt z --lto full -o target/ink-compare
MTL_DEBUG_LAYER=1 target/ink-compare
```

The [comparison program](../examples/compare/main.blood) draws through both backends at 1× and 2×. It compares all BGRA bytes, including transparency, before and after reusing cached glyphs. It exits with status 1 on any difference. Test-only readback happens after GPU completion.
