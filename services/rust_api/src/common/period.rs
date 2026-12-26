use super::errors::AppError;

/// Validate a `from`/`to` query value: `YYYY-MM-DD` or an RFC 3339 timestamp.
fn check(value: &str) -> Result<bool, AppError> {
    if chrono::NaiveDate::parse_from_str(value, "%Y-%m-%d").is_ok() {
        return Ok(true);
    }
    chrono::DateTime::parse_from_rfc3339(value)
        .map(|_| false)
        .map_err(|_| AppError::BadRequest(format!("Invalid date '{value}' — use YYYY-MM-DD")))
}

/// Append `column >= from AND column < to` to a query. A date-only `to`
/// includes that whole day in the store's time zone.
pub fn push_period(
    qb: &mut sqlx::QueryBuilder<'_, sqlx::Postgres>,
    column: &str,
    from: Option<&str>,
    to: Option<&str>,
) -> Result<(), AppError> {
    if let Some(from) = from {
        check(from)?;
        qb.push(format!(" AND {column} >= ")).push_bind(from.to_owned()).push("::timestamptz");
    }
    if let Some(to) = to {
        let date_only = check(to)?;
        qb.push(format!(" AND {column} {} ", if date_only { "<" } else { "<=" }))
            .push_bind(to.to_owned())
            .push(if date_only { "::timestamptz + INTERVAL '1 day'" } else { "::timestamptz" });
    }
    Ok(())
}
