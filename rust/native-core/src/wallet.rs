const INVALID_AMOUNT: i32 = 1;
const OVERFLOW: i32 = 2;
const UNSUPPORTED_CURRENCY: i32 = 3;
const ALREADY_PURCHASED: i32 = 4;
const TRANSFER_TOO_LARGE: i32 = 5;
const INSUFFICIENT_BALANCE: i32 = 6;
const EXHAUSTED_IDS: i32 = 7;

/// # Safety
/// `result` must point to one writable i64 or be null. Errors leave it untouched.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn exora_wallet_grant(amount: i64, balance: i64, result: *mut i64) -> i32 {
    if amount <= 0 || result.is_null() { return INVALID_AMOUNT; }
    let Some(next) = balance.checked_add(amount) else { return OVERFLOW; };
    unsafe { result.write(next) };
    0
}

/// Preserves the original ledger's error precedence when several conditions fail.
/// The caller deduplicates request UUIDs before calling and appends the receipt
/// only after the debit succeeds.
///
/// # Safety
/// `balance_after` must point to a writable i64 or be null.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn exora_wallet_spend(
    cost: i64, available: i64, sequence: i32, is_ton: bool, is_collectible: bool,
    is_stars_transfer: bool, has_collectible_id: bool, collectible_id: i64,
    already_purchased: bool, balance_after: *mut i64,
) -> i32 {
    if cost <= 0 || balance_after.is_null() { return INVALID_AMOUNT; }
    if is_ton && !is_collectible { return UNSUPPORTED_CURRENCY; }
    if has_collectible_id {
        if !is_collectible || collectible_id <= 0 { return INVALID_AMOUNT; }
        if already_purchased { return ALREADY_PURCHASED; }
    }
    if is_stars_transfer && cost > i64::from(i32::MAX) { return TRANSFER_TOO_LARGE; }
    if available < cost { return INSUFFICIENT_BALANCE; }
    if sequence >= 1_000_000_000 { return EXHAUSTED_IDS; }
    unsafe { balance_after.write(available - cost) };
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_grants_and_overflow_leave_input_untouched_on_failure() {
        let mut balance = -1;
        unsafe {
            assert_eq!(exora_wallet_grant(0, 7, &mut balance), INVALID_AMOUNT);
            assert_eq!(exora_wallet_grant(1, i64::MAX, &mut balance), OVERFLOW);
            assert_eq!(balance, -1);
            assert_eq!(exora_wallet_grant(1, i64::MAX - 1, &mut balance), 0);
            assert_eq!(balance, i64::MAX);
        }
    }

    #[test]
    fn debits_preserve_currency_nft_transfer_balance_and_sequence_checks() {
        let mut next = -1;
        let mut debit = |cost, available, seq, ton, nft, stars, id: Option<i64>, owned| unsafe {
            exora_wallet_spend(cost, available, seq, ton, nft, stars, id.is_some(),
                id.unwrap_or_default(), owned, &mut next)
        };
        assert_eq!(debit(0, 0, 0, true, false, false, None, false), INVALID_AMOUNT);
        assert_eq!(debit(1, 0, 0, true, false, false, None, false), UNSUPPORTED_CURRENCY);
        assert_eq!(debit(1, 0, 0, false, true, false, Some(0), true), INVALID_AMOUNT);
        assert_eq!(debit(1, 0, 0, true, true, false, Some(1), true), ALREADY_PURCHASED);
        assert_eq!(debit(i64::from(i32::MAX) + 1, 0, 0, false, false, true, None, false), TRANSFER_TOO_LARGE);
        assert_eq!(debit(2, 1, 1_000_000_000, false, false, false, None, false), INSUFFICIENT_BALANCE);
        assert_eq!(debit(1, 1, 1_000_000_000, false, false, false, None, false), EXHAUSTED_IDS);
        assert_eq!(next, -1);
        assert_eq!(unsafe { exora_wallet_spend(1, i64::MAX, 999_999_999, true, true, false, true, 5, false, &mut next) }, 0);
        assert_eq!(next, i64::MAX - 1);
    }
}
