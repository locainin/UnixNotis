//! Card activation and visible application actions

use unixnotis_core::{Action, ApplicationActionPolicy, NotificationView};

use super::{
    clamp_label_text, ActionPresentation, ActionView, NotificationKind, ACTION_LABEL_MAX_CHARS,
};

pub(super) fn visible_actions(
    notification: &NotificationView,
    kind: NotificationKind,
) -> ActionPresentation {
    let default_policy = notification.attribution.default_activation_policy();
    let button_policy = notification.attribution.action_button_policy();
    let mut advertised_default = None;
    let mut actions = Vec::new();
    for action in &notification.actions {
        // The first default controls card activation even when it has no button label
        let policy = match action.key.as_str() {
            "inline-reply" => continue,
            "default" => {
                advertised_default.get_or_insert(action);
                default_policy
            }
            key if key.trim().is_empty() => continue,
            _ => button_policy,
        };
        if policy != ApplicationActionPolicy::Deny && !action.label.trim().is_empty() {
            actions.push(action_view(action, policy));
        }
    }
    let default_key = advertised_default
        .filter(|_| default_policy == ApplicationActionPolicy::Allow)
        .map(|action| action.key.clone());
    if default_policy == ApplicationActionPolicy::Confirm
        && advertised_default.is_some_and(|action| action.label.trim().is_empty())
    {
        // Confirmable blank defaults need an explicit control instead of hidden card activation
        actions.push(ActionView {
            key: "default".to_string(),
            label: "Open notification".to_string(),
            policy: ApplicationActionPolicy::Confirm,
        });
    }
    let overflow = actions.split_off(actions.len().min(kind.action_limit()));
    ActionPresentation {
        default_key,
        primary: actions,
        overflow,
    }
}

fn action_view(action: &Action, policy: ApplicationActionPolicy) -> ActionView {
    ActionView {
        key: action.key.clone(),
        label: clamp_label_text(&action.label, ACTION_LABEL_MAX_CHARS).into_owned(),
        policy,
    }
}
