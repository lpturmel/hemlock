# Hemlock

Hemlock is a native UI library for Blood. Its core works on borrowed slices, accepts coordinates in points or pixels, and can be linked into a host as a static library. The same Blood functions serve both standalone programs and the C interface.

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
