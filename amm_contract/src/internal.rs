use near_sdk::require;

/// Uniswap v2 output with a 0.3% fee: amount_out = (amount_in * 997 * reserve_out) / (reserve_in * 1000 + amount_in * 997)
pub fn get_amount_out(amount_in: u128, reserve_in: u128, reserve_out: u128) -> u128 {
    require!(amount_in > 0, "insufficient input amount");
    require!(reserve_in > 0 && reserve_out > 0, "empty pool");

    let amount_in_with_fee = amount_in.checked_mul(997).expect("overflow");
    let numerator = amount_in_with_fee
        .checked_mul(reserve_out)
        .expect("overflow");
    let denominator = reserve_in
        .checked_mul(1000)
        .expect("overflow")
        .checked_add(amount_in_with_fee)
        .expect("overflow");
    let amount_out = numerator / denominator;
    require!(amount_out > 0, "insufficient output amount");
    require!(amount_out < reserve_out, "insufficient liquidity");
    amount_out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn amount_out_with_fee() {
        // 10 in, 1000/1000 pool -> 9 out (integer division)
        assert_eq!(get_amount_out(10, 1_000, 1_000), 9);
    }

    #[test]
    fn k_increases_after_swap() {
        let reserve_in = 1_000u128;
        let reserve_out = 1_000u128;
        let amount_in = 10u128;
        let amount_out = get_amount_out(amount_in, reserve_in, reserve_out);
        let k_before = reserve_in * reserve_out;
        let k_after = (reserve_in + amount_in) * (reserve_out - amount_out);
        assert!(k_after >= k_before);
    }

    #[test]
    #[should_panic(expected = "empty pool")]
    fn empty_pool_panics() {
        get_amount_out(10, 0, 1_000);
    }

    #[test]
    #[should_panic(expected = "insufficient input amount")]
    fn zero_input_panics() {
        get_amount_out(0, 1_000, 1_000);
    }
}
