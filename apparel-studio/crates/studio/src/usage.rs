//! Local record of how much text goes through the MCP server. Never any content.

use serde::{Deserialize, Serialize};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// A common rule of thumb for English and JSON. The real count depends on the model.
pub fn tokens(chars: usize) -> usize {
    chars.div_ceil(4)
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Record {
    pub time: u64,
    pub method: String,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub tool: Option<String>,
    pub request_chars: usize,
    pub response_chars: usize,
    /// Characters the answer would have with full schemas, for `tools/list`.
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub full_chars: Option<usize>,
}

#[derive(Debug, Default, Serialize, PartialEq)]
pub struct Stats {
    pub requests: usize,
    pub tokens: usize,
    /// Against the same five tools with full schemas, minus the fetched ones.
    pub tokens_saved: i64,
    /// What the same sessions would take with full schemas.
    pub baseline: usize,
}

#[derive(Clone)]
pub struct Log(pub PathBuf);

impl Log {
    pub fn add(&self, method: &str, tool: Option<&str>, request_chars: usize, response_chars: usize, full_chars: Option<usize>) {
        let time = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
        let r = Record {
            time,
            method: method.into(),
            tool: tool.map(Into::into),
            request_chars,
            response_chars,
            full_chars,
        };
        // Statistics must never break the work.
        if let (Ok(mut f), Ok(line)) = (
            std::fs::File::options().create(true).append(true).open(&self.0),
            serde_json::to_string(&r),
        ) {
            let _ = f.write_all(format!("{line}\n").as_bytes());
        }
    }

    pub fn stats(&self) -> Stats {
        stats(&self.0)
    }
}

fn stats(file: &Path) -> Stats {
    let text = std::fs::read_to_string(file).unwrap_or_default();
    let mut s = Stats::default();
    for r in text.lines().filter_map(|l| serde_json::from_str::<Record>(l).ok()) {
        s.requests += 1;
        let all = tokens(r.request_chars + r.response_chars);
        s.tokens += all;
        // A server with full schemas would not need `get_schema` for its tools.
        let schema = r.tool.as_deref() == Some("get_schema");
        s.baseline += if schema {
            0
        } else {
            tokens(r.request_chars + r.full_chars.unwrap_or(r.response_chars))
        };
    }
    s.tokens_saved = s.baseline as i64 - s.tokens as i64;
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_savings_and_their_cost() {
        let l = Log(std::env::temp_dir().join(format!("apparel-usage-{}.jsonl", std::process::id())));
        let _ = std::fs::remove_file(&l.0);
        assert_eq!(l.stats(), Stats::default());
        l.add("tools/list", None, 0, 1000, Some(5000));
        l.add("tools/call", Some("get_schema"), 40, 760, None);
        l.add("tools/call", Some("generate_3d"), 200, 200, None);
        assert_eq!(
            l.stats(),
            Stats {
                requests: 3,
                tokens: 250 + 200 + 100,
                tokens_saved: 1350 - 550,
                baseline: 1350
            }
        );
        std::fs::remove_file(&l.0).unwrap();
    }
}
