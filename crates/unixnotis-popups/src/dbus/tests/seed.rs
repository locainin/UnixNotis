use async_channel::bounded;
use unixnotis_core::{ControlState, NotificationView, PopupAdmissionView, PopupDeliveryStage};

use super::{refresh_rows, seed_state, PopupSeedSource, SeedKind};
use crate::dbus::UiEvent;

struct Source {
    fail: Option<&'static str>,
}

impl Source {
    fn fetch<T: Default>(&self, method: &str) -> zbus::Result<T> {
        if self.fail == Some(method) {
            Err(zbus::Error::Failure("unavailable".into()))
        } else {
            Ok(T::default())
        }
    }
}

impl PopupSeedSource for Source {
    async fn state(&self) -> zbus::Result<ControlState> {
        self.fetch("GetState")
    }

    async fn candidates(&self) -> zbus::Result<Vec<NotificationView>> {
        self.fetch("ListPopupCandidates")
    }

    async fn active(&self) -> zbus::Result<Vec<NotificationView>> {
        self.fetch("ListActive")
    }
}

#[tokio::test]
async fn initial_seed_uses_candidates_only() {
    let (tx, rx) = bounded(1);
    let source = Source {
        fail: Some("ListActive"),
    };
    let (commands, _rx) = tokio::sync::mpsc::channel(1);
    seed_state(&source, &tx, SeedKind::Initial(commands.clone()))
        .await
        .expect("initial seed");
    assert!(matches!(
        rx.try_recv(),
        Ok(UiEvent::Seed {
            commands: installed,
            ..
        }) if installed.same_channel(&commands)
    ));
}

#[tokio::test]
async fn failed_reads_name_the_method_without_sending_partial_state() {
    let (tx, rx) = bounded(1);
    for method in ["GetState", "ListPopupCandidates", "ListActive"] {
        let source = Source { fail: Some(method) };
        let err = seed_state(&source, &tx, SeedKind::Refresh)
            .await
            .expect_err("failed fetch");
        assert!(err.to_string().contains(method));
        assert!(rx.try_recv().is_err());
    }
}

#[tokio::test]
async fn closed_seed_channel_returns_error() {
    let (tx, rx) = bounded(1);
    drop(rx);
    let err = seed_state(&Source { fail: None }, &tx, SeedKind::Refresh)
        .await
        .expect_err("closed queue");
    assert!(err.to_string().contains("UI delivery"));
}

#[test]
fn later_active_read_excludes_replaced_closed_suppressed_and_already_visible_candidates() {
    let mut original = crate::support::notification();
    original.popup_decision.admission_at_commit = PopupAdmissionView::Show;
    original.popup_decision.delivery_stage = PopupDeliveryStage::Admitted;
    let row = |id| NotificationView {
        id,
        ..original.clone()
    };
    let mut replaced = row(2);
    replaced.generation += 1;
    let mut suppressed = row(3);
    suppressed.popup_decision.admission_at_commit = PopupAdmissionView::Rule;
    let mut visible = row(4);
    visible.popup_decision.delivery_stage = PopupDeliveryStage::Visible;
    let active = vec![row(5), visible, suppressed, replaced.clone(), row(1)];
    let remaining = (1..=4).chain([6]).map(|id| (row(id).key(), 42)).collect();
    let (candidates, order) = refresh_rows(remaining, active);
    assert_eq!(
        order,
        [row(5).key(), row(4).key(), replaced.key(), row(1).key()]
    );
    assert_eq!(candidates.len(), 1);
    assert_eq!(candidates[0].key(), row(1).key());
    assert_eq!(candidates[0].popup_hide_after_ms, 42);
}
