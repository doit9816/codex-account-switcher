use crate::UsageStats;
use chrono::{DateTime, TimeZone, Utc};
use serde_json::Value;

pub(crate) const CHATGPT_RESET_CREDITS_URL: &str =
    "https://chatgpt.com/backend-api/wham/rate-limit-reset-credits";

#[derive(Debug, Clone, PartialEq, Eq)]
enum SoonestExpiry {
    At(String),
    Never,
    Unknown,
}

pub(crate) async fn fetch_reset_credit_details(
    client: &reqwest::Client,
    access_token: &str,
) -> Result<Value, String> {
    let response = client
        .get(CHATGPT_RESET_CREDITS_URL)
        .bearer_auth(access_token)
        .send()
        .await
        .map_err(|error| format!("请求失败: {error}"))?;
    let status = response.status();
    let body = response
        .json::<Value>()
        .await
        .map_err(|error| format!("无法解析响应: {error}"))?;
    if !status.is_success() {
        return Err(format!("HTTP {}", status.as_u16()));
    }
    Ok(body)
}

pub(crate) fn apply_reset_credit_details(usage: &mut UsageStats, body: &Value) {
    if let Some(count) = body
        .get("available_count")
        .or_else(|| body.get("availableCount"))
        .and_then(Value::as_i64)
    {
        usage.available_reset_count = Some(count);
    }

    let available_count = usage.available_reset_count.unwrap_or(0);
    if available_count <= 0 {
        clear_reset_credit_expiry(usage);
        return;
    }

    match pick_soonest_available_expiry(body, available_count) {
        SoonestExpiry::At(expires_at) => {
            usage.available_reset_expires_at = Some(expires_at);
            usage.available_reset_never_expires = false;
        }
        SoonestExpiry::Never => {
            usage.available_reset_expires_at = None;
            usage.available_reset_never_expires = true;
        }
        SoonestExpiry::Unknown => {
            clear_reset_credit_expiry(usage);
        }
    }
}

pub(crate) fn clear_reset_credit_expiry(usage: &mut UsageStats) {
    usage.available_reset_expires_at = None;
    usage.available_reset_never_expires = false;
}

fn pick_soonest_available_expiry(body: &Value, available_count: i64) -> SoonestExpiry {
    let Some(credits) = body.get("credits").and_then(Value::as_array) else {
        return SoonestExpiry::Unknown;
    };

    let mut available = credits
        .iter()
        .filter(|credit| credit_is_available(credit))
        .map(parse_credit_expiry)
        .collect::<Vec<_>>();
    if available.is_empty() {
        return SoonestExpiry::Unknown;
    }

    available.sort_by(|left, right| match (left, right) {
        (ParsedExpiry::At(left_at), ParsedExpiry::At(right_at)) => left_at.cmp(right_at),
        (ParsedExpiry::At(_), ParsedExpiry::Never | ParsedExpiry::Unknown) => {
            std::cmp::Ordering::Less
        }
        (ParsedExpiry::Never | ParsedExpiry::Unknown, ParsedExpiry::At(_)) => {
            std::cmp::Ordering::Greater
        }
        _ => std::cmp::Ordering::Equal,
    });

    let detail_limit = usize::try_from(available_count.max(0)).unwrap_or(usize::MAX);
    match available.into_iter().take(detail_limit).next() {
        Some(ParsedExpiry::At(expires_at)) => SoonestExpiry::At(expires_at),
        Some(ParsedExpiry::Never) => SoonestExpiry::Never,
        Some(ParsedExpiry::Unknown) | None => SoonestExpiry::Unknown,
    }
}

fn credit_is_available(credit: &Value) -> bool {
    credit
        .get("status")
        .and_then(Value::as_str)
        .map(|status| status.eq_ignore_ascii_case("available"))
        .unwrap_or(true)
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum ParsedExpiry {
    At(String),
    Never,
    Unknown,
}

fn parse_credit_expiry(credit: &Value) -> ParsedExpiry {
    let Some(value) = credit.get("expires_at").or_else(|| credit.get("expiresAt")) else {
        return ParsedExpiry::Unknown;
    };
    if value.is_null() {
        return ParsedExpiry::Never;
    }
    normalize_expires_at(value)
        .map(ParsedExpiry::At)
        .unwrap_or(ParsedExpiry::Unknown)
}

fn normalize_expires_at(value: &Value) -> Option<String> {
    if let Some(text) = value.as_str() {
        if let Ok(parsed) = DateTime::parse_from_rfc3339(text) {
            return Some(parsed.with_timezone(&Utc).to_rfc3339());
        }
        if let Ok(epoch) = text.parse::<i64>() {
            return unix_to_rfc3339(epoch);
        }
        return Some(text.to_string());
    }
    value.as_i64().and_then(unix_to_rfc3339)
}

fn unix_to_rfc3339(epoch: i64) -> Option<String> {
    Utc.timestamp_opt(epoch, 0)
        .single()
        .map(|datetime| datetime.to_rfc3339())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::UsageStats;

    #[test]
    fn picks_soonest_available_expiry_and_ignores_redeemed() {
        let mut usage = UsageStats::default();
        let body = serde_json::json!({
            "available_count": 2,
            "credits": [
                {
                    "id": "later",
                    "status": "available",
                    "expires_at": "2026-08-01T00:00:00Z"
                },
                {
                    "id": "soonest",
                    "status": "available",
                    "expires_at": "2026-07-17T00:00:00Z"
                },
                {
                    "id": "used",
                    "status": "redeemed",
                    "expires_at": "2026-07-01T00:00:00Z"
                }
            ]
        });

        apply_reset_credit_details(&mut usage, &body);

        assert_eq!(usage.available_reset_count, Some(2));
        assert_eq!(
            usage.available_reset_expires_at.as_deref(),
            Some("2026-07-17T00:00:00+00:00")
        );
        assert!(!usage.available_reset_never_expires);
    }

    #[test]
    fn treats_null_expires_at_as_never_expires() {
        let mut usage = UsageStats::default();
        let body = serde_json::json!({
            "available_count": 1,
            "credits": [
                {
                    "id": "credit-2",
                    "status": "available",
                    "expires_at": null
                }
            ]
        });

        apply_reset_credit_details(&mut usage, &body);

        assert_eq!(usage.available_reset_count, Some(1));
        assert_eq!(usage.available_reset_expires_at, None);
        assert!(usage.available_reset_never_expires);
    }

    #[test]
    fn prefers_expiring_credit_over_never_expires() {
        let mut usage = UsageStats::default();
        let body = serde_json::json!({
            "available_count": 2,
            "credits": [
                {
                    "id": "credit-2",
                    "status": "available",
                    "expires_at": null
                },
                {
                    "id": "credit-1",
                    "status": "available",
                    "expires_at": "2026-07-17T00:00:00Z"
                }
            ]
        });

        apply_reset_credit_details(&mut usage, &body);

        assert_eq!(
            usage.available_reset_expires_at.as_deref(),
            Some("2026-07-17T00:00:00+00:00")
        );
        assert!(!usage.available_reset_never_expires);
    }

    #[test]
    fn clears_expiry_when_no_credits_remain() {
        let mut usage = UsageStats {
            available_reset_count: Some(1),
            available_reset_expires_at: Some("2026-07-17T00:00:00Z".to_string()),
            available_reset_never_expires: false,
            ..UsageStats::default()
        };
        let body = serde_json::json!({
            "available_count": 0,
            "credits": []
        });

        apply_reset_credit_details(&mut usage, &body);

        assert_eq!(usage.available_reset_count, Some(0));
        assert_eq!(usage.available_reset_expires_at, None);
        assert!(!usage.available_reset_never_expires);
    }
}
