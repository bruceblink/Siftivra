//! Explicit local RSS/Atom headline preview. No network or article retrieval.
//!
//! URL V1 groups only identical title/date observations. A changed title or
//! publisher date is a distinct report, not a verified correction. Hashes
//! identify content; their numeric values never imply revision order.
use super::LoadedBriefing;
use ring::digest::{Context, SHA256};
use siftivra_core::briefing::{
    Coverage, CoverageState, Event, EvidenceRole, Lane, Link, Snapshot, SourceContentKind,
    SourceText, Update, UpdateKind,
};
use siftivra_core::evidence::Citation;
use siftivra_core::vnext::CanonicalArticleUrl;
use siftivra_crawler::{CrawlLimits, parse_local_feed};
use std::collections::BTreeMap;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

type Result<T> = std::result::Result<T, &'static str>;

pub(super) fn decode(bytes: &[u8], path: &Path) -> Result<LoadedBriefing> {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| "Local clock is before the Unix epoch")?
        .as_millis()
        .try_into()
        .map_err(|_| "Local clock is out of range")?;
    decode_at(bytes, path, now)
}

fn decode_at(bytes: &[u8], path: &Path, now: u64) -> Result<LoadedBriefing> {
    if bytes.len() > CrawlLimits::default().max_bytes {
        return Err("Local feed exceeds 2 MiB");
    }
    // The caller opens the explicitly selected regular file. Canonical path
    // scopes reader decisions to this local file, even if URLs overlap.
    let path = path
        .canonicalize()
        .map_err(|_| "Cannot identify the local file")?;
    let scope = hash(&[
        b"siftivra:local-feed:scope:v1",
        path.as_os_str().as_encoded_bytes(),
    ]);
    let dataset = format!("rss.{}", hex(&scope));
    let rows =
        parse_local_feed("local-file", bytes).map_err(|_| "Invalid or unsupported RSS/Atom")?;
    let mut groups = BTreeMap::<(String, String, Option<u64>), Headline>::new();
    for row in rows {
        let key = (
            row.canonical_url.as_str().to_owned(),
            row.title.clone(),
            row.published_at_ms,
        );
        let group = groups.entry(key).or_insert_with(|| Headline {
            url: row.canonical_url.clone(),
            title: row.title.clone(),
            published_ms: row.published_at_ms,
            originals: BTreeMap::new(),
        });
        group
            .originals
            .insert(row.original_url.clone(), row.original_url);
    }
    let empty = groups.is_empty();
    let mut events = Vec::new();
    let mut sources = Vec::new();
    let mut url_counts = BTreeMap::<String, usize>::new();
    for (url, _, _) in groups.keys() {
        *url_counts.entry(url.clone()).or_default() += 1;
    }
    for ((url, _, _), group) in groups {
        let conflict = url_counts.get(&url).is_some_and(|n| *n > 1);
        let (event, mut origins) = group.into_event(now, conflict)?;
        events.push(event);
        sources.append(&mut origins);
    }
    let coverage = Coverage {
        observed_ms: now,
        state: if empty {
            CoverageState::Empty
        } else {
            CoverageState::Fresh
        },
        scope: "One local RSS/Atom file; headlines only".into(),
        sources_total: 1,
        sources_succeeded: 1,
        sources_failed: 0,
        sources_denied: 0,
        last_success_ms: Some(now),
        period_start_ms: None,
        period_end_ms: None,
    };
    let snapshot = Snapshot::new(events, vec![], sources, vec![coverage])
        .map_err(|_| "Local feed exceeds briefing limits or has conflicting identities")?;
    Ok(LoadedBriefing {
        dataset,
        snapshot,
        example: false,
        as_of_ms: now,
    })
}

struct Headline {
    url: CanonicalArticleUrl,
    title: String,
    published_ms: Option<u64>,
    originals: BTreeMap<String, String>,
}

impl Headline {
    fn into_event(self, now: u64, conflict: bool) -> Result<(Event, Vec<SourceText>)> {
        let date = self.published_ms.map(u64::to_be_bytes);
        let date_bytes = date.as_ref().map_or(&[][..], |d| &d[..]);
        let content = hash(&[b"siftivra:headline:v1", self.title.as_bytes(), date_bytes]);
        let identity = hash(&[
            b"siftivra:headline:article:v1",
            self.url.as_str().as_bytes(),
            &content,
        ]);
        let id = nonzero_u64(&identity)?;
        let version = nonzero_u32(&content)?;
        let mut sources = Vec::new();
        let mut links = Vec::new();
        for original in self.originals.into_values() {
            let passage = nonzero_u32(&hash(&[b"siftivra:headline:url:v1", original.as_bytes()]))?;
            let citation = Citation {
                url: self.url.clone(),
                version,
                passage,
            };
            let published = self
                .published_ms
                .and_then(crate::feed::format_unix_millis)
                .unwrap_or_else(|| "Unknown".into());
            sources.push(SourceText {
                citation: citation.clone(),
                source: "Local RSS/Atom file".into(),
                excerpt: format!(
                    "Feed title only: {}\nOriginal URL: {original}\nPublisher date: {published}",
                    self.title
                ),
                content_kind: SourceContentKind::Summary,
                visible_ms: now,
            });
            links.push(Link {
                citation,
                role: EvidenceRole::Context,
            });
        }
        let event = Event {
            id,
            title: self.title.clone(),
            region: "Unknown".into(),
            topic: "Local feed headlines".into(),
            importance: 0,
            lane: Lane::Report,
            updates: vec![Update {
                node: 1,
                version: 1,
                occurred_ms: now,
                visible_ms: now,
                kind: UpdateKind::Headline { published_ms: self.published_ms },
                text: self.title,
                limitation: if conflict {
                    "This URL has multiple titles or publisher dates. Their order and event identity are unknown."
                } else {
                    "Unreviewed feed title; event date, facts and source independence are unknown."
                }.into(),
                links,
                claim: None,
            }],
            series: vec![],
        };
        Ok((event, sources))
    }
}

/// Length-prefix components so different inputs cannot share a concatenation.
fn hash(parts: &[&[u8]]) -> [u8; 32] {
    let mut context = Context::new(&SHA256);
    for part in parts {
        context.update(&(part.len() as u64).to_be_bytes());
        context.update(part);
    }
    let mut result = [0; 32];
    result.copy_from_slice(context.finish().as_ref());
    result
}

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write;
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        write!(&mut out, "{byte:02x}").expect("writing to a string cannot fail");
    }
    out
}

fn nonzero_u64(hash: &[u8; 32]) -> Result<u64> {
    let n = u64::from_be_bytes(hash[..8].try_into().expect("fixed hash length"));
    (n != 0)
        .then_some(n)
        .ok_or("Local feed identity is invalid")
}

fn nonzero_u32(hash: &[u8; 32]) -> Result<u32> {
    let n = u32::from_be_bytes(hash[..4].try_into().expect("fixed hash length"));
    (n != 0)
        .then_some(n)
        .ok_or("Local feed identity is invalid")
}

#[cfg(test)]
mod tests {
    use super::*;
    use siftivra_core::briefing::{Reader, SelectionReason, UpdateKey};
    use std::fmt::Write;

    const RSS: &[u8] = br#"<rss version="2.0"><channel>
        <item><guid>one</guid><title>First</title><link>https://Example.test:443/a</link><pubDate>Tue, 14 Nov 2023 22:13:20 +0000</pubDate></item>
        <item><guid>two</guid><title>First</title><link>https://example.test/a</link><pubDate>Tue, 14 Nov 2023 22:13:20 +0000</pubDate></item>
        <item><guid>three</guid><title>Conflicting title</title><link>https://example.test/a</link></item>
    </channel></rss>"#;
    const ATOM: &[u8] = br#"<feed xmlns="http://www.w3.org/2005/Atom">
        <entry><id>atom-one</id><title>Atom title</title><link href="https://example.test/b"/><published>2023-11-14T22:13:20Z</published></entry>
    </feed>"#;

    fn file(name: &str) -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join(name)
    }

    #[test]
    fn generated_publisher_date_keeps_utc_and_preserves_unknown() {
        let loaded = decode_at(RSS, &file("Cargo.toml"), 100).unwrap();
        let page = loaded.snapshot.report_page(100, 0, 50);
        let first = page.cards.iter().find(|c| c.title == "First").unwrap();
        assert_eq!(
            first.update.kind,
            UpdateKind::Headline {
                published_ms: Some(1_700_000_000_000)
            }
        );
        assert!(!first.update.evidence.is_empty());
        assert!(
            first
                .update
                .evidence
                .iter()
                .all(|e| e.excerpt.ends_with("Publisher date: 2023-11-14T22:13:20Z"))
        );
        let unknown = page
            .cards
            .iter()
            .find(|c| c.title == "Conflicting title")
            .unwrap();
        assert!(!unknown.update.evidence.is_empty());
        assert!(
            unknown
                .update
                .evidence
                .iter()
                .all(|e| e.excerpt.ends_with("Publisher date: Unknown"))
        );
    }

    #[test]
    fn rss_atom_keep_attribution_and_never_assert_event_identity() {
        let rss = decode_at(RSS, &file("Cargo.toml"), 100).unwrap();
        let page = rss.snapshot.report_page(100, 0, 50);
        assert_eq!(page.total, 2);
        assert!(
            page.cards
                .iter()
                .all(|c| c.reason == SelectionReason::FeedReport)
        );
        let first = page.cards.iter().find(|c| c.title == "First").unwrap();
        assert_eq!(first.update.evidence.len(), 2);
        assert!(
            first
                .update
                .evidence
                .iter()
                .all(|e| e.role == EvidenceRole::Context)
        );
        assert!(
            first
                .update
                .evidence
                .iter()
                .any(|e| e.excerpt.contains("https://Example.test:443/a"))
        );
        assert!(first.update.limitation.contains("multiple titles"));
        assert_eq!(
            first.update.kind,
            UpdateKind::Headline {
                published_ms: Some(1_700_000_000_000)
            }
        );
        let conflicting = page
            .cards
            .iter()
            .find(|c| c.title == "Conflicting title")
            .unwrap();
        assert_eq!(
            conflicting.update.kind,
            UpdateKind::Headline { published_ms: None }
        );
        assert!(rss.snapshot.overview(100, 50).changes.is_empty());
        let atom = decode_at(ATOM, &file("Cargo.toml"), 100).unwrap();
        assert_eq!(atom.snapshot.report_page(100, 0, 50).total, 1);
        assert_eq!(
            atom.snapshot.report_page(100, 0, 1).cards[0].title,
            "Atom title"
        );
    }

    #[test]
    fn repeated_import_is_stable_but_changed_titles_do_not_inherit_seen() {
        let path = file("Cargo.toml");
        let first = decode_at(RSS, &path, 100).unwrap();
        let mut reader = Reader::default();
        let card = first
            .snapshot
            .report_page(100, 0, 50)
            .cards
            .into_iter()
            .find(|c| c.title == "First")
            .unwrap();
        assert!(first.snapshot.mark_seen(&mut reader, card.update.key, 100));
        let again = decode_at(RSS, &path, 200).unwrap();
        assert_eq!(first.dataset, again.dataset);
        assert!(
            again
                .snapshot
                .detail(card.id, &reader, 200)
                .unwrap()
                .card
                .update
                .seen
        );
        let changed = String::from_utf8(RSS.to_vec())
            .unwrap()
            .replace("First", "Revised");
        let revised = decode_at(changed.as_bytes(), &path, 300).unwrap();
        let new = revised
            .snapshot
            .report_page(300, 0, 50)
            .cards
            .into_iter()
            .find(|c| c.title == "Revised")
            .unwrap();
        assert_ne!(new.update.key, card.update.key);
        assert!(
            !revised
                .snapshot
                .detail(new.id, &reader, 300)
                .unwrap()
                .card
                .update
                .seen
        );
        assert!(!revised.snapshot.mark_seen(
            &mut reader,
            UpdateKey {
                version: 2,
                ..new.update.key
            },
            300
        ));
        let other_scope = decode_at(RSS, &file("src/main.rs"), 100).unwrap();
        assert_ne!(first.dataset, other_scope.dataset);
    }

    #[test]
    fn empty_invalid_oversized_and_full_page_are_distinct() {
        let path = file("Cargo.toml");
        let empty = decode_at(b"<rss><channel/></rss>", &path, 100).unwrap();
        assert_eq!(
            empty.snapshot.overview(100, 5).coverage.unwrap().state,
            CoverageState::Empty
        );
        assert!(decode_at(b"<rss><channel><item>", &path, 100).is_err());
        assert!(decode_at(b"<rss><channel><item><title> </title><link>https://example.test/a</link></item></channel></rss>", &path, 100).is_err());
        assert!(
            decode_at(
                &vec![b' '; CrawlLimits::default().max_bytes + 1],
                &path,
                100
            )
            .is_err()
        );
        let mut rss = String::from("<rss version=\"2.0\"><channel>");
        for n in 0..100 {
            write!(&mut rss, "<item><guid>{n}</guid><title>Title {n}</title><link>https://example.test/{n}</link></item>").unwrap();
        }
        rss.push_str("</channel></rss>");
        let loaded = decode_at(rss.as_bytes(), &path, 100).unwrap();
        let a = loaded.snapshot.report_page(100, 0, 50);
        let b = loaded.snapshot.report_page(100, 50, 50);
        assert_eq!((a.total, a.cards.len(), b.cards.len()), (100, 50, 50));
        assert!(a.cards.iter().all(|x| b.cards.iter().all(|y| x.id != y.id)));
        rss.insert_str(rss.find("</channel>").unwrap(), "<item><guid>extra</guid><title>Extra</title><link>https://example.test/extra</link></item>");
        assert!(decode_at(rss.as_bytes(), &path, 100).is_err());
    }
}
