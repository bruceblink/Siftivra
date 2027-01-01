//! Shared text roles and control dimensions for desktop views.

use super::{Spacing, Typography};
use rune::tok::TextStyle;

const TYPE: Typography = Typography::PRODUCT;
pub(crate) const PAGE_TITLE: TextStyle =
    TextStyle::new(TYPE.article_title_size, 600.0).lh(TYPE.article_title_line_height);
pub(crate) const PANEL_TITLE: TextStyle =
    TextStyle::new(TYPE.title_size, 600.0).lh(TYPE.title_line_height);
pub(crate) const ROW_TITLE: TextStyle =
    TextStyle::new(TYPE.row_title_size, 600.0).lh(TYPE.row_title_line_height);
pub(crate) const BODY: TextStyle = TextStyle::new(TYPE.body_size, 400.0).lh(TYPE.body_line_height);
pub(crate) const META: TextStyle = TextStyle::new(TYPE.meta_size, 400.0).lh(TYPE.meta_line_height);
pub(crate) const CAPTION: TextStyle =
    TextStyle::new(TYPE.label_size, 600.0).lh(TYPE.label_line_height);
pub(crate) const ACTION: TextStyle =
    TextStyle::new(TYPE.action_size, 500.0).lh(TYPE.action_line_height);

pub(crate) const COMPACT_CONTROL_HEIGHT: f32 = 34.0;
pub(crate) const CONTROL_HEIGHT: f32 = COMPACT_CONTROL_HEIGHT + 2.0;
pub(crate) const CONTROL_GAP: f32 = Spacing::PRODUCT.sm;
pub(crate) const CONTENT_GAP: f32 = Spacing::PRODUCT.lg;
