#ifndef EXORA_RUST_CORE_H
#define EXORA_RUST_CORE_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

extern const uint8_t EXORA_RUST_CORE_MARKER[];

/* Strings are borrowed UTF-8 buffers. No terminating NUL is required.
 * Parse returns 1 on success; format returns the required number of bytes,
 * excluding a terminator, and writes only when the buffer can hold them all. */
uint8_t exora_ton_parse(const uint8_t *utf8, size_t length, int64_t *amount);
size_t exora_ton_format(int64_t amount, uint8_t *output, size_t capacity);

double exora_animation_speed(double speed);
uint8_t exora_animation_is_spatial(const uint8_t *path, size_t length);
uint8_t exora_animation_adjust(uint8_t enabled, double speed, uint8_t smooth,
    uint8_t reduce_motion, double duration, const uint8_t *path, size_t length,
    double *out_duration, uint8_t *out_smooth);

uint8_t exora_emoji_is_active(int64_t file_id, uint8_t has_expiration,
    int32_t expiration, int32_t timestamp);
uint8_t exora_market_bounds_valid(uint8_t any_currency, uint8_t has_min,
    int64_t minimum, uint8_t has_max, int64_t maximum);
uint8_t exora_market_matches_price(int64_t price, uint8_t has_min,
    int64_t minimum, uint8_t has_max, int64_t maximum);

typedef struct { int32_t timestamp; int32_t sequence; } ExoraExpenseKey;
void exora_sort_expense_indices(const ExoraExpenseKey *keys, size_t count, size_t *out);

int32_t exora_wallet_grant(int64_t amount, int64_t balance, int64_t *result);
int32_t exora_wallet_spend(int64_t cost, int64_t available, int32_t sequence,
    bool is_ton, bool is_collectible, bool is_stars_transfer, bool has_collectible_id,
    int64_t collectible_id, bool already_purchased, int64_t *balance_after);

#ifdef __cplusplus
}
#endif
#endif
