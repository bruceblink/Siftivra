//! Recognize the official Eurostat Euro indicators product URL used by both
//! language versions. The product code identifies a publication, not a
//! statistical period or a revision chain. Other URL forms are left unknown.

use super::Language;
use crate::vnext::CanonicalArticleUrl;
use time::{Date, Month};

const PREFIX: &str = "https://ec.europa.eu/eurostat/";

pub(super) fn parse(url: &CanonicalArticleUrl) -> Option<(String, Language, Date)> {
    let path = url.as_str().strip_prefix(PREFIX)?;
    let (locale, item) = if let Some(item) = path.strip_prefix("en/web/products-euro-indicators/w/")
    {
        (Language::English, item)
    } else {
        (
            Language::French,
            path.strip_prefix("fr/web/products-euro-indicators/w/")?,
        )
    };
    // The observed GDP product family uses 2-DDMMYYYY-AP. Reject alternate
    // suffixes, query parameters, fragments and additional path segments.
    let date = item.strip_prefix("2-")?.strip_suffix("-ap")?;
    if date.len() != 8 || !date.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let day = date[..2].parse::<u8>().ok()?;
    let month = Month::try_from(date[2..4].parse::<u8>().ok()?).ok()?;
    let year = date[4..].parse::<i32>().ok()?;
    if year == 0 {
        return None;
    }
    let date = Date::from_calendar_date(year, month, day).ok()?;
    Some((item.to_owned(), locale, date))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn product(path: &str) -> Option<(String, Language, Date)> {
        parse(&CanonicalArticleUrl::parse(path).unwrap())
    }

    #[test]
    fn language_versions_share_the_full_publication_code() {
        let base = "https://ec.europa.eu/eurostat";
        let en = product(&format!(
            "{base}/en/web/products-euro-indicators/w/2-29022024-ap"
        ))
        .unwrap();
        let fr = product(&format!(
            "{base}/fr/web/products-euro-indicators/w/2-29022024-ap"
        ))
        .unwrap();
        assert_eq!(en.0, "2-29022024-ap");
        assert_eq!(en.0, fr.0);
        assert!(matches!(en.1, Language::English));
        assert!(matches!(fr.1, Language::French));
    }

    #[test]
    fn rejects_noncanonical_or_invalid_products() {
        let base = "https://ec.europa.eu/eurostat/en/web/products-euro-indicators/w/";
        for item in [
            "2-29022023-ap",
            "2-31042024-ap",
            "2-00122024-ap",
            "2-01000000-ap",
            "2-01012024-AP",
            "2-01012024-aa",
            "2-01012024-ap/",
            "2-01012024-ap?x=1",
            "2-01012024-ap#x",
            "2-01012024-ap/extra",
            "2-0101202x-ap",
            "2-０１０１２０２４-ap",
        ] {
            assert!(product(&format!("{base}{item}")).is_none(), "{item}");
        }
        for url in [
            "http://ec.europa.eu/eurostat/en/web/products-euro-indicators/w/2-01012024-ap",
            "https://ec.europa.eu.example.test/eurostat/en/web/products-euro-indicators/w/2-01012024-ap",
            "https://ec.europa.eu/eurostat/de/web/products-euro-indicators/w/2-01012024-ap",
            "https://ec.europa.eu/eurostat/en/web/other/w/2-01012024-ap",
        ] {
            assert!(product(url).is_none(), "{url}");
        }
    }
}
