//! Local topic rules are edited and previewed explicitly on the Following page.
use crate::design_system::{ThemeTokens, typography};
use crate::state::State;
use crate::ui_kit::text_field;
use rune::{El, TextEdit, col, row};
use siftivra_core::briefing::TopicRule;

use super::widgets::{button, button_surface, eyebrow, muted, surface};

fn field(
    edit: &TextEdit,
    key: &str,
    label: &str,
    placeholder: &str,
    theme: ThemeTokens,
    enabled: bool,
    on_edit: impl Fn(&mut State) -> &mut TextEdit + 'static,
) -> El {
    let input = text_field(edit, typography::BODY, key, label, placeholder, theme)
        .w_full()
        .h(typography::CONTROL_HEIGHT)
        .px(10.0)
        .color(theme.text)
        .radius(theme.radius.control)
        .border(1.0, theme.control_border)
        .fill(theme.card)
        .on_edit(on_edit);
    let input = if enabled {
        input
    } else {
        input.disabled(true).focusable(false)
    };
    col()
        .w_full()
        .min_w(0.0)
        .gap(4.0)
        .child(eyebrow(label, theme))
        .child(input)
}

fn field_pair(first: El, second: El, horizontal: bool) -> El {
    if horizontal {
        row()
            .w_full()
            .gap(8.0)
            .child(col().grow(1.0).shrink().min_w(0.0).child(first))
            .child(col().grow(1.0).shrink().min_w(0.0).child(second))
    } else {
        col().w_full().gap(8.0).child(first).child(second)
    }
}

fn draft(state: &State, theme: ThemeTokens, width: f32) -> El {
    let draft = &state.briefing.topic_draft;
    let enabled = state.briefing.can_edit_topics();
    let preview = button_surface("briefing-topic-preview", "Preview matches", false, theme);
    let preview =
        if !enabled || draft.name.text.trim().is_empty() || draft.topic.text.trim().is_empty() {
            preview.disabled(true).focusable(false)
        } else {
            preview.on_press(|s: &mut State| s.briefing_preview_topic())
        };
    let name = field(
        &draft.name,
        "briefing-topic-name",
        "Rule name",
        "Rust releases",
        theme,
        enabled,
        |s| &mut s.briefing.topic_draft.name,
    );
    let topic = field(
        &draft.topic,
        "briefing-topic-term",
        "Topic or object",
        "Rust",
        theme,
        enabled,
        |s| &mut s.briefing.topic_draft.topic,
    );
    let aliases = field(
        &draft.aliases,
        "briefing-topic-aliases",
        "Aliases · comma separated",
        "rustc, Cargo",
        theme,
        enabled,
        |s| &mut s.briefing.topic_draft.aliases,
    );
    let exclusions = field(
        &draft.exclusions,
        "briefing-topic-exclusions",
        "Exclusions · comma separated",
        "tutorial",
        theme,
        enabled,
        |s| &mut s.briefing.topic_draft.exclusions,
    );
    // Each field needs enough room for its label and a usable text input.
    let horizontal = width >= 360.0;
    let mut panel = col()
        .key("briefing-topic-draft")
        .w_full()
        .gap(8.0)
        .child(field_pair(name, topic, horizontal))
        .child(field_pair(aliases, exclusions, horizontal))
        .child(preview);
    if let Some(preview) = state.briefing.topic_preview() {
        let save = button_surface("briefing-topic-save", "Confirm and save rule", false, theme);
        let save = if enabled {
            save.on_press(|s: &mut State| s.briefing_save_topic())
        } else {
            save.disabled(true).focusable(false)
        };
        panel = panel
            .child(muted(
                format!("{} matching reviewed events", preview.total),
                theme,
            ))
            .children(
                preview
                    .examples
                    .into_iter()
                    .map(|(_, title)| muted(title, theme)),
            )
            .child(save);
    } else {
        panel = panel.child(muted(
            "Preview the rule before saving. Names and topics are required. Use up to 16 aliases or exclusions.",
            theme,
        ));
    }
    panel
}

fn rule_view(rule: TopicRule, theme: ThemeTokens, enabled: bool) -> El {
    let id = rule.id;
    let paused = rule.paused;
    let pause = button(
        format!("briefing-topic-pause-{id}"),
        if paused { "Resume rule" } else { "Pause rule" },
        false,
        theme,
        move |s| s.briefing_pause_topic(id, !paused),
    );
    let remove = button(
        format!("briefing-topic-remove-{id}"),
        "Remove rule",
        false,
        theme,
        move |s| s.briefing_remove_topic(id),
    );
    let disable = |el: El| {
        if enabled {
            el
        } else {
            el.disabled(true).focusable(false)
        }
    };
    surface(format!("briefing-topic-rule-{id}"), theme)
        .child(eyebrow(&rule.name, theme))
        .child(muted(
            format!(
                "Topic: {} · {}",
                rule.topic,
                if paused { "Paused" } else { "Active" }
            ),
            theme,
        ))
        .children(
            (!rule.aliases.is_empty())
                .then(|| muted(format!("Aliases: {}", rule.aliases.join(", ")), theme)),
        )
        .children(
            (!rule.exclusions.is_empty())
                .then(|| muted(format!("Exclusions: {}", rule.exclusions.join(", ")), theme)),
        )
        .child(disable(pause))
        .child(disable(remove))
}

pub(super) fn view(state: &State, theme: ThemeTokens, width: f32) -> El {
    let open = state.briefing.topic_rules_open;
    let mut panel = col()
        .key("briefing-topic-rules")
        .w_full()
        .gap(8.0)
        .child(button(
            "briefing-topic-toggle",
            if open {
                "Hide topic rules"
            } else {
                "Manage topic rules"
            },
            open,
            theme,
            |s| {
                s.briefing.topic_rules_open = !s.briefing.topic_rules_open;
                s.briefing.topic_reset_confirm = false;
            },
        ));
    if !open {
        return panel;
    }
    let enabled = state.briefing.can_edit_topics();
    panel = panel.child(muted(
        "Rules match reviewed event titles and topics.",
        theme,
    ));
    if !enabled {
        panel = panel.child(muted(
            if !state.briefing.personalization_enabled() {
                "Turn personalization on to edit topic rules."
            } else {
                "Wait for the local profile or import to finish before editing topic rules."
            },
            theme,
        ));
    }
    panel = panel.child(draft(state, theme, width));
    let rules = state.briefing.topic_rules();
    if rules.is_empty() {
        panel = panel.child(muted("No saved topic rules.", theme));
    }
    panel = panel.children(
        rules
            .into_iter()
            .map(|rule| rule_view(rule, theme, enabled)),
    );
    if !state.briefing.has_topic_preferences() {
        return panel;
    }
    if state.briefing.topic_reset_confirm {
        let confirm = button(
            "briefing-topic-reset-confirm",
            "Confirm reset",
            false,
            theme,
            |s| {
                s.briefing.topic_reset_confirm = false;
                s.briefing_reset_topics();
            },
        );
        panel = panel
            .child(muted(
                "Remove all topic rules? Event follows and review history are kept.",
                theme,
            ))
            .child(if enabled {
                confirm
            } else {
                confirm.disabled(true).focusable(false)
            })
            .child(button(
                "briefing-topic-reset-cancel",
                "Cancel",
                false,
                theme,
                |s| {
                    s.briefing.topic_reset_confirm = false;
                },
            ));
    } else {
        let reset = button(
            "briefing-topic-reset",
            "Reset topic rules",
            false,
            theme,
            |s| {
                s.briefing.topic_reset_confirm = true;
            },
        );
        panel = panel.child(if enabled {
            reset
        } else {
            reset.disabled(true).focusable(false)
        });
    }
    panel
}
