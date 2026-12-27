use std::time::{Duration, Instant};

use gpui::{AnyElement, Hsla, SharedString, div, prelude::*};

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
pub const NOTE_FADE_MS: u64 = 400;
const CARD_SLIDE: f32 = 22.0;
const TOKEN_EVERY: Duration = Duration::from_millis(55);
const TOKEN_TRAVEL: Duration = Duration::from_millis(190);
const TOKEN_SLIDE: f32 = 12.0;
const PILL_DELAY: Duration = Duration::from_millis(90);
const PILL_STAGGER: Duration = Duration::from_millis(55);
const PILL_TRAVEL: Duration = Duration::from_millis(200);
const PILL_SLIDE: f32 = 12.0;

#[derive(Clone, Debug, Default)]
struct Stream {
    key: String,
    words: usize,
    started: Option<Instant>,
}

impl Stream {
    fn follow(&mut self, key: String, now: Instant) -> bool {
        if key == self.key {
            return false;
        }
        self.words = key.split_whitespace().count();
        self.key = key;
        self.started = (!self.key.is_empty()).then_some(now);
        true
    }

    fn clear(&mut self) {
        self.key.clear();
        self.words = 0;
        self.started = None;
    }

    fn elapsed(&self, now: Instant) -> Duration {
        self.started
            .map(|start| now.saturating_duration_since(start))
            .unwrap_or(Duration::MAX)
    }

    fn last_word_at(&self) -> Duration {
        if self.words == 0 {
            return Duration::ZERO;
        }
        TOKEN_EVERY * (self.words - 1) as u32 + TOKEN_TRAVEL
    }

    fn revealed(&self, now: Instant) -> usize {
        if self.words == 0 {
            return 0;
        }
        let elapsed = self.elapsed(now);
        if elapsed == Duration::MAX {
            return self.words;
        }
        ((elapsed.as_nanos() / TOKEN_EVERY.as_nanos()) as usize + 1).min(self.words)
    }

    fn running(&self, now: Instant) -> bool {
        self.started.is_some() && self.elapsed(now) < self.last_word_at()
    }
}

fn step(elapsed: Duration, delay: Duration, travel: Duration) -> f32 {
    let since = elapsed.saturating_sub(delay);
    if since >= travel {
        return 1.0;
    }
    Curve::EaseOut.apply(since.as_secs_f32() / travel.as_secs_f32())
}

fn streamed_words(
    text: &str,
    stream: &Stream,
    now: Instant,
    color: Hsla,
    size: f32,
) -> AnyElement {
    let elapsed = stream.elapsed(now);
    let words: Vec<&str> = text.split_whitespace().collect();
    let shown = stream.revealed(now).min(words.len());
    div()
        .flex()
        .flex_wrap()
        .items_baseline()
        .gap(px(space::XS))
        .children(words[..shown].iter().enumerate().map(|(index, word)| {
            let travel = step(elapsed, TOKEN_EVERY * index as u32, TOKEN_TRAVEL);
            div()
                .relative()
                .left(px(TOKEN_SLIDE * (1.0 - travel)))
                .opacity(travel)
                .text_size(px(size))
                .text_color(color)
                .child(SharedString::from((*word).to_owned()))
        }))
        .into_any_element()
}

pub struct Overlay {
    pub panel: AgentPanel,
    motion: Motion,
    fading_note: Option<String>,
    note_stream: Stream,
    question_stream: Stream,
}

impl Default for Overlay {
    fn default() -> Self {
        Overlay {
            panel: AgentPanel::default(),
            motion: Motion::rest(0.0),
            fading_note: None,
            note_stream: Stream::default(),
            question_stream: Stream::default(),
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
        if !shown {
            self.note_stream.clear();
            self.question_stream.clear();
        } else {
            self.note_stream
                .follow(self.panel.note.clone().unwrap_or_default(), now);
            self.question_stream
                .follow(question_key(self.panel.question.as_ref()), now);
        }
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
        self.needs_frame_at(now, epoch_ms())
    }

    fn needs_frame_at(&self, now: Instant, wall_ms: u64) -> bool {
        if self.motion.running(now)
            || self.note_stream.running(now)
            || self.question_stream.running(now)
            || !self.question_pills_settled(now)
        {
            return true;
        }
        match self.panel.note_until {
            Some(until) => until.saturating_sub(wall_ms) <= NOTE_FADE_MS,
            None => false,
        }
    }

    fn question_pills_settled(&self, now: Instant) -> bool {
        let Some(question) = self.panel.question.as_ref() else {
            return true;
        };
        let pills = question.options.len().max(2) as u32;
        let landed = self.question_stream.last_word_at()
            + PILL_DELAY
            + PILL_STAGGER * (pills - 1)
            + PILL_TRAVEL;
        self.question_stream.elapsed(now) >= landed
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

fn question_key(question: Option<&AgentQuestion>) -> String {
    question
        .map(|question| format!("{}\u{0}{}", question.id, question.text))
        .unwrap_or_default()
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
            .opacity(overlay.note_opacity())
            .child(streamed_words(
                &text,
                &overlay.note_stream,
                now,
                p.text,
                crate::primitives::tokens::type_size::body(),
            ))
    });
    let question = overlay
        .panel
        .question
        .as_ref()
        .map(|question| question_card(c, question, &overlay.question_stream, now));
    if note.is_none() && question.is_none() {
        return None;
    }
    Some(
        c.p.control_panel("agent-overlay", radius::card())
            .debug_selector(|| "agent-overlay".into())
            .absolute()
            .left(px(left + CARD_SLIDE * (1.0 - opacity)))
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settled_agent_question_stops_requesting_frames() {
        let now = Instant::now();
        let mut overlay = Overlay::default();
        overlay.sync(
            AgentPanel {
                question: Some(AgentQuestion {
                    id: "ask-1".into(),
                    text: "Continue with this page?".into(),
                    options: vec!["Continue".into(), "Stop".into()],
                }),
                ..AgentPanel::default()
            },
            now,
        );
        assert!(overlay.needs_frame(now));
        assert!(!overlay.needs_frame(now + Duration::from_secs(2)));
    }

    #[test]
    fn note_fade_and_exit_request_frames_only_while_moving() {
        let now = Instant::now();
        let until = 9000;
        let mut overlay = Overlay::default();
        overlay.sync(
            AgentPanel {
                note: Some("Opening the page".into()),
                note_until: Some(until),
                question: None,
            },
            now,
        );
        assert!(!overlay.needs_frame_at(now + Duration::from_secs(1), until - 1000));
        assert!(overlay.needs_frame_at(now + Duration::from_secs(9), until - 200));
        overlay.sync(AgentPanel::default(), now + Duration::from_secs(9));
        assert!(overlay.needs_frame(now + Duration::from_secs(9)));
        assert!(!overlay.needs_frame(now + Duration::from_secs(10)));
    }
}

fn question_card(
    c: &Chrome,
    question: &AgentQuestion,
    stream: &Stream,
    now: Instant,
) -> AnyElement {
    let p = c.p;
    let options = if question.options.is_empty() {
        vec!["Yes".to_owned(), "No".to_owned()]
    } else {
        question.options.clone()
    };
    let elapsed = stream.elapsed(now);
    let landed = stream.last_word_at() + PILL_DELAY;
    let pills = options
        .into_iter()
        .enumerate()
        .map(|(index, option)| {
            let travel = step(elapsed, landed + PILL_STAGGER * index as u32, PILL_TRAVEL);
            let id = format!("agent-option:{option}");
            div()
                .relative()
                .left(px(PILL_SLIDE * (1.0 - travel)))
                .opacity(travel)
                .child(
                    PillButton::new(id, option.clone(), p)
                        .chip()
                        .on_click(c.emit.click(Msg::AgentAnswer(option))),
                )
        })
        .collect::<Vec<_>>();
    let buttons = div().flex().flex_wrap().gap(px(space::S)).children(pills);
    div()
        .id("agent-question")
        .debug_selector(|| "agent-question".into())
        .flex()
        .flex_col()
        .gap(px(space::S))
        .child(streamed_words(
            &question.text,
            stream,
            now,
            p.text,
            crate::primitives::tokens::type_size::body(),
        ))
        .child(buttons)
        .into_any_element()
}
