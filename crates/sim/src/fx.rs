//! Integer arithmetic for game state. State holds integers only: money in hundredths, shares in basis points
//! (hundredths of a percent). These helpers are how fractional results get back in; they round toward zero.

/// A whole share, in basis points.
pub const WHOLE: i64 = 10_000;

/// `a * b / c`, rounded toward zero, without overflow in between.
///
/// # Panics
/// If `c` is zero or the result doesn't fit an `i64`: a sim bug, never a game situation.
pub fn mul_div(a: i64, b: i64, c: i64) -> i64 {
    assert!(c != 0, "mul_div({a}, {b}, 0)");
    i64::try_from(a as i128 * b as i128 / c as i128).unwrap_or_else(|_| panic!("mul_div({a}, {b}, {c}) overflows"))
}

/// `share` basis points of `x`: `of_bp(200, 1_500) == 30`.
pub fn of_bp(x: i64, share: i64) -> i64 {
    mul_div(x, share, WHOLE)
}

/// `share` basis points of `x`, rounded to the nearest (half away from zero), so small amounts don't vanish.
pub fn of_bp_rounded(x: i64, share: i64) -> i64 {
    let p = x as i128 * share as i128;
    let half = WHOLE as i128 / 2;
    i64::try_from(if p >= 0 { (p + half) / WHOLE as i128 } else { (p - half) / WHOLE as i128 })
        .unwrap_or_else(|_| panic!("of_bp_rounded({x}, {share}) overflows"))
}

/// `x` raised (or lowered) by `bonus` basis points: `add_bp(200, 1_500) == 230`.
pub fn add_bp(x: i64, bonus: i64) -> i64 {
    mul_div(x, WHOLE + bonus, WHOLE)
}

/// `pct` percent of `x`, for content that counts in whole percent.
pub fn of_pct(x: i64, pct: i64) -> i64 {
    mul_div(x, pct, 100)
}

/// Money in hundredths as text: 12345 is "123.45", -5 is "-0.05".
pub fn format_money(hundredths: i64) -> String {
    let sign = if hundredths < 0 { "-" } else { "" };
    let abs = hundredths.unsigned_abs();
    format!("{sign}{}.{:02}", abs / 100, abs % 100)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rounds_toward_zero() {
        assert_eq!(mul_div(7, 1, 2), 3);
        assert_eq!(mul_div(-7, 1, 2), -3);
        assert_eq!(of_bp(-1, 5_000), 0);
    }

    #[test]
    fn shares_and_bonuses() {
        assert_eq!(of_bp(200, 1_500), 30);
        assert_eq!(add_bp(200, 1_500), 230);
        assert_eq!(add_bp(200, -2_500), 150);
        assert_eq!(of_pct(250, 10), 25);
    }

    #[test]
    fn keeps_the_product_wide() {
        assert_eq!(mul_div(i64::MAX, 3, 3), i64::MAX);
    }

    #[test]
    #[should_panic(expected = "overflows")]
    fn panics_when_the_result_overflows() {
        mul_div(i64::MAX, 2, 1);
    }

    #[test]
    fn formats_money() {
        assert_eq!(format_money(12_345), "123.45");
        assert_eq!(format_money(-5), "-0.05");
        assert_eq!(format_money(0), "0.00");
    }
}
