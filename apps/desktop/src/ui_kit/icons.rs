//! Small local icon catalogue for the desktop UI.
//!
//! Glyph files come from `lucide-static` 1.96.0. Their source and ISC/MIT
//! notices are preserved in [`icons/README.md`](icons/README.md) and
//! [`icons/LICENSE.txt`](icons/LICENSE.txt).

pub(crate) static SUN: rune::Icon = rune::Icon::svg("lucide-sun", include_str!("icons/sun.svg"));
pub(crate) static MOON: rune::Icon = rune::Icon::svg("lucide-moon", include_str!("icons/moon.svg"));
pub(crate) static SEARCH: rune::Icon =
    rune::Icon::svg("lucide-search", include_str!("icons/search.svg"));
pub(crate) static NEWSPAPER: rune::Icon =
    rune::Icon::svg("lucide-newspaper", include_str!("icons/newspaper.svg"));
pub(crate) static COMPASS: rune::Icon =
    rune::Icon::svg("lucide-compass", include_str!("icons/compass.svg"));
pub(crate) static HISTORY: rune::Icon =
    rune::Icon::svg("lucide-history", include_str!("icons/history.svg"));
pub(crate) static BOOKMARK: rune::Icon =
    rune::Icon::svg("lucide-bookmark", include_str!("icons/bookmark.svg"));
pub(crate) static EYE_OFF: rune::Icon =
    rune::Icon::svg("lucide-eye-off", include_str!("icons/eye-off.svg"));
pub(crate) static BOOK_OPEN: rune::Icon =
    rune::Icon::svg("lucide-book-open", include_str!("icons/book-open.svg"));
pub(crate) static REFRESH_CW: rune::Icon =
    rune::Icon::svg("lucide-refresh-cw", include_str!("icons/refresh-cw.svg"));
pub(crate) static EXTERNAL_LINK: rune::Icon = rune::Icon::svg(
    "lucide-external-link",
    include_str!("icons/external-link.svg"),
);
