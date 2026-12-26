//! GST-inclusive bill arithmetic, done in whole paise.
//!
//! Shelf prices (MRP) already include GST, so tax is *extracted* from the line
//! value, never added on top. Working in integer paise keeps
//! `taxable + cgst + sgst == net` true for every line and every bill. The
//! desktop counter (`CartItem.cs`) uses the same rounding, so a bill printed
//! offline equals the bill stored on the server.

pub fn to_paise(rupees: f64) -> i64 {
    // The nudge makes 1.005 (stored as 1.00499…) round like the decimal it is.
    let scaled = rupees * 100.0;
    (scaled + scaled.signum() * 1e-6).round() as i64
}

pub fn to_rupees(paise: i64) -> f64 {
    paise as f64 / 100.0
}

/// Amounts for one bill line, in paise.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Line {
    pub gross: i64,
    pub discount: i64,
    pub net: i64,
    pub taxable: i64,
    pub cgst: i64,
    pub sgst: i64,
}

impl Line {
    pub fn tax(&self) -> i64 {
        self.cgst + self.sgst
    }
}

/// Split a GST-inclusive amount into `(taxable, cgst, sgst)`.
pub fn extract_gst(net: i64, gst_rate: f64) -> (i64, i64, i64) {
    let taxable = (net as f64 / (1.0 + gst_rate / 100.0)).round() as i64;
    let tax = net - taxable;
    let sgst = tax / 2;
    (taxable, tax - sgst, sgst)
}

pub fn price_line(quantity: f64, unit_price: f64, discount: i64, gst_rate: f64) -> Line {
    let gross = to_paise(quantity * unit_price);
    let discount = discount.clamp(0, gross);
    let net = gross - discount;
    let (taxable, cgst, sgst) = extract_gst(net, gst_rate);
    Line { gross, discount, net, taxable, cgst, sgst }
}

/// Share a bill-level discount across lines in proportion to their value.
/// The last line absorbs the rounding remainder, so the shares sum exactly.
pub fn spread_discount(nets: &[i64], discount: i64) -> Vec<i64> {
    let total: i64 = nets.iter().sum();
    let discount = discount.clamp(0, total.max(0));
    if total == 0 {
        return vec![0; nets.len()];
    }
    let mut left = discount;
    let mut value_left = total;
    nets.iter()
        .map(|net| {
            let share = if value_left == 0 {
                0
            } else {
                (left as f64 * *net as f64 / value_left as f64).round() as i64
            };
            left -= share;
            value_left -= net;
            share
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gst_is_extracted_from_the_price_not_added() {
        let line = price_line(1.0, 118.0, 0, 18.0);
        assert_eq!((line.net, line.taxable, line.cgst, line.sgst), (11_800, 10_000, 900, 900));
    }

    /// The desktop counter runs the same file (`MoneyTests.cs`).
    #[test]
    fn matches_the_contract_shared_with_the_desktop_counter() {
        let vectors: serde_json::Value =
            serde_json::from_str(include_str!("../../../../shared/contracts/gst-vectors.json")).unwrap();
        for v in vectors.as_array().unwrap() {
            let n = |key: &str| v[key].as_f64().unwrap();
            let line = price_line(n("quantity"), n("unit_price"), to_paise(n("discount")), n("gst_rate"));
            let expected = [n("net"), n("taxable"), n("cgst"), n("sgst")].map(to_paise);
            assert_eq!([line.net, line.taxable, line.cgst, line.sgst], expected, "{}", v["name"]);
        }
    }

    #[test]
    fn parts_always_sum_to_the_net() {
        for paise in 1..5_000 {
            for rate in [0.0, 5.0, 18.0, 40.0] {
                let (taxable, cgst, sgst) = extract_gst(paise, rate);
                assert_eq!(taxable + cgst + sgst, paise);
                assert!((cgst - sgst).abs() <= 1);
            }
        }
    }

    #[test]
    fn weighed_goods_round_to_the_paisa() {
        assert_eq!(price_line(0.335, 45.0, 0, 5.0).net, 1_508);
    }

    #[test]
    fn discount_shares_sum_exactly() {
        for discount in 0..=1_000 {
            let shares = spread_discount(&[333, 333, 334], discount);
            assert_eq!(shares.iter().sum::<i64>(), discount);
            assert!(shares.iter().zip([333, 333, 334]).all(|(s, n)| *s >= 0 && *s <= n));
        }
    }

    #[test]
    fn discount_never_exceeds_the_line() {
        assert_eq!(price_line(1.0, 10.0, 99_999, 5.0).net, 0);
    }
}
