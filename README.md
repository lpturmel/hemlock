# Hemlock

Hemlock is a native UI library for Blood. Its core works on borrowed slices, accepts coordinates in points or pixels, and can be linked into a host as a static library. The same Blood functions serve both standalone programs and the C interface.

## Native macOS

[Hemlock Native](native/README.md) owns the AppKit event pump, menus, window lifetime, drag and drop, clipboard and Metal presentation. Hemlock Ink uses CoreText and CoreGraphics directly from Blood. It draws into a premultiplied BGRA surface owned by the host. A shared Metal buffer carries pixels to the drawable with a blit. CPU work includes layout, glyph masks and compositing. This backend does not use an external widget toolkit.

Use `hemlock.Elements` to route events from `hemlock.native.poll`. Create a canvas with `hemlock.ink.begin` after a window resize or application invalidation. Paint in logical points, call `canvas.end()`, then present. The window owns its backing memory. Close the canvas before resizing or closing the window. The [native guide](native/README.md) includes a 60-frame example.

The image cache accepts file and type icons as well as bounded thumbnails. Run `Cache.serve` on a worker, poll for completed images on the UI thread and call `stop` before joining. Release the cache after all workers return.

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

## Keyboard navigation and selection

`hemlock.navigate(count, cursor, action)` computes a zero-based destination without reading any rows. Use `.Items(delta)` for a list or horizontal grid movement, `.Rows { delta, columns }` to move vertically, and `.First` or `.Last` for the edges. A page jump uses the same action with a larger delta.

With no cursor, forward movement starts at the first item and backward movement at the last. Vertical moves keep the current column when possible. Moving down into a short final row lands on its last item. An empty model or a vertical move that stays on the same row returns `.None`, leaving the previous selection intact. Linear moves clamp to the nearest endpoint.

```blood
let cursor = hemlock.navigate(7, .Some(4), .Rows { delta: 1, columns: 3 })
assert cursor == Option.Some(6u32)
let range = hemlock.selection_range(7, .Some(1), cursor ?? 0u32)
assert range.first == 1 && range.end == 7 && range.contains(6)
```

`selection_range` includes the fixed anchor and moving target, returning a half-open `Span`. A missing anchor selects just the target. An invalid target yields an empty span. Both functions use constant time and space, including for a selection spanning the entire `u32` item count.

In Hemlock Desktop, hold Shift with ↑, ↓, Home, End, Page Up or Page Down to extend a selection. `list.selected` tracks the moving endpoint. `list.selected_range()` includes the offscreen rows. The row callback receives the selection state for that row. Programmatic actions can set `ListEvent.extend` to true.

For direct C calls, `hemlock_navigate` accepts operation codes 0 through 3 for Items, Rows, First and Last respectively. Its optional cursor and return value encode a present index as index plus one, reserving zero for absence. `hemlock_selection_range` uses that encoding for the optional anchor. It accepts a zero-based target and returns the zero-based first and exclusive end in the high and low halves of a `uint64_t`.

## Display lists

Submit pre-clipped draws back to front. Hemlock orders overlapping draws by depth, preserving shared edges and allowing disjoint draws to share a GPU pass. A layer can group a run of glyphs under one rectangle. Pipeline, tile and stable input order resolve ties. A texture change splits the current batch.

```text
kind    meaning
0–6     host pipelines, ordered by this numeric ID
7       push layer, with its aggregate bounds
8       pop layer
```

Call `hemlock.plan(draws, mut steps, mut cells, mut batches)` with one slot per command in each buffer. On success use the first returned number of batches. For each ordinary draw at index i, move its payload to `steps[i].slot` within that pipeline. Draw each batch's `first..end` in the returned order. Keep the arrays for the next frame. The planner borrows 44 bytes of scratch and output per command, with a 28-byte input record. Texture data and GPU structs stay host-side.

The planner reuses the overlap index as scratch space for a stable radix sort. It skips bytes shared by every key, uses one 1 KiB stack histogram, and switches to insertion sort at 24 draws or fewer. Each key keeps all 32 bits of depth, three bits of pipeline and 32 bits of tile. Appending a new draw invalidates the previous schedule.

The C entry point `hemlock_plan` returns the number of batches plus one, reserving zero for failure. `hemlock_rows` and `hemlock_pick` return two packed 32-bit counts, high word first.

## Elements and focus

Use one `hemlock.Elements` per window. Call `begin(width, height)` on redraw, add elements in paint order, and surround nested viewports with `push_clip` and `pop_clip`. Only visible elements participate in focus traversal. Calling `route(x, y)` returns the frontmost target and enclosing scroll handler independently. Storage is reused on the next frame.

`hemlock.Selection` represents a range with sparse toggles. `all(n)` and extending a selection across millions of items take constant space. Use `select(n, row, .Toggle)` for independent additions or removals and `step(n, direction, extend)` for keyboard movement. Clear the selection or reconcile it by identity when the data changes.

The optional Cargo bridge was retired after 0.1. Consumers pinned to commit `4731dfa` can continue to use that revision.
