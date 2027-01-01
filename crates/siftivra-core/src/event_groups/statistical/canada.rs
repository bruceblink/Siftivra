//! Recognize paired language versions of one Statistics Canada Daily item.
//! The archive date and item letter identify the publication, not the
//! statistical reference period or the relationship to a later revision.

use super::Language;
use crate::vnext::CanonicalArticleUrl;
use time::{Date, Month};

const PREFIX: &str = "https://www150.statcan.gc.ca/n1/daily-quotidien/";

pub(super) fn parse(url: &CanonicalArticleUrl) -> Option<(String, Language, Date)> {
    let path = url.as_str().strip_prefix(PREFIX)?;
    let (archive_date, filename) = path.split_once('/')?;
    let (item, language) = if let Some(item) = filename.strip_suffix("-eng.htm") {
        (item, Language::English)
    } else {
        (filename.strip_suffix("-fra.htm")?, Language::French)
    };
    // The date appears in both the archive directory and the item name.
    // Check ASCII before slicing so malformed UTF-8 cannot split a character.
    let bytes = item.as_bytes();
    if bytes.len() != 9
        || !bytes.starts_with(b"dq")
        || !bytes[2..8].iter().all(u8::is_ascii_digit)
        || !bytes[8].is_ascii_lowercase()
        || archive_date != &item[2..8]
    {
        return None;
    }
    let date = &item[2..8];
    // Daily archive identifiers use two-digit years. Interpret them within
    // 2000–2099 for calendar validation, retaining the original identifier.
    let year = 2000 + date[..2].parse::<i32>().ok()?;
    let month = Month::try_from(date[2..4].parse::<u8>().ok()?).ok()?;
    let day = date[4..].parse::<u8>().ok()?;
    let date = Date::from_calendar_date(year, month, day).ok()?;
    Some((item.to_owned(), language, date))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(url: &str) -> Option<(String, Language, Date)> {
        parse(&CanonicalArticleUrl::parse(url).unwrap())
    }

    #[test]
    fn pairs_only_the_same_archive_item() {
        let en = item(&format!("{PREFIX}240229/dq240229b-eng.htm")).unwrap();
        let fr = item(&format!("{PREFIX}240229/dq240229b-fra.htm")).unwrap();
        assert_eq!(en.0, "dq240229b");
        assert_eq!(en.0, fr.0);
        assert_eq!(en.1, Language::English);
        assert_eq!(fr.1, Language::French);
        assert_ne!(
            en.0,
            item(&format!("{PREFIX}240229/dq240229a-fra.htm"))
                .unwrap()
                .0
        );
    }

    #[test]
    fn rejects_other_hosts_paths_and_invalid_dates() {
        for path in [
            "230229/dq230229a-eng.htm",
            "240431/dq240431a-eng.htm",
            "240000/dq240000a-eng.htm",
            "240229/dq240228a-eng.htm",
            "240229/dq240229A-eng.htm",
            "240229/dq240229a-ENG.htm",
            "240229/dq240229a-eng.htm?x=1",
            "240229/dq240229a-fra.htm#part",
            "240229/dq240229a-eng.htm/extra",
            "240229/dq240229aa-eng.htm",
            "240229/dq24022éa-eng.htm",
        ] {
            assert!(item(&format!("{PREFIX}{path}")).is_none(), "{path}");
        }
        for url in [
            "http://www150.statcan.gc.ca/n1/daily-quotidien/240229/dq240229a-eng.htm",
            "https://www150.statcan.gc.ca.example.test/n1/daily-quotidien/240229/dq240229a-eng.htm",
            "https://www150.statcan.gc.ca/n1/other/240229/dq240229a-eng.htm",
        ] {
            assert!(item(url).is_none(), "{url}");
        }
    }
}
