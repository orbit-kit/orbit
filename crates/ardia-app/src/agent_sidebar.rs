use std::time::Duration;

use ardia_state::WindowId;
use ardia_state::actions::Action;

use crate::coordinator::AppCoordinator;

pub const HOLD: Duration = Duration::from_millis(2500);

pub fn reveal(c: &AppCoordinator, window: &WindowId) {
    if window.as_str().is_empty() {
        return;
    }
    c.dispatch_quietly(Action::RevealSidebarForAgent {
        window: window.clone(),
    });
    let Some(sidebar) = c
        .store()
        .snapshot()
        .window(window.as_str())
        .and_then(|w| w.agent_sidebar)
    else {
        return;
    };
    if !sidebar.auto_hide {
        return;
    }
    arm(c, window.clone(), sidebar.seq);
}

fn arm(c: &AppCoordinator, window: WindowId, seq: u64) {
    let token = crate::counted::token();
    c.later_under("agent sidebar hold", token, HOLD, move |coordinator| {
        coordinator.dispatch_quietly(Action::HideSidebarForAgent { window, seq });
    });
}
