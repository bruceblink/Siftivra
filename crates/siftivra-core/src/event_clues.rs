//! Opt-in literal clues for one passage at a time. These are candidates, never
//! event identities or evidence decisions. All offsets address the original body.
use crate::local_filter::{MAX_PASSAGES, MAX_REPORTS, MAX_TEXT_BYTES, PassageIndex};
use crate::vnext::CanonicalArticleUrl;
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

mod time_text;
pub use time_text::{TimeCue, TimeRole, TimeValue};

pub const MAX_RULES: usize = 128;
pub const MAX_CLUES_PER_PASSAGE: usize = 128;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Subject,
    Action,
    Region,
}

/// An exact, case-sensitive alias in the caller's scope. IDs have meaning only
/// within that scope. Multiple IDs may share the same spelling.
#[derive(Clone, Debug)]
pub struct Literal {
    pub kind: Kind,
    pub id: u32,
    pub text: String,
}

#[derive(Clone, Debug, Default)]
pub struct Rules {
    pub literals: Vec<Literal>,
    pub time_cues: Vec<TimeCue>,
    pub notices: Vec<NoticeRule>,
}

/// Recognize an explicitly scoped issuer prefix and its numeric part count.
#[derive(Clone, Debug)]
pub struct NoticeRule {
    pub prefix: String,
    pub numeric_parts: u8,
}

impl NoticeRule {
    /// Match a case-sensitive ASCII prefix followed by 1–12 alphanumeric
    /// characters, including at least one digit. The caller scopes the issuer.
    pub fn compact(prefix: impl Into<String>) -> Self {
        Self {
            prefix: prefix.into(),
            numeric_parts: 0,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Clue {
    Literal { kind: Kind, ids: Vec<u32> },
    Notice,
    Time { role: TimeRole, value: TimeValue },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LocatedClue {
    /// Half-open UTF-8 byte range in each original report body.
    pub bytes: Range<usize>,
    pub value: Clue,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Origin {
    pub url: CanonicalArticleUrl,
    pub version: u32,
    pub source: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PassageClues {
    pub passage: usize,
    pub bytes: Range<usize>,
    /// Every original report in the exact-copy group, in index order.
    pub origins: Vec<Origin>,
    pub clues: Vec<LocatedClue>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    InvalidRules,
    InvalidIndex,
    TooMany,
}

/// Extract one selected passage from an authorized, time-cutoff snapshot.
/// The caller supplies the scoped vocabulary. No ranking changes.
pub fn extract(index: &PassageIndex, number: usize, rules: &Rules) -> Result<PassageClues, Error> {
    validate_rules(rules)?;
    if index.passages.len() > MAX_PASSAGES || index.groups.len() > MAX_REPORTS {
        return Err(Error::TooMany);
    }
    let passage = index.passages.get(number).ok_or(Error::InvalidIndex)?;
    let group = index.groups.get(passage.group).ok_or(Error::InvalidIndex)?;
    let first = group.reports.first().ok_or(Error::InvalidIndex)?;
    if group.reports.len() > MAX_REPORTS {
        return Err(Error::TooMany);
    }
    if first.body.len() > MAX_TEXT_BYTES || group.reports.iter().any(|r| r.body != first.body) {
        return Err(Error::InvalidIndex);
    }
    let text = first
        .body
        .get(passage.bytes.clone())
        .ok_or(Error::InvalidIndex)?;
    let clues = passage_clues(text, passage.bytes.start, rules)?;
    let origins = group
        .reports
        .iter()
        .map(|r| Origin {
            url: r.url.clone(),
            version: r.version,
            source: r.source,
        })
        .collect();
    Ok(PassageClues {
        passage: number,
        bytes: passage.bytes.clone(),
        origins,
        clues,
    })
}

fn validate_rules(rules: &Rules) -> Result<(), Error> {
    if rules
        .literals
        .len()
        .saturating_add(rules.time_cues.len())
        .saturating_add(rules.notices.len())
        > MAX_RULES
    {
        return Err(Error::TooMany);
    }
    let valid = |s: &str| {
        !s.is_empty() && s.len() <= 128 && s.trim() == s && !s.chars().any(char::is_control)
    };
    if rules.literals.iter().any(|l| l.id == 0 || !valid(&l.text))
        || rules.time_cues.iter().any(|c| !valid(&c.text))
        || rules.notices.iter().any(|r| {
            r.prefix.is_empty()
                || r.prefix.len() > 8
                || if r.numeric_parts == 0 {
                    !r.prefix.bytes().all(|b| b.is_ascii_alphabetic())
                } else {
                    !r.prefix.bytes().all(|b| b.is_ascii_uppercase())
                        || !(1..=3).contains(&r.numeric_parts)
                }
        })
    {
        return Err(Error::InvalidRules);
    }
    Ok(())
}

fn passage_clues(text: &str, offset: usize, rules: &Rules) -> Result<Vec<LocatedClue>, Error> {
    let mut literals = BTreeMap::<(usize, usize, Kind), BTreeSet<u32>>::new();
    for literal in &rules.literals {
        for (start, _) in text.match_indices(&literal.text) {
            let end = start + literal.text.len();
            if word_boundary(text, start, end) {
                literals
                    .entry((start, end, literal.kind))
                    .or_default()
                    .insert(literal.id);
                if literals.len() > MAX_CLUES_PER_PASSAGE {
                    return Err(Error::TooMany);
                }
            }
        }
    }
    let mut clues = literals
        .into_iter()
        .map(|((start, end, kind), ids)| LocatedClue {
            bytes: offset + start..offset + end,
            value: Clue::Literal {
                kind,
                ids: ids.into_iter().collect(),
            },
        })
        .collect::<Vec<_>>();
    for (start, token) in ascii_tokens(text) {
        if notice(text, start, token, &rules.notices) {
            clues.push(LocatedClue {
                bytes: offset + start..offset + start + token.len(),
                value: Clue::Notice,
            });
            if clues.len() > MAX_CLUES_PER_PASSAGE {
                return Err(Error::TooMany);
            }
        }
    }
    for cue in &rules.time_cues {
        for (start, _) in text.match_indices(&cue.text) {
            let end = start + cue.text.len();
            if word_boundary(text, start, end)
                && let Some((range, value)) = time_text::after_cue(text, end)
            {
                let clue = LocatedClue {
                    bytes: offset + range.start..offset + range.end,
                    value: Clue::Time {
                        role: cue.role,
                        value,
                    },
                };
                if !clues.contains(&clue) {
                    clues.push(clue);
                }
                if clues.len() > MAX_CLUES_PER_PASSAGE {
                    return Err(Error::TooMany);
                }
            }
        }
    }
    clues.sort_by_key(|c| (c.bytes.start, c.bytes.end));
    Ok(clues)
}

fn ascii_word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

// ASCII words must not be embedded in another ASCII word. CJK text commonly
// has no spaces, so non-ASCII literal edges do not require a separator.
fn word_boundary(text: &str, start: usize, end: usize) -> bool {
    let literal = &text[start..end];
    !(literal.chars().next().is_some_and(ascii_word)
        && text[..start].chars().next_back().is_some_and(ascii_word))
        && !(literal.chars().next_back().is_some_and(ascii_word)
            && text[end..].chars().next().is_some_and(ascii_word))
}

fn ascii_tokens(text: &str) -> impl Iterator<Item = (usize, &str)> {
    let token_char = |c: char| c.is_ascii_alphanumeric() || c == '_' || c == '-';
    text.char_indices().filter_map(move |(start, c)| {
        if !c.is_ascii_alphabetic() || text[..start].chars().next_back().is_some_and(token_char) {
            return None;
        }
        let len = text[start..]
            .chars()
            .take_while(|&ch| token_char(ch))
            .map(char::len_utf8)
            .sum::<usize>();
        Some((start, &text[start..start + len]))
    })
}

fn notice(text: &str, start: usize, token: &str, rules: &[NoticeRule]) -> bool {
    let mut parts = token.split('-');
    let prefix = parts.next().unwrap_or_default();
    rules.iter().any(|r| {
        if r.numeric_parts == 0 {
            let Some(suffix) = token.strip_prefix(&r.prefix) else {
                return false;
            };
            let before = text[..start].chars().next_back();
            let after = &text[start + token.len()..];
            return (1..=12).contains(&suffix.len())
                && suffix.bytes().all(|b| b.is_ascii_alphanumeric())
                && suffix.bytes().any(|b| b.is_ascii_digit())
                && before != Some('/')
                && !after.starts_with('/')
                && !after
                    .strip_prefix('.')
                    .is_some_and(|s| s.starts_with(|c: char| c.is_ascii_alphanumeric()));
        }
        if r.prefix != prefix {
            return false;
        }
        let mut numbers = parts.clone();
        (0..r.numeric_parts).all(|_| {
            numbers.next().is_some_and(|n| {
                (1..=6).contains(&n.len()) && n.bytes().all(|b| b.is_ascii_digit())
            })
        }) && numbers.next().is_none()
    })
}
