# Hemlock Desktop

A Blood window, searchable lists and keyboard navigation for data-heavy desktop tools. Row layout uses the same [visible range function](../core/list.blood) as the library's native interface. Blood's `ui` and `ui.app` packages supply the retained scene, events and window host. On macOS the host uses AppKit, CoreText and Metal.

## Run Swatches

Use Blood 0.0.19 and the Xcode command line tools on Apple silicon. From the repository root, run the following commands.

```sh
blood pkg fetch
blood check
blood test hemlock.desktop swatch
blood run swatch.main
```

[Swatches](../examples/index/main.blood) lets you browse all 16,777,216 sRGB colors without storing an array of colors. An odd multiplier permutes the suffix of each hex code. This gives neighboring rows distinct hues while keeping every color reachable exactly once. For a smaller release executable, run the following build.

```sh
mkdir -p target
blood build swatch.main --release --opt z --lto thin -o target/Swatches
```

| Input | Result |
| --- | --- |
| Click or ↑ ↓ | Select a color |
| Wheel or trackpad | Scroll without moving the selection |
| Home, End, Page Up, Page Down | Jump to a boundary or move by one viewport |
| ⌘F | Focus the hex filter. Try `#D8`, `d83b` or a complete six-digit color |
| Escape | Clear the filter and release keyboard focus |

The details pane hides below 440 points wide. The two contrast ratios describe the selected color against pure white and black.

## Create a list

Keep the list in your app state. Pass your viewport height after subtracting any headers or padding. Hemlock constructs only the visible rows and an optional margin. The row body receives the backing row number and selection state.

```blood
namespace demo

fn draw(list: hemlock.desktop.List, mut v: ui.View<hemlock.desktop.ListEvent>) {
    let vp = hemlock.desktop.Viewport { height: v.height(), stride: 32.0 }
    hemlock.desktop.navigation(mut v, vp) { ev => ev }
    hemlock.desktop.uniform_list(
        mut v, "results", list, vp, hemlock.desktop.ListStyle {}, { ev => ev }
    ) { mut v, row, _ =>
        v.label("Row $row")
    }
}

fn update(mut list: hemlock.desktop.List, move ev: hemlock.desktop.ListEvent,
          mut _cmds: ui.Cmds<hemlock.desktop.ListEvent>) {
    list.apply(ev)
}

pub fn main() -> u8 {
    provide { ui.WindowHost } {
        let list = hemlock.desktop.List { count: 1000000 }
        hemlock.desktop.run("Rows", 420.0, 640.0, move list, draw, update)
    }
}
```

Use [the example manifest](../examples/index/package.blood) as a starting point in the same workspace. Change the name, entry and relative path for your package. Add the new directory to [workspace.blood](../workspace.blood) and run `blood pkg lock`.

## Input and data

- `List.shown(vp)` returns a `ui.ListAt`. The scroll origin is a double, so a single point remains meaningful near the end of a 16-million-row list. Only the offset within the anchor row enters the single-precision layout engine.
- `List.apply(event)` clamps scroll input and reveals explicitly selected rows. `List.resize(count, vp)` normalizes stale selection after a data change. A zero-height viewport or a stride under one point displays no rows.
- `uniform_list` handles pointer selection, wheel input, hover styling and accessibility flags. Use `ListStyle` for row padding, spacing, hover colors and selected backgrounds. Leave the row height to the viewport.
- Bind `navigation` once for the active pane. Other panes can use the same component with their own window or focus-specific key bindings.
- `search` sends text edits, focus and clear requests. Pass them to `apply_search` in the update function. It returns true when the query changes. Set `SearchStyle.shortcuts` to false to supply your own shortcuts.
- For an in-memory snapshot, `Projection.all(count)` starts with no index allocation. Call `projection.filter(mut list, viewport) { i => … }` when the query changes. Map visible rows with `projection.source(row)`. Matching source indices stay in input order, with four bytes per index plus spare vector capacity. `projection.reset(mut list, viewport)` releases the index. Both operations try to retain the selected source row.
- A projection scan is synchronous. Keep disk access and expensive filtering off the drawing path. For very large data sets use a direct index calculation as in [palette.blood](../examples/index/palette.blood), or switch snapshots when worker results arrive.

The [list tests](list_tests.blood) drive a headless scene with actual input events. The [example tests](../examples/index/view_tests.blood) cover the same draw and update functions used by the window, including Command-F, text input, reset and resizing.
