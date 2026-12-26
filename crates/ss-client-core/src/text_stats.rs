//! Ask a server to count this member's own text activity.
use crate::{Client, Error, http::read_bounded, stats::TextCounts};
use std::ops::Range;

/// Every quarter hour of a month in many rooms fits.
const MAX_ANSWER: usize = 4 * 1024 * 1024;

impl Client {
    /// Counts for `time` in Unix milliseconds, at most 32 days. `None` from a
    /// server that cannot count yet.
    pub async fn text_stats(&self, time: Range<i64>) -> Result<Option<TextCounts>, Error> {
        let session = self.http_session()?;
        let mut url = session
            .base
            .join("api/v1/me/text-stats")
            .expect("static URL");
        url.query_pairs_mut()
            .append_pair("from", &time.start.to_string())
            .append_pair("to", &time.end.to_string());
        let answer = session
            .http
            .get(url)
            .bearer_auth(&session.token)
            .timeout(std::time::Duration::from_secs(60))
            .send()
            .await?;
        if answer.status() == reqwest::StatusCode::NOT_FOUND {
            return Ok(None);
        }
        let counts: TextCounts = serde_json::from_slice(&read_bounded(answer, MAX_ANSWER).await?)?;
        if !counts.answers(&time) {
            return Err(Error::Protocol("text stats about another time"));
        }
        Ok(Some(counts))
    }
}
