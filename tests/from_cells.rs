use std::cell::UnsafeCell;

use unsafe_cell_slice::UnsafeCellSlice;

/// The cells of a mutable slice, made once: no mutable borrow is needed after this.
/// (`UnsafeCell<u8>` has the layout of `u8`; `UnsafeCell::from_mut` needs Rust 1.84.)
fn cells(data: &mut [u8]) -> &[UnsafeCell<u8>] {
    unsafe { &*(data as *mut [u8] as *const [UnsafeCell<u8>]) }
}

#[test]
fn from_cells_ser() {
    let mut data = vec![0u8; 4];
    {
        let slice = UnsafeCellSlice::from_cells(cells(&mut data));
        assert_eq!(slice.len(), 4);
        unsafe { slice.index_mut(1..3) }.copy_from_slice(&[7, 8]);
    }
    assert_eq!(data, [0, 7, 8, 0]);
}

#[test]
fn as_mut_ptr_ser() {
    let mut data = vec![0u8; 3];
    {
        let slice = UnsafeCellSlice::new(&mut data);
        let ptr = slice.as_mut_ptr();
        unsafe { ptr.add(2).write(5) };
        let first = unsafe { slice.index_mut(0..1) };
        first[0] = 4;
    }
    assert_eq!(data, [4, 0, 5]);
}

/// The case `from_cells` is for: a pointer and a length cross an interface (here, threads),
/// and each side makes its own slice over the same memory and writes only its own part.
/// Making each slice with `UnsafeCellSlice::new` would need a `&mut` over the whole
/// buffer on every thread at once, which Miri reports as a data race.
#[test]
fn from_cells_par() {
    let mut data = vec![0u8; 8];
    {
        let shared = UnsafeCellSlice::from_cells(cells(&mut data));
        let (ptr, len) = (shared.as_mut_ptr() as usize, shared.len());
        std::thread::scope(|s| {
            for part in 0..2 {
                s.spawn(move || {
                    let cells = std::ptr::slice_from_raw_parts(
                        (ptr as *mut u8).cast::<UnsafeCell<u8>>(),
                        len,
                    );
                    let slice = UnsafeCellSlice::from_cells(unsafe { &*cells });
                    let half = len / 2;
                    let mine = unsafe { slice.index_mut(part * half..(part + 1) * half) };
                    mine.fill(part as u8 + 1);
                });
            }
        });
    }
    assert_eq!(data, [1, 1, 1, 1, 2, 2, 2, 2]);
}
