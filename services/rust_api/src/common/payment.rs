use serde_json::{json, Value};

use super::money::{to_paise, to_rupees};

/// How a bill was paid, in paise.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Tender {
    pub cash: i64,
    pub upi: i64,
    pub card: i64,
    pub credit: i64,
}

impl Tender {
    pub fn total(&self) -> i64 {
        self.cash + self.upi + self.card + self.credit
    }

    pub fn legs(&self) -> Vec<(&'static str, i64)> {
        [("CASH", self.cash), ("UPI", self.upi), ("CARD", self.card), ("CREDIT", self.credit)]
            .into_iter()
            .filter(|(_, amount)| *amount > 0)
            .collect()
    }

    /// Single method name for lists: the only leg, or `MIXED`.
    pub fn label(&self) -> &'static str {
        match self.legs().as_slice() {
            [] => "CASH",
            [(method, _)] => method,
            _ => "MIXED",
        }
    }

    pub fn to_json(&self) -> Value {
        json!({
            "cash": to_rupees(self.cash),
            "upi": to_rupees(self.upi),
            "card": to_rupees(self.card),
            "credit": to_rupees(self.credit),
        })
    }

    /// Read a `payment_split` object. An absent or empty split means the whole
    /// `due` amount was paid with `fallback_method` (cash when unknown).
    pub fn resolve(split: Option<&Value>, fallback_method: Option<&str>, due: i64) -> Result<Self, String> {
        let leg = |key: &str| {
            to_paise(split.and_then(|s| s[key].as_f64()).unwrap_or(0.0))
        };
        let tender = Tender { cash: leg("cash"), upi: leg("upi"), card: leg("card"), credit: leg("credit") };
        if [tender.cash, tender.upi, tender.card, tender.credit].iter().any(|v| *v < 0) {
            return Err("Payment amounts cannot be negative".into());
        }
        if tender.total() > 0 {
            return Ok(tender);
        }
        let mut whole = Tender::default();
        match fallback_method.map(str::to_uppercase).as_deref() {
            None | Some("CASH") => whole.cash = due,
            Some("UPI") => whole.upi = due,
            Some("CARD") => whole.card = due,
            Some("CREDIT") => whole.credit = due,
            Some(other) => return Err(format!("Unknown payment method: {other}")),
        }
        Ok(whole)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn part_credit_is_kept_as_its_own_leg() {
        let t = Tender::resolve(Some(&json!({"cash": 200.0, "credit": 800.0})), None, 100_000).unwrap();
        assert_eq!(t.legs(), vec![("CASH", 20_000), ("CREDIT", 80_000)]);
        assert_eq!(t.label(), "MIXED");
    }

    #[test]
    fn method_alone_covers_the_whole_bill() {
        let t = Tender::resolve(None, Some("upi"), 5_000).unwrap();
        assert_eq!((t.upi, t.label()), (5_000, "UPI"));
    }

    #[test]
    fn rejects_negative_and_unknown() {
        assert!(Tender::resolve(Some(&json!({"cash": -5.0})), None, 100).is_err());
        assert!(Tender::resolve(None, Some("BARTER"), 100).is_err());
    }
}
