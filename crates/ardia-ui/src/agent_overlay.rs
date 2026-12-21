use std::time::{Duration, Instant};

use gpui::{AnyElement, SharedString, div, prelude::*};

use ardia_theme::tokens::{radius, space};

use crate::host_data::{AgentPanel, AgentQuestion};
use crate::msg::Msg;
use crate::primitives::controls::PillButton;
use crate::scale::px;
use crate::window::chrome::Chrome;
use crate::window::layout::Rect;
use crate::window::motion::{Curve, Motion};

pub const MARGIN: f32 = 16.0;
pub const TOP: f32 = 14.0;
pub const WIDTH: f32 = 340.0;
pub const MIN_WIDTH: f32 = 220.0;
const FADE: Duration = Duration::from_millis(200);
const NOTE_FADE_MS: u64 = 400;

pub struct Overlay {
    pub panel: AgentPanel,
    motion: Motion,
    fading_note: Option<String>,
}

impl Default for Overlay {
    fn default() -> Self {
        Overlay {
            panel: AgentPanel::default(),
            motion: Motion::rest(0.0),
            fading_note: None,
        }
    }
}

impl Overlay {
    pub fn sync(&mut self, panel: AgentPanel, now: Instant) -> bool {
        if panel == self.panel {
            return false;
        }
        let leaving = self.panel.note.clone();
        self.panel = panel;
        let shown = self.visible();
        self.fading_note = if shown { None } else { leaving };
        self.motion
            .go(if shown { 1.0 } else { 0.0 }, FADE, Curve::EaseOut, now);
        true
    }

    pub fn visible(&self) -> bool {
        self.panel.note.is_some() || self.panel.question.is_some()
    }

    pub fn opacity(&self, now: Instant) -> f32 {
        self.motion.value(now)
    }

    pub fn needs_frame(&self, now: Instant) -> bool {
        if self.motion.running(now) {
            return true;
        }
        match self.panel.note_until {
            Some(until) => until.saturating_sub(epoch_ms()) <= NOTE_FADE_MS,
            None => false,
        }
    }

    fn note_text(&self) -> Option<String> {
        self.panel.note.clone().or_else(|| self.fading_note.clone())
    }

    fn note_opacity(&self) -> f32 {
        let Some(until) = self.panel.note_until else {
            return 1.0;
        };
        let left = until.saturating_sub(epoch_ms()) as f32 / NOTE_FADE_MS as f32;
        left.clamp(0.0, 1.0)
    }
}

pub fn epoch_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|since| since.as_millis() as u64)
        .unwrap_or_default()
}

pub fn render(
    c: &Chrome,
    page: Rect,
    corner_plate: Option<Rect>,
    overlay: &Overlay,
    now: Instant,
) -> Option<AnyElement> {
    let opacity = overlay.opacity(now);
    if opacity <= 0.01 {
        return None;
    }
    let room = (page.w - 2.0 * MARGIN).max(0.0);
    if room <= 0.0 {
        return None;
    }
    let width = WIDTH.min(room).max(MIN_WIDTH.min(room));
    let left = page.right() - MARGIN - width;
    let edge = crate::window::caption_buttons::top_below_corner_plate(
        corner_plate,
        left,
        width,
        page.y,
    );
    let top = edge + TOP;
    let p = c.p;
    let note = overlay.note_text().map(|text| {
        div()
            .id("agent-note")
            .debug_selector(|| "agent-note".into())
            .flex()
            .flex_row()
            .items_center()
            .gap(px(space::S))
            .opacity(overlay.note_opacity())
            .child(
                div()
                    .flex_none()
                    .size(px(7.))
                    .rounded_full()
                    .bg(p.text_secondary),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(px(crate::primitives::tokens::type_size::small()))
                    .text_color(p.text_secondary)
                    .child(SharedString::from(text)),
            )
    });
    let question = overlay
        .panel
        .question
        .as_ref()
        .map(|question| question_card(c, question));
    if note.is_none() && question.is_none() {
        return None;
    }
    Some(
        c.p.control_panel("agent-overlay", radius::card())
            .debug_selector(|| "agent-overlay".into())
            .absolute()
            .left(px(left))
            .top(px(top))
            .w(px(width))
            .opacity(opacity)
            .flex()
            .flex_col()
            .gap(px(space::S))
            .p(px(space::M))
            .children(note)
            .children(question)
            .into_any_element(),
    )
}

fn question_card(c: &Chrome, question: &AgentQuestion) -> AnyElement {
    let p = c.p;
    let options = if question.options.is_empty() {
        vec!["Yes".to_owned(), "No".to_owned()]
    } else {
        question.options.clone()
    };
    let buttons = div()
        .flex()
        .flex_wrap()
        .gap(px(space::S))
        .children(options.into_iter().map(|option| {
            let id = format!("agent-option:{option}");
            PillButton::new(id, option.clone(), p)
                .chip()
                .on_click(c.emit.click(Msg::AgentAnswer(option)))
        }));
    div()
        .id("agent-question")
        .debug_selector(|| "agent-question".into())
        .flex()
        .flex_col()
        .gap(px(space::S))
        .child(
            div()
                .text_size(px(crate::primitives::tokens::type_size::body()))
                .text_color(p.text)
                .child(SharedString::from(question.text.clone())),
        )
        .child(buttons)
        .into_any_element()
}
