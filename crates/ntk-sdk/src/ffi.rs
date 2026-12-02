//! The C client borrows its request and owns one response until it calls free.
use crate::{error, execute_json, ABI_VERSION};
use std::ffi::{c_char, CString};

#[no_mangle]
pub extern "C" fn ntk_abi_version() -> u32 {
    ABI_VERSION
}

/// # Safety
/// For a nonempty request, data must point to len contiguous readable bytes
/// for the duration of this call. Free the returned string with ntk_free_v1.
#[no_mangle]
pub unsafe extern "C" fn ntk_execute_v1(data: *const u8, len: usize) -> *mut c_char {
    let result = std::panic::catch_unwind(|| {
        if data.is_null() || len > isize::MAX as usize {
            return error("invalid_request", "invalid request pointer or length");
        }
        // SAFETY: the C caller guarantees this borrowed range, checked above for null/size.
        execute_json(unsafe { std::slice::from_raw_parts(data, len) })
    })
    .unwrap_or_else(|_| error("internal_error", "unexpected internal failure"));
    // The JSON serializer escapes embedded U+0000.
    CString::new(result)
        .expect("serialized JSON has no NUL bytes")
        .into_raw()
}

/// # Safety
/// response must be null or a live, unmodified pointer from this library's
/// ntk_execute_v1. Pass each owned response exactly once.
#[no_mangle]
pub unsafe extern "C" fn ntk_free_v1(response: *mut c_char) {
    if !response.is_null() {
        // SAFETY: ownership of the original CString is returned by the caller.
        drop(unsafe { CString::from_raw(response) });
    }
}
