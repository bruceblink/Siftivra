//! Preview explicitly chosen local RSS/Atom files. No network or persistent state.
#![forbid(unsafe_code)]

use siftivra_core::vnext::feed::{FeedApplication, FeedApply, FeedQuery, FeedScope};
use siftivra_crawler::{CrawlLimits, parse_local_feed};
use std::{fs, io::Read, path::Path, process::ExitCode};

const MAX_FILES: usize = 8;

fn read_file(path: &Path) -> Result<Vec<u8>, &'static str> {
    let limit = CrawlLimits::default().max_bytes as u64;
    let info = fs::symlink_metadata(path).map_err(|_| "cannot inspect input")?;
    if !info.is_file() || info.len() > limit {
        return Err("expected a regular file up to 2 MiB");
    }
    let mut data = Vec::new();
    fs::File::open(path)
        .and_then(|file| file.take(limit + 1).read_to_end(&mut data))
        .map_err(|_| "cannot read input")?;
    Ok(data)
}

fn preview() -> Result<(), &'static str> {
    let paths: Vec<_> = std::env::args_os().skip(1).take(MAX_FILES + 1).collect();
    if !(1..=MAX_FILES).contains(&paths.len()) {
        return Err("usage: siftivra-preview FILE [FILE ...] (1–8 local RSS/Atom documents)");
    }
    let mut feed = FeedApplication::default();
    let sources: Vec<_> = (1..=paths.len()).map(|n| format!("file-{n}")).collect();
    let ticket = feed
        .start(FeedQuery {
            scope: FeedScope::new("local:preview", "offline", "ephemeral")
                .ok_or("invalid scope")?,
            sources: sources.iter().cloned().collect(),
            since_ms: None,
            limit: 30,
        })
        .ok_or("invalid preview")?;
    let mut rows = Vec::new();
    for (source, path) in sources.iter().zip(paths) {
        let bytes = read_file(Path::new(&path))?;
        rows.extend(parse_local_feed(source, &bytes).map_err(|_| "invalid or unsupported feed")?);
    }
    if feed.apply(&ticket, Ok(rows)) != FeedApply::Applied {
        return Err("inconsistent feed");
    }
    let articles: Vec<_> = feed
        .articles()
        .iter()
        .map(|article| {
            let origins: std::collections::BTreeSet<_> = article
                .observations
                .iter()
                .map(|row| &row.source_id)
                .collect();
            serde_json::json!({"title":article.observations[0].title, "sources":origins})
        })
        .collect();
    println!(
        "{}",
        serde_json::json!({"source_count":sources.len(),"articles":articles})
    );
    Ok(())
}

fn main() -> ExitCode {
    match preview() {
        Ok(()) => ExitCode::SUCCESS,
        Err(reason) => {
            eprintln!("{reason}");
            ExitCode::FAILURE
        }
    }
}
