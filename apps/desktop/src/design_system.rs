//! Semantic UI tokens shared by the Rune desktop views.
//!
//! The token layer keeps product meaning separate from Rune's default theme.
//! The current desktop shell still uses the dark appearance by default, but
//! all view code receives the same typed token set so a later appearance switch
//! does not require each component to choose colors independently.

use rune::{Color, oklcha, tok};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Appearance {
    Dark,
    Light,
}

impl Appearance {
    pub(crate) const fn is_dark(self) -> bool {
        matches!(self, Self::Dark)
    }

    pub(crate) const fn toggled(self) -> Self {
        match self {
            Self::Dark => Self::Light,
            Self::Light => Self::Dark,
        }
    }

    pub(crate) const fn toggle_label(self) -> &'static str {
        match self {
            Self::Dark => "Switch to light theme",
            Self::Light => "Switch to dark theme",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Spacing {
    pub(crate) xs: f32,
    pub(crate) sm: f32,
    pub(crate) md: f32,
    pub(crate) lg: f32,
    pub(crate) xl: f32,
    pub(crate) xxl: f32,
}

impl Spacing {
    const PRODUCT: Self = Self {
        xs: 4.0,
        sm: 8.0,
        md: 12.0,
        lg: 16.0,
        xl: 24.0,
        xxl: 32.0,
    };
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Radius {
    pub(crate) control: f32,
    pub(crate) surface: f32,
    pub(crate) panel: f32,
    pub(crate) pill: f32,
}

impl Radius {
    const PRODUCT: Self = Self {
        control: 8.0,
        surface: 10.0,
        panel: 16.0,
        pill: 999.0,
    };
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Typography {
    pub(crate) body_size: f32,
    pub(crate) body_line_height: f32,
    pub(crate) label_size: f32,
    pub(crate) title_size: f32,
    pub(crate) article_title_size: f32,
}

impl Typography {
    const PRODUCT: Self = Self {
        body_size: 13.0,
        body_line_height: 20.0,
        label_size: 12.0,
        title_size: 22.0,
        article_title_size: 28.0,
    };
}

/// Product semantics resolved to Rune colours and geometry values.
///
/// The fields matching `tok::Theme` keep the migration small. Additional
/// semantic fields are the only source for product-specific state colours.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ThemeTokens {
    pub(crate) dark: bool,
    pub(crate) bg: Color,
    pub(crate) card: Color,
    pub(crate) card_border: Color,
    pub(crate) text: Color,
    pub(crate) text_secondary: Color,
    pub(crate) separator: Color,
    pub(crate) control_track: Color,
    pub(crate) control_off: Color,
    pub(crate) indicator: Color,
    pub(crate) knob: Color,
    pub(crate) hover: Color,
    pub(crate) press: Color,
    pub(crate) shadow: Color,
    pub(crate) shadow_soft: Color,
    pub(crate) edge: Color,
    pub(crate) knob_shadow: Color,
    pub(crate) canvas: Color,
    pub(crate) surface: Color,
    pub(crate) sidebar: Color,
    pub(crate) accent: Color,
    pub(crate) accent_text: Color,
    pub(crate) selected: Color,
    pub(crate) focus: Color,
    pub(crate) danger: Color,
    pub(crate) success: Color,
    pub(crate) warning: Color,
    pub(crate) offline: Color,
    pub(crate) spacing: Spacing,
    pub(crate) radius: Radius,
    pub(crate) typography: Typography,
}

impl ThemeTokens {
    /// Resolve the semantic tokens for an appearance. Accent text stays white
    /// on the approved blue surface so both appearances meet the text ratio.
    pub(crate) fn for_appearance(dark: bool) -> Self {
        let base = tok::theme(dark);
        // Keep the product accent within the approved blue direction while
        // meeting the WCAG text ratio with the white accent label.
        let accent = oklcha(0.540766, 0.140126, 255.185, 1.0);
        let accent_text = oklcha(1.0, 0.0, 0.0, 1.0);
        let selected = if dark {
            oklcha(0.34, 0.09, 256.0, 1.0)
        } else {
            oklcha(0.93, 0.035, 256.0, 1.0)
        };
        let focus = if dark {
            oklcha(0.78, 0.12, 256.0, 1.0)
        } else {
            oklcha(0.52, 0.15, 256.0, 1.0)
        };
        let danger = if dark {
            oklcha(0.76, 0.13, 25.0, 1.0)
        } else {
            oklcha(0.53, 0.16, 25.0, 1.0)
        };
        let success = if dark {
            oklcha(0.77, 0.13, 150.0, 1.0)
        } else {
            oklcha(0.480492, 0.108821, 153.877, 1.0)
        };
        let warning = if dark {
            oklcha(0.82, 0.13, 75.0, 1.0)
        } else {
            oklcha(0.60, 0.16, 75.0, 1.0)
        };
        let offline = base.text_secondary;

        Self {
            dark,
            bg: base.bg,
            card: base.card,
            card_border: base.card_border,
            text: base.text,
            text_secondary: base.text_secondary,
            separator: base.separator,
            control_track: base.control_track,
            control_off: base.control_off,
            indicator: base.indicator,
            knob: base.knob,
            hover: base.hover,
            press: base.press,
            shadow: base.shadow,
            shadow_soft: base.shadow_soft,
            edge: base.edge,
            knob_shadow: base.knob_shadow,
            canvas: base.bg,
            surface: base.card,
            sidebar: base.card,
            accent,
            accent_text,
            selected,
            focus,
            danger,
            success,
            warning,
            offline,
            spacing: Spacing::PRODUCT,
            radius: Radius::PRODUCT,
            typography: Typography::PRODUCT,
        }
    }

    pub(crate) fn for_mode(appearance: Appearance) -> Self {
        Self::for_appearance(appearance.is_dark())
    }
}

#[cfg(test)]
mod tests {
    use super::{Appearance, ThemeTokens};

    #[test]
    fn appearance_toggle_is_deterministic_and_labels_next_mode() {
        assert_eq!(Appearance::Dark.toggled(), Appearance::Light);
        assert_eq!(Appearance::Light.toggled(), Appearance::Dark);
        assert_eq!(Appearance::Dark.toggle_label(), "Switch to light theme");
        assert_eq!(Appearance::Light.toggle_label(), "Switch to dark theme");
    }

    #[test]
    fn appearance_switch_changes_canvas_and_keeps_semantic_tokens_distinct() {
        let dark = ThemeTokens::for_mode(Appearance::Dark);
        let light = ThemeTokens::for_mode(Appearance::Light);

        assert!(dark.dark);
        assert!(!light.dark);
        assert_ne!(dark.canvas, light.canvas);
        assert_ne!(dark.surface, light.surface);
        assert_ne!(dark.accent, dark.canvas);
        assert_ne!(dark.selected, dark.surface);
        assert_ne!(light.selected, light.surface);
    }

    #[test]
    fn product_geometry_has_ordered_spacing_and_radii() {
        let tokens = ThemeTokens::for_appearance(true);

        assert!(tokens.spacing.xs < tokens.spacing.sm);
        assert!(tokens.spacing.sm < tokens.spacing.md);
        assert!(tokens.spacing.md < tokens.spacing.lg);
        assert!(tokens.spacing.lg < tokens.spacing.xl);
        assert!(tokens.spacing.xl < tokens.spacing.xxl);
        assert!(tokens.radius.control < tokens.radius.surface);
        assert!(tokens.radius.surface < tokens.radius.panel);
        assert!(tokens.radius.panel < tokens.radius.pill);
        assert!(tokens.typography.body_line_height > tokens.typography.body_size);
    }

    #[test]
    fn state_tokens_are_opaque_and_focus_is_visible() {
        let tokens = ThemeTokens::for_appearance(true);
        assert_eq!(tokens.focus.a, 1.0);
        assert_eq!(tokens.danger.a, 1.0);
        assert_eq!(tokens.success.a, 1.0);
        assert_eq!(tokens.warning.a, 1.0);
        assert_eq!(tokens.offline.a, tokens.text_secondary.a);
        assert_ne!(tokens.focus, tokens.separator);
    }
}
