use std::fmt;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use jayjay_network::{NetError, Response};
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::repo::hosted_repo::RepoHost;

#[derive(Debug)]
pub(crate) struct ApiError {
    status: Option<u16>,
    rate_limit_delay: Option<Duration>,
    message: String,
}

/// GitHub puts the reason in `errors[].message`; GitLab's `message` may be a list or a field map.
#[derive(Deserialize)]
struct ErrorBody {
    #[serde(default)]
    message: Value,
    #[serde(default)]
    errors: Vec<Value>,
}

impl ErrorBody {
    fn text(&self) -> String {
        let details = self
            .errors
            .iter()
            .filter_map(|error| error.get("message"))
            .map(flatten)
            .filter(|detail| !detail.is_empty())
            .collect::<Vec<_>>();
        [flatten(&self.message), details.join("; ")]
            .into_iter()
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join(": ")
    }
}

fn flatten(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        Value::String(text) => text.clone(),
        Value::Array(items) => items.iter().map(flatten).collect::<Vec<_>>().join("; "),
        Value::Object(fields) => fields
            .iter()
            .map(|(field, detail)| format!("{field} {}", flatten(detail)))
            .collect::<Vec<_>>()
            .join("; "),
        other => other.to_string(),
    }
}

pub(super) fn decode_response<T: DeserializeOwned>(
    response: Response,
    host: RepoHost,
) -> Result<T, ApiError> {
    let response = response
        .error_for_status()
        .map_err(|response| ApiError::from_response(&response, host))?;
    response
        .json()
        .map_err(|_| ApiError::unexpected(&response, host))
}

impl ApiError {
    pub(crate) fn new(status: Option<u16>, message: impl Into<String>) -> Self {
        Self {
            status,
            rate_limit_delay: None,
            message: message.into(),
        }
    }

    pub(crate) fn status(&self) -> Option<u16> {
        self.status
    }

    pub(crate) fn rate_limit_delay(&self) -> Option<Duration> {
        self.rate_limit_delay
    }

    pub(crate) fn from_response(response: &Response, host: RepoHost) -> Self {
        let message = serde_json::from_slice::<ErrorBody>(&response.body)
            .map(|body| body.text())
            .unwrap_or_default();
        Self {
            status: Some(response.status),
            rate_limit_delay: if host == RepoHost::GitHub {
                github_rate_limit_delay(response, &message)
            } else {
                response.rate_limit_delay()
            },
            message,
        }
    }

    fn unexpected(response: &Response, host: RepoHost) -> Self {
        Self::new(
            Some(response.status),
            format!("unexpected response from {}", host.display_name()),
        )
    }
}

fn github_rate_limit_delay(response: &Response, message: &str) -> Option<Duration> {
    if !matches!(response.status, 403 | 429) {
        return None;
    }
    let header = |name: &str| {
        response
            .headers
            .iter()
            .find(|h| h.name.eq_ignore_ascii_case(name))
            .and_then(|h| h.value.parse::<u64>().ok())
    };
    let retry = response.retry_after();
    let exhausted = header("x-ratelimit-remaining") == Some(0);
    if response.status == 403
        && !exhausted
        && retry.is_none()
        && !message.to_ascii_lowercase().contains("rate limit")
    {
        return None;
    }
    let reset = if exhausted {
        header("x-ratelimit-reset").map(|epoch| {
            epoch.saturating_sub(
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_secs(),
            )
        })
    } else {
        None
    };
    if response.status == 429 && reset.is_none() {
        return response.rate_limit_delay();
    }
    Some(
        retry
            .max(reset.map(Duration::from_secs))
            .unwrap_or(Duration::from_secs(60))
            .max(Duration::from_secs(1)),
    )
}

impl From<NetError> for ApiError {
    fn from(error: NetError) -> Self {
        Self::new(None, error.to_string())
    }
}

impl fmt::Display for ApiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.status {
            None => return f.write_str(&self.message),
            Some(401) => f.write_str("unauthorized (401)")?,
            Some(403) => f.write_str("forbidden (403)")?,
            Some(404) => f.write_str("not found (404)")?,
            Some(422) => f.write_str("invalid data (422)")?,
            Some(other) => write!(f, "HTTP {other}")?,
        }
        if self.message.is_empty() {
            Ok(())
        } else {
            write!(f, ": {}", self.message)
        }
    }
}

#[cfg(test)]
mod tests {
    use jayjay_network::Header;

    use super::*;

    #[test]
    fn github_quota_headers_only_classify_github_forbidden_responses() {
        let mut response = Response::new(403, "");
        response
            .headers
            .push(Header::new("X-RateLimit-Remaining", "0"));
        response.headers.push(Header::new("X-RateLimit-Reset", "1"));
        assert_eq!(
            ApiError::from_response(&response, RepoHost::GitHub).rate_limit_delay(),
            Some(Duration::from_secs(1))
        );
        assert_eq!(
            ApiError::from_response(&response, RepoHost::GitLab).rate_limit_delay(),
            None
        );
    }

    fn error(status: u16, body: &str) -> String {
        ApiError::from_response(&Response::new(status, body), RepoHost::GitHub).to_string()
    }

    #[test]
    fn keeps_the_forge_reason_from_every_error_body_shape() {
        assert_eq!(
            error(
                422,
                r#"{"message":"Validation Failed","errors":[{"resource":"PullRequest","code":"custom","message":"A pull request already exists for o:feat."}]}"#
            ),
            "invalid data (422): Validation Failed: A pull request already exists for o:feat."
        );
        assert_eq!(
            error(
                409,
                r#"{"message":["Another open merge request already exists for this source branch: !7"]}"#
            ),
            "HTTP 409: Another open merge request already exists for this source branch: !7"
        );
        assert_eq!(
            error(400, r#"{"message":{"target_branch":["does not exist"]}}"#),
            "HTTP 400: target_branch does not exist"
        );
        assert_eq!(error(502, "<html>"), "HTTP 502");
    }
}
