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
    let mut advertised_default = false;
    let mut labeled_default = false;
    let mut actions = Vec::new();
    for action in &notification.actions {
        let labeled = !action.label.trim().is_empty();
        let policy = match action.key.as_str() {
            "inline-reply" => continue,
            "default" => {
                // Repeated default keys invoke one target. Prefer the first visible label
                advertised_default = true;
                if labeled_default {
                    continue;
                }
                labeled_default = labeled;
                default_policy
            }
            key if key.trim().is_empty() => continue,
            _ => button_policy,
        };
        if policy != ApplicationActionPolicy::Deny && labeled {
            actions.push(action_view(action, policy));
        }
    }
    let default_key = (advertised_default && default_policy == ApplicationActionPolicy::Allow)
        .then(|| "default".to_string());
    if advertised_default && !labeled_default && default_policy == ApplicationActionPolicy::Confirm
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
