//! Calculation layer for the native Telegram screens. Buffers belong to the caller.
mod expenses;
mod wallet;

use core::{ptr, slice, str};

const SCALE: i64 = 1_000_000_000;

#[unsafe(no_mangle)]
pub static EXORA_RUST_CORE_MARKER: [u8; 28] = *b"ExoraGram.NativeRustCore.v1\0";

// Null is permitted for an empty Swift buffer. A non-empty input must refer to
// readable memory for the duration of the call.
unsafe fn input<'a>(bytes: *const u8, length: usize) -> Option<&'a [u8]> {
    if length == 0 { return Some(&[]); }
    if bytes.is_null() || length > isize::MAX as usize { return None; }
    Some(unsafe { slice::from_raw_parts(bytes, length) })
}

fn decimal_digits(digits: &[u8]) -> Option<i64> {
    digits.iter().try_fold(0i64, |value, &byte| {
        if !byte.is_ascii_digit() { return None; }
        value.checked_mul(10)?.checked_add(i64::from(byte - b'0'))
    })
}

fn parse_ton(bytes: &[u8]) -> Option<i64> {
    // Apple's whitespaceAndNewlineCharacterSet includes U+200B as well as the
    // Unicode White_Space scalars. Digits within the trimmed text must be ASCII.
    let trimmed = str::from_utf8(bytes).ok()?.trim_matches(|c: char| c.is_whitespace() || c == '\u{200b}').as_bytes();
    let separator = trimmed.iter().position(|b| matches!(b, b'.' | b','));
    let (whole, fraction) = match separator {
        Some(position) => (&trimmed[..position], &trimmed[position + 1..]),
        None => (trimmed, &[][..]),
    };
    if (whole.is_empty() && fraction.is_empty()) || fraction.len() > 9 { return None; }
    let fractional_nanos = decimal_digits(fraction)? * 10_i64.pow(9 - fraction.len() as u32);
    decimal_digits(whole)?.checked_mul(SCALE)?.checked_add(fractional_nanos)
}

/// # Safety
/// Nonempty input and a nonnull, aligned output must point to valid storage.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn exora_ton_parse(bytes: *const u8, length: usize, out: *mut i64) -> u8 {
    if out.is_null() { return 0; }
    let Some(amount) = (unsafe { input(bytes, length) }).and_then(parse_ton) else { return 0; };
    unsafe { out.write(amount); }
    1
}

/// # Safety
/// A nonnull output must be writable for the specified capacity.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn exora_ton_format(amount: i64, out: *mut u8, capacity: usize) -> usize {
    // Fill backwards so no heap allocation or floating-point conversion is needed.
    let mut buffer = [0_u8; 32];
    let mut start = buffer.len();
    let mut magnitude = amount.unsigned_abs();
    let mut end = start;
    if magnitude % SCALE as u64 != 0 {
        for _ in 0..9 {
            start -= 1;
            buffer[start] = b'0' + (magnitude % 10) as u8;
            magnitude /= 10;
        }
        while buffer[end - 1] == b'0' { end -= 1; }
        start -= 1;
        buffer[start] = b'.';
    } else {
        magnitude /= SCALE as u64;
    }
    loop {
        start -= 1;
        buffer[start] = b'0' + (magnitude % 10) as u8;
        magnitude /= 10;
        if magnitude == 0 { break; }
    }
    if amount < 0 {
        start -= 1;
        buffer[start] = b'-';
    }
    let formatted = &buffer[start..end];
    if capacity >= formatted.len() && !out.is_null() {
        unsafe { ptr::copy_nonoverlapping(formatted.as_ptr(), out, formatted.len()); }
    }
    formatted.len()
}

#[unsafe(no_mangle)]
pub extern "C" fn exora_animation_speed(speed: f64) -> f64 {
    if speed.is_finite() && speed > 0.0 { speed.clamp(0.5, 2.0) } else { 1.0 }
}

fn spatial(path: &[u8]) -> bool {
    let head = path.split(|&b| b == b'.').next().unwrap_or_default();
    matches!(head, b"position" | b"bounds" | b"frame" | b"transform" | b"sublayerTransform" | b"anchorPoint")
}

/// # Safety
/// The key path must point to a readable UTF-8 buffer of the indicated length.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn exora_animation_is_spatial(path: *const u8, length: usize) -> u8 {
    unsafe { input(path, length) }.is_some_and(spatial) as u8
}

/// # Safety
/// Input and both disjoint, aligned outputs must be valid through this call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn exora_animation_adjust(
    enabled: u8, speed: f64, smooth: u8, reduce_motion: u8, duration: f64,
    path: *const u8, length: usize, out_duration: *mut f64, out_smooth: *mut u8,
) -> u8 {
    if enabled == 0 || !duration.is_finite() || duration <= 0.0 || out_duration.is_null() || out_smooth.is_null() {
        return 0;
    }
    let Some(path) = (unsafe { input(path, length) }) else { return 0; };
    let scaled = duration / exora_animation_speed(speed);
    let scaled = if scaled.is_finite() && scaled > 0.0 { scaled } else { duration };
    let is_spatial = spatial(path);
    let reduce = reduce_motion != 0 && is_spatial;
    let effective = scaled.max(0.001);
    unsafe {
        out_duration.write(if reduce { effective.min(0.01) } else { effective });
        out_smooth.write((reduce || (smooth != 0 && (is_spatial || path == b"opacity"))) as u8);
    }
    1
}

#[unsafe(no_mangle)]
pub extern "C" fn exora_emoji_is_active(file_id: i64, has_expiration: u8, expiration: i32, timestamp: i32) -> u8 {
    (file_id != 0 && (has_expiration == 0 || timestamp < expiration)) as u8
}

#[unsafe(no_mangle)]
pub extern "C" fn exora_market_bounds_valid(any_currency: u8, has_min: u8, minimum: i64, has_max: u8, maximum: i64) -> u8 {
    let min = has_min != 0;
    let max = has_max != 0;
    ((!min || minimum >= 0) && (!max || maximum >= 0) && (!min || !max || minimum <= maximum)
        && (any_currency == 0 || (!min && !max))) as u8
}

#[unsafe(no_mangle)]
pub extern "C" fn exora_market_matches_price(price: i64, has_min: u8, minimum: i64, has_max: u8, maximum: i64) -> u8 {
    (price >= 0 && (has_min == 0 || price >= minimum) && (has_max == 0 || price <= maximum)) as u8
}
