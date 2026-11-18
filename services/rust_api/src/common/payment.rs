pub fn derive_payment_method(
    split: Option<&serde_json::Value>,
    fallback_method: Option<&str>,
) -> (String, f64) {
    if let Some(split) = split {
        let get = |key: &str| split[key].as_f64().unwrap_or(0.0);
        let cash = get("cash");
        let upi = get("upi");
        let card = get("card");
        let credit = get("credit");
        let total = cash + upi + card + credit;
        if total > 0.0 {
            let method = if cash > 0.0 && (upi + card + credit) > 0.0 {
                "MIXED"
            } else if upi > 0.0 {
                "UPI"
            } else if card > 0.0 {
                "CARD"
            } else if credit > 0.0 {
                "CREDIT"
            } else {
                "CASH"
            };
            return (method.to_string(), total);
        }
    }
    let fallback = fallback_method
        .map(|m| m.to_uppercase())
        .filter(|m| matches!(m.as_str(), "CASH" | "UPI" | "CARD" | "CREDIT"))
        .unwrap_or_else(|| "CASH".to_string());
    (fallback, 0.0)
}