//! Offline calibration, not a claim of event classification accuracy.
//! Source, rights and expected relations: fixtures/bls/README.md.
use sha2::{Digest, Sha256};
use siftivra_core::local_filter::{MAX_RELATED, PassageIndex, Report, filter_passages};
use siftivra_core::vnext::CanonicalArticleUrl;

struct Archive {
    page: &'static str,
    released: u32,
    body: &'static str,
    digest: &'static str,
    ranges: &'static [(usize, usize)],
}

const PAYROLL: Archive = Archive {
    page: "empsit_01092026",
    released: 20260109,
    body: include_str!("fixtures/bls/empsit_01092026.txt"),
    digest: "e8a8403df764b0a9b7309bdb00ba31370c2984cd15d9ee4f2ef9e87a79d354df",
    ranges: &[(0, 42)],
};
const REVISION: Archive = Archive {
    page: "empsit_02112026",
    released: 20260211,
    body: include_str!("fixtures/bls/empsit_02112026.txt"),
    digest: "a801e1569a2aa4e5072f00accb4605ed4f6fae7f8eb3220cc6bed0f0e79805fb",
    ranges: &[(0, 60), (61, 146)],
};
const DECEMBER: Archive = Archive {
    page: "cpi_01132026",
    released: 20260113,
    body: include_str!("fixtures/bls/cpi_01132026.txt"),
    digest: "c560e43d20d91a715609d75a2c10d3d883da96c3fcd127134f57d56b788bbb1c",
    ranges: &[(0, 70)],
};
const JANUARY: Archive = Archive {
    page: "cpi_02132026",
    released: 20260213,
    body: include_str!("fixtures/bls/cpi_02132026.txt"),
    digest: "ef273d9c5b37e2e90f9a600f15540fa19827edcab68cf6c4f55813d8dfefada3",
    ranges: &[(0, 69)],
};

impl Archive {
    fn url(&self) -> CanonicalArticleUrl {
        CanonicalArticleUrl::parse(&format!(
            "https://www.bls.gov/news.release/archives/{}.htm",
            self.page
        ))
        .unwrap()
    }
}

// Release date is the simulated first-visible date, never the event date.
// Neither the expected relation nor the reference spans enter retrieval.
fn replay(story: &[&Archive], as_of: u32) -> PassageIndex {
    let input = story
        .iter()
        .filter(|a| a.released <= as_of)
        .map(|a| {
            let body = a.body.replace("\r\n", "\n");
            assert_eq!(format!("{:x}", Sha256::digest(body.as_bytes())), a.digest);
            Report {
                source: 1,
                url: a.url(),
                version: 1,
                complete: false,
                event_day: None,
                title: "U.S. Bureau of Labor Statistics".into(),
                body,
            }
        })
        .collect();
    let index = filter_passages(input).unwrap();
    let visible: Vec<_> = story.iter().filter(|a| a.released <= as_of).collect();
    assert_eq!(index.groups.len(), visible.len());
    assert_eq!(
        index.passages.len(),
        visible.iter().map(|a| a.ranges.len()).sum::<usize>()
    );
    for a in visible {
        for &(start, end) in a.ranges {
            let i = locate(&index, a, start);
            assert_eq!(index.passages[i].bytes.end, end);
        }
    }
    index
}

fn locate(index: &PassageIndex, a: &Archive, start: usize) -> usize {
    index
        .passages
        .iter()
        .position(|p| {
            let report = &index.groups[p.group].reports[0];
            report.url == a.url() && report.version == 1 && p.bytes.start == start
        })
        .expect("missing frozen citation")
}

#[test]
fn revision_is_retrievable_only_once_published() {
    let story = [&PAYROLL, &REVISION];
    let before = replay(&story, 20260210);
    assert_eq!(before.groups[0].reports[0].url, PAYROLL.url());
    assert!(before.related.is_empty());
    let after = replay(&story, 20260211);
    let old = locate(&after, &PAYROLL, 0);
    let revised = locate(&after, &REVISION, 61);
    let monthly = locate(&after, &REVISION, 0);
    assert!(
        after
            .related
            .iter()
            .any(|r| r.from == revised && r.to == old)
    );
    assert_ne!(monthly, revised);
    assert_eq!(after, replay(&[&REVISION, &PAYROLL], 20260211));
    let top = after.related.iter().find(|r| r.from == old).unwrap().to;
    let paths = after.citation_candidates(old).unwrap();
    assert_eq!(paths.passages[0], top);
    assert!(paths.passages.contains(&revised));
    assert!(!paths.truncated);
    println!(
        "revision at rank {} after expanding citations",
        paths.passages.iter().position(|&p| p == revised).unwrap() + 1
    );
}

#[test]
fn reverse_links_do_not_consume_direct_slots_or_repeat_text() {
    let original = Report {
        source: 1,
        url: PAYROLL.url(),
        version: 1,
        complete: false,
        event_day: None,
        title: "示例".into(),
        body: "共同主题".into(),
    };
    let mut roundup = original.clone();
    roundup.url = REVISION.url();
    roundup.body = "共同主题甲\n".repeat(15) + "共同主题乙";
    let index = filter_passages(vec![original.clone(), roundup.clone()]).unwrap();
    let paths = index.citation_candidates(0).unwrap();
    assert_eq!(paths.passages, [1, 16]);
    assert!(!paths.truncated);
    assert!(index.citation_candidates(usize::MAX).is_none());
    roundup.body = (0..20).map(|n| format!("共同主题{n}\n")).collect();
    let index = filter_passages(vec![original, roundup]).unwrap();
    let paths = index.citation_candidates(0).unwrap();
    assert_eq!(paths.passages.len(), MAX_RELATED);
    assert!(paths.truncated);
    assert_eq!(paths.passages[0], index.related[0].to);
}

#[test]
fn similar_price_bulletins_are_candidates_not_duplicates() {
    let story = [&DECEMBER, &JANUARY];
    assert!(replay(&story, 20260212).related.is_empty());
    let index = replay(&story, 20260213);
    let dec = locate(&index, &DECEMBER, 0);
    let jan = locate(&index, &JANUARY, 0);
    assert_ne!(index.passages[dec].group, index.passages[jan].group);
    assert!(index.related.iter().any(|r| r.from == jan && r.to == dec));
}
