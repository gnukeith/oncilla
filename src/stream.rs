//! Read OpenAI-compatible SSE. Transport chunks are not tokens.
use anyhow::{Result, ensure};
use serde_json::Value;
use std::{
    io::BufRead,
    time::{Duration, Instant},
};

pub struct Reply {
    pub text: String,
    pub metrics: Option<String>,
}

pub fn read(
    reader: impl BufRead,
    start: Option<Instant>,
    mut show: impl FnMut(&str),
) -> Result<Reply> {
    let mut answer = String::new();
    let mut first = None;
    let mut last = Duration::ZERO;
    let mut count = None;
    let mut rate = None;
    let mut done = false;
    let mut next_frame = Instant::now();
    let mut published = 0;
    for line in reader.lines() {
        let line = line?;
        let Some(data) = line.strip_prefix("data:") else {
            continue;
        };
        let data = data.trim();
        if data == "[DONE]" {
            done = true;
            break;
        }
        let event: Value = serde_json::from_str(data)?;
        ensure!(
            event.get("error").is_none(),
            "Model stream returned an error."
        );
        let delta = event
            .pointer("/choices/0/delta/content")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if !delta.is_empty() {
            if let Some(start) = start {
                last = start.elapsed();
                first.get_or_insert(last);
            }
            ensure!(
                answer.len() + delta.len() <= 65536,
                "Response exceeds 64 KiB."
            );
            answer.push_str(delta);
            if Instant::now() >= next_frame {
                show(&answer[published..]);
                published = answer.len();
                next_frame = Instant::now() + Duration::from_millis(50);
            }
        }
        if start.is_some() {
            count = event
                .pointer("/usage/completion_tokens")
                .and_then(Value::as_u64)
                .or(count);
            rate = event
                .pointer("/timings/predicted_per_second")
                .and_then(Value::as_f64)
                .filter(|r| *r > 0.)
                .or(rate);
        }
    }
    ensure!(
        done && !answer.trim().is_empty(),
        "Incomplete or empty response."
    );
    let metrics = first.map(|first| {
        let rate = rate.or_else(|| {
            let n = count?.checked_sub(1)?;
            let elapsed = (last - first).as_secs_f64();
            (elapsed > 0. && n > 0).then(|| n as f64 / elapsed)
        });
        let speed = rate.map_or_else(|| "—".into(), |r| format!("{r:.1}"));
        format!(
            "{speed} tok/s   ·   {} ms to first token",
            first.as_millis()
        )
    });
    Ok(Reply {
        text: answer,
        metrics,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    const STREAM: &str = "data: {\"choices\":[{\"delta\":{\"role\":\"assistant\"}}]}\n\ndata: {\"choices\":[{\"delta\":{\"content\":\"Hello\"}}]}\n\ndata: {\"timings\":{\"predicted_per_second\":44.25}}\n\ndata: [DONE]\n";
    #[test]
    fn metrics_require_opt_in() {
        let off = read(STREAM.as_bytes(), None, |_| {}).unwrap();
        assert!(off.metrics.is_none());
        assert_eq!(off.text, "Hello");
        let on = read(STREAM.as_bytes(), Some(Instant::now()), |_| {}).unwrap();
        assert!(on.metrics.unwrap().contains("44.2 tok/s"));
    }
    #[test]
    fn no_invented_counts_or_partial_success() {
        let input = STREAM.replace("44.25", "null");
        assert!(
            read(input.as_bytes(), Some(Instant::now()), |_| {})
                .unwrap()
                .metrics
                .unwrap()
                .starts_with("—")
        );
        assert!(
            read(
                STREAM.split("[DONE]").next().unwrap().as_bytes(),
                None,
                |_| {}
            )
            .is_err()
        );
    }
}
