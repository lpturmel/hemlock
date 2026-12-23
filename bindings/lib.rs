//! Safe host interface to the Blood display list, virtualization and input router.
//! All storage is retained by the caller. No callback crosses the ABI.
use std::ops::Range;

#[repr(C)]
#[derive(Clone, Copy, Default, Debug)]
pub struct Rect {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Target {
    pub bounds: Rect,
    pub block: u32,
    pub id: u64,
}

#[repr(C)]
#[derive(Clone, Copy, Default, Debug)]
pub struct Draw {
    pub bounds: Rect,
    pub kind: u32,
    pub tile: u32,
    pub texture: u32,
}

pub const PUSH_LAYER: u32 = 7;
pub const POP_LAYER: u32 = 8;

#[repr(C)]
#[derive(Clone, Copy, Default, Debug)]
pub struct Step {
    pub depth: u32,
    pub slot: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default, Debug)]
struct Cell {
    bounds: Rect,
    peak: u32,
    index: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default, Debug)]
pub struct Batch {
    pub kind: u32,
    pub first: u32,
    pub end: u32,
}
impl Batch {
    pub fn range(&self) -> Range<usize> {
        self.first as usize..self.end as usize
    }
}

const _: () = {
    assert!(size_of::<Rect>() == 16 && size_of::<Target>() == 32);
    assert!(size_of::<Draw>() == 28 && size_of::<Cell>() == 24);
    assert!(size_of::<Step>() == 8 && size_of::<Batch>() == 12);
};

unsafe extern "C" {
    fn hemlock_plan(
        d: *const Draw,
        n: usize,
        s: *mut Step,
        ns: usize,
        c: *mut Cell,
        nc: usize,
        b: *mut Batch,
        nb: usize,
    ) -> u32;
    fn hemlock_rows(count: u32, top: f32, bottom: f32, stride: f32) -> u64;
    fn hemlock_pick(
        t: *const Target,
        n: usize,
        x: f32,
        y: f32,
        ids: *mut u64,
        capacity: usize,
    ) -> u64;
    fn blood_last_trap_code() -> i32;
}

fn check_zero(result: u64) {
    if result == 0 {
        // SAFETY: the embedding runtime keeps the last failure on this thread.
        assert_eq!(unsafe { blood_last_trap_code() }, 0, "Blood runtime trap");
    }
}

/// Top and bottom are scroll-space boundaries, with padding already accounted for.
pub fn rows(count: usize, top: f32, bottom: f32, stride: f32) -> Range<usize> {
    // SAFETY: scalars only.
    let v = unsafe {
        hemlock_rows(
            count.try_into().expect("row count exceeds u32"),
            top,
            bottom,
            stride,
        )
    };
    check_zero(v);
    (v >> 32) as usize..v as u32 as usize
}

/// Returns (hover count, scroll count). If the latter exceeds ids.len(),
/// retry with that many slots. Earlier IDs still form the frontmost prefix.
pub fn pick(targets: &[Target], x: f32, y: f32, ids: &mut [u64]) -> (usize, usize) {
    assert!(targets.len() <= u32::MAX as usize);
    // SAFETY: independent borrowed slices with no escaping pointers.
    let v = unsafe {
        hemlock_pick(
            targets.as_ptr(),
            targets.len(),
            x,
            y,
            ids.as_mut_ptr(),
            ids.len(),
        )
    };
    check_zero(v);
    ((v >> 32) as usize, v as u32 as usize)
}

#[derive(Default)]
pub struct DisplayList {
    draws: Vec<Draw>,
    steps: Vec<Step>,
    cells: Vec<Cell>,
    batches: Vec<Batch>,
}

impl DisplayList {
    pub fn clear(&mut self) {
        self.draws.clear();
        self.steps.clear();
        self.batches.clear();
    }
    pub fn len(&self) -> usize {
        self.draws.len()
    }
    pub fn is_empty(&self) -> bool {
        self.draws.is_empty()
    }
    /// Returns the stable submission ID of this draw.
    pub fn push(&mut self, draw: Draw) -> u32 {
        let id = u32::try_from(self.len()).expect("too many commands");
        self.steps.clear();
        self.batches.clear();
        self.draws.push(draw);
        id
    }
    pub fn draws(&self) -> &[Draw] {
        &self.draws
    }
    /// Empty until the current command stream is successfully finished.
    pub fn steps(&self) -> &[Step] {
        &self.steps
    }
    /// Empty until the current command stream is successfully finished.
    pub fn batches(&self) -> &[Batch] {
        &self.batches
    }

    /// Storage is retained across frames. Invalid layer nesting is rejected.
    pub fn finish(&mut self) -> Result<(), &'static str> {
        let n = self.len();
        self.steps.resize(n, Step::default());
        if self.cells.len() < n {
            self.cells.resize(n, Cell::default());
        }
        self.batches.resize(n, Batch::default());
        // SAFETY: all four Vecs are separate allocations. Blood sees exactly
        // their initialized prefixes, makes no callbacks and retains nothing.
        let count = unsafe {
            hemlock_plan(
                self.draws.as_ptr(),
                n,
                self.steps.as_mut_ptr(),
                n,
                self.cells.as_mut_ptr(),
                n,
                self.batches.as_mut_ptr(),
                n,
            )
        };
        if count == 0 {
            self.steps.clear();
            self.batches.clear();
            check_zero(0);
            return Err("invalid Hemlock command stream");
        }
        self.batches.truncate(count as usize - 1);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inline_and_overflow_input() {
        let target = Target {
            bounds: Rect {
                right: 2.,
                bottom: 2.,
                ..Rect::default()
            },
            block: 0,
            id: 15,
        };
        let mut v = [target; 100];
        v[97].block = 2;
        v[91].block = 1;
        v[99].id = 65;
        let mut ids = [0; 4];
        assert_eq!(pick(&v, 1., 2., &mut ids), (3, 9));
        assert_eq!(ids, [65, 15, 15, 15]);
        assert_eq!(pick(&[], 0., 0., &mut []), (0, 0));
        assert_eq!(rows(1_000_000, 45., 121., 20.), 2..7);
    }

    #[test]
    fn invalid_or_incomplete_frames_have_no_schedule() {
        let mut list = DisplayList::default();
        list.push(Draw::default());
        list.finish().unwrap();
        assert_eq!(list.batches().len(), 1);
        list.push(Draw {
            kind: PUSH_LAYER,
            ..Draw::default()
        });
        assert!(list.steps().is_empty() && list.batches().is_empty());
        assert!(list.finish().is_err());
        assert!(list.steps().is_empty() && list.batches().is_empty());
        list.push(Draw {
            kind: POP_LAYER,
            ..Draw::default()
        });
        list.finish().unwrap();
        assert_eq!(list.steps().len(), 3);
        list.push(Draw {
            kind: 9,
            ..Draw::default()
        });
        assert!(list.finish().is_err());
        assert!(list.steps().is_empty() && list.batches().is_empty());
    }

    #[test]
    fn depth_slots_and_batches_match_brute_force() {
        let mut seed = 7331u32;
        let mut rand = || {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            seed >> 8
        };
        let mut list = DisplayList::default();
        for n in (0..140).chain([256, 511, 1024]) {
            list.clear();
            let mut depths = Vec::new();
            for _ in 0..n {
                let x = (rand() % 100) as f32;
                let y = (rand() % 100) as f32;
                let b = Rect {
                    left: x,
                    top: y,
                    right: x + 1. + (rand() % 25) as f32,
                    bottom: y + 1. + (rand() % 25) as f32,
                };
                let depth = list
                    .draws
                    .iter()
                    .zip(&depths)
                    .filter_map(|(d, &z)| {
                        let a = d.bounds;
                        (a.left < b.right
                            && b.left < a.right
                            && a.top < b.bottom
                            && b.top < a.bottom)
                            .then_some(z)
                    })
                    .max()
                    .unwrap_or(0u32)
                    + 1;
                depths.push(depth);
                list.push(Draw {
                    bounds: b,
                    kind: rand() % 7,
                    tile: if n % 2 == 0 {
                        rand() % 10
                    } else {
                        rand().rotate_left(13)
                    },
                    texture: rand() % 3,
                });
            }
            list.finish().unwrap();
            let mut ordered: Vec<_> = (0..n).collect();
            ordered.sort_by_key(|&i| (depths[i], list.draws[i].kind, list.draws[i].tile));
            let mut slots = [0usize; 7];
            let mut seen = 0;
            for batch in list.batches() {
                let texture = list.draws[ordered[seen]].texture;
                for slot in batch.range() {
                    let i = ordered[seen];
                    let d = list.draws[i];
                    assert_eq!((d.kind, d.texture), (batch.kind, texture));
                    assert_eq!(slot, slots[d.kind as usize]);
                    assert_eq!(list.steps[i].slot as usize, slot);
                    assert_eq!(list.steps[i].depth, depths[i]);
                    slots[d.kind as usize] += 1;
                    seen += 1;
                }
            }
            assert_eq!(seen, n);
        }
    }
}
