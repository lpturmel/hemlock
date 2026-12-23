# Hemlock

Hemlock is a native UI library for Blood. Its core works on borrowed slices, accepts coordinates in points or pixels, and can be linked into a host as a static library. The same Blood functions serve both standalone programs and the C interface.

## Try it

[Hemlock Desktop](desktop/README.md) builds native windows, searchable lists and keyboard navigation in Blood. Swatches lets you scroll through 16,777,216 colors or jump to a hex prefix. It computes only the colors it needs to show.

![Swatches on macOS, showing a virtual color list and contrast inspector](desktop/swatches.png)

With [Blood 0.0.19](https://github.com/anomalyco/blood) and Xcode command line tools on Apple silicon, run these commands at the repository root.

```sh
blood pkg fetch
blood check
blood test
blood run swatch.main
```

The desktop package uses Blood's `ui` and `ui.app` for windowing, layout, text and platform rendering. The core below also works independently in hosts that already supply those facilities. The desktop tests exercise a warmed million-row list, including an assertion that a repeated redraw allocates nothing on the Blood heap. That assertion covers the headless list fixture.

## Core

Use Blood 0.0.19 on Apple silicon. The core has no external package dependencies.

```sh
cd core
blood check hemlock
blood test hemlock
mkdir -p ../target
blood build hemlock --release --emit staticlib --emit-header ../target/hemlock.h -o ../target/libhemlock.a
```

- `hemlock.visible_rows(count, offset, viewport, stride, overscan)` returns a half-open interval. It visits zero rows, regardless of list length.
- `hemlock.pick(targets, x, y, mut ids)` returns the lengths of the hover prefix and scroll chain. Targets are supplied in back-to-front paint order with their clips applied. A full output buffer still yields an exact count, so a host can use stack storage for common cases and retry for deep hierarchies.

For a native host, include the generated header. Never alias mutable buffers. The header lists the thread and trap APIs.

## Display lists

Submit pre-clipped draws back to front. Hemlock orders overlapping draws by depth, preserving shared edges and allowing disjoint draws to share a GPU pass. A layer can group a run of glyphs under one rectangle. Pipeline, tile and stable input order resolve ties. A texture change splits the current batch.

```text
kind    meaning
0–6     host pipelines, ordered by this numeric ID
7       push layer, with its aggregate bounds
8       pop layer
```

Call `hemlock.plan(draws, mut steps, mut cells, mut batches)` with one slot per command in each buffer. On success use the first returned number of batches. For each ordinary draw at index i, move its payload to `steps[i].slot` within that pipeline. Draw each batch's `first..end` in the returned order. Keep the arrays for the next frame. The planner borrows 44 bytes of scratch and output per command, with a 28-byte input record. Texture data and GPU structs stay host-side.

The planner reuses the overlap index as scratch space for a stable radix sort. It skips bytes shared by every key, uses one 1 KiB stack histogram, and switches to insertion sort at 24 draws or fewer. Each key keeps all 32 bits of depth, three bits of pipeline and 32 bits of tile. Appending a new draw invalidates the previous schedule. Call `finish()` before reading steps or batches in Rust.

The C entry point `hemlock_plan` returns the number of batches plus one, reserving zero for failure. `hemlock_rows` and `hemlock_pick` return two packed 32-bit counts, high word first. The optional Rust bindings in [bindings](bindings/lib.rs) manage these buffers and invoke the installed Blood compiler during Cargo builds. Run `cargo test` to check the ABI, deep hit chains and the planner against an independent quadratic overlap oracle and a stable reference sort. The core has no Rust dependencies.
