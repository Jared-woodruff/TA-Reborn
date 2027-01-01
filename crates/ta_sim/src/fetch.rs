//! Telling the processor what is read next.
//!
//! A battle of thousands of units does not fit the processor's caches: a pass over the units, one after the other, spent
//! more of its time waiting for memory than working. They are gone through by their slots, though, so what the next ones
//! are read for can be on its way while this one is worked on. It changes nothing but the time a tick takes.

/// Memory comes to the processor in pieces of so many bytes (some have larger ones: these are parts of those).
const LINE: usize = 64;

/// Has all of `what` brought near without waiting for it (nothing where the processor's kind is not known here).
#[inline(always)]
pub(crate) fn fetch<T>(what: &T) {
    fetch_bytes(what, size_of::<T>());
}

/// The same of a list's first things, as far as `most` bytes.
#[inline(always)]
pub(crate) fn fetch_list<T>(list: &[T], most: usize) {
    fetch_bytes(list.as_ptr(), size_of_val(list).min(most));
}

/// The same of the first `bytes` at `start`, whatever is there (nothing, past a list's end: that does no harm).
#[inline(always)]
pub(crate) fn fetch_bytes<T>(start: *const T, bytes: usize) {
    let start = start.cast::<i8>();
    for at in (0..bytes).step_by(LINE) {
        let line = start.wrapping_add(at);
        // SAFETY: a hint alone. It reads nothing the program sees, and faults at no address.
        #[cfg(target_arch = "x86_64")]
        unsafe {
            core::arch::x86_64::_mm_prefetch::<{ core::arch::x86_64::_MM_HINT_T0 }>(line);
        }
        // SAFETY: as above.
        #[cfg(target_arch = "aarch64")]
        unsafe {
            core::arch::asm!("prfm pldl1keep, [{line}]", line = in(reg) line, options(nostack, preserves_flags, readonly));
        }
        #[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64")))]
        let _ = line;
    }
}
