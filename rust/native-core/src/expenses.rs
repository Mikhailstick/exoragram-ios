use core::{cmp::Ordering, mem, slice};

#[repr(C)]
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct ExoraExpenseKey {
    timestamp: i32,
    sequence: i32,
}

/// Writes indices in the original client's descending (timestamp, sequence) order.
/// Equal keys keep their input order, including in imported history.
///
/// # Safety
/// For a nonempty input, both arrays must be valid, aligned, nonoverlapping, and
/// contain `count` elements. The output must be initialized writable storage.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn exora_sort_expense_indices(
    keys: *const ExoraExpenseKey,
    count: usize,
    out: *mut usize,
) {
    if count == 0 || keys.is_null() || out.is_null()
        || count > isize::MAX as usize / mem::size_of::<ExoraExpenseKey>().max(mem::size_of::<usize>())
    { return; }
    let keys = unsafe { slice::from_raw_parts(keys, count) };
    let out = unsafe { slice::from_raw_parts_mut(out, count) };
    // Normally receipts were appended in chronological order. Never move receipt
    // bodies (which may contain an encoded gift and message entities).
    if keys.windows(2).all(|p| p[0] < p[1]) {
        for (dst, id) in out.iter_mut().zip((0..count).rev()) { *dst = id; }
        return;
    }
    for (index, dest) in out.iter_mut().enumerate() { *dest = index; }
    if !keys.windows(2).all(|p| p[0] >= p[1]) {
        out.sort_unstable_by(|a, b| match keys[*b].cmp(&keys[*a]) {
            Ordering::Equal => a.cmp(b),
            other => other,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn order_matches_prior_history_including_equal_and_extreme_values() {
        for raw in [
            &[][..], &[(0, 1)][..], &[(1, 1), (1, 2), (2, 3)][..],
            &[(8, 4), (5, 3), (5, 2), (1, 1)][..],
            &[(4, 8), (i32::MIN, 3), (4, 8), (i32::MAX, 1), (4, 9)][..],
        ] {
            let keys: Vec<_> = raw.iter().map(|&(timestamp, sequence)| ExoraExpenseKey { timestamp, sequence }).collect();
            let mut expected: Vec<_> = (0..raw.len()).collect();
            expected.sort_by_key(|&id| core::cmp::Reverse(raw[id]));
            let mut indices = vec![usize::MAX; raw.len()];
            unsafe { exora_sort_expense_indices(keys.as_ptr(), keys.len(), indices.as_mut_ptr()) };
            assert_eq!(indices, expected);
        }
    }
}
