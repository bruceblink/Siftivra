//! Small local icon catalogue for the desktop UI.
//!
//! Glyph files come from `lucide-static` 1.96.0. Their source and ISC/MIT
//! notices are preserved in [`icons/README.md`](icons/README.md) and
//! [`icons/LICENSE.txt`](icons/LICENSE.txt).

/// Siftivra's original full-color mark, shared with the application icon.
pub(crate) static SIFTIVRA_BRAND: rune::Icon = rune::Icon::svg(
    "siftivra-brand",
    include_str!("../../assets/siftivra-icon.svg"),
);

pub(crate) static SUN: rune::Icon = rune::Icon::svg("lucide-sun", include_str!("icons/sun.svg"));
pub(crate) static MOON: rune::Icon = rune::Icon::svg("lucide-moon", include_str!("icons/moon.svg"));
// Original line icons for the Siftivra utility navigation.
pub(crate) static SETTINGS: rune::Icon = rune::Icon::svg(
    "siftivra-settings",
    r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M10 2h4l.7 2.7 1.8.8 2.4-1.4 2.8 2.8-1.4 2.4.8 1.8L24 12l-2.9.9-.8 1.8 1.4 2.4-2.8 2.8-2.4-1.4-1.8.8L14 22h-4l-.7-2.7-1.8-.8-2.4 1.4-2.8-2.8 1.4-2.4-.8-1.8L0 12l2.9-.9.8-1.8-1.4-2.4 2.8-2.8 2.4 1.4 1.8-.8z"/><circle cx="12" cy="12" r="3.2"/></svg>"#,
);
pub(crate) static ACCOUNT: rune::Icon = rune::Icon::svg(
    "siftivra-account",
    r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="7.5" r="3.5"/><path d="M4 21v-2a8 8 0 0 1 16 0v2"/></svg>"#,
);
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

// Original read-later clock glyph; no added icon dependency.
pub(crate) static LATER: rune::Icon = rune::Icon::svg(
    "siftivra-later",
    r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="9"/><path d="M12 6v6l4 2"/></svg>"#,
);
