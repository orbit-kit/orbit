use std::collections::HashMap;
use std::sync::LazyLock;

use futures::channel::oneshot;
use parking_lot::Mutex;

use ardia_ui::host_data::{AgentPanel, AgentQuestion};

pub const NOTE_TTL_MS: u64 = 9000;
pub const NOTE_MAX_CHARS: usize = 240;

struct Note {
    text: String,
    until: u64,
}

struct Question {
    id: String,
    text: String,
    options: Vec<String>,
}

#[derive(Default)]
struct Inner {
    notes: HashMap<String, Note>,
    questions: HashMap<String, Question>,
    waiters: HashMap<String, oneshot::Sender<String>>,
    next: u64,
}

static DESK: LazyLock<Mutex<Inner>> = LazyLock::new(Mutex::default);

pub fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|since| since.as_millis() as u64)
        .unwrap_or_default()
}

pub fn note(window: &str, text: &str) {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return;
    }
    let text: String = trimmed.chars().take(NOTE_MAX_CHARS).collect();
    DESK.lock().notes.insert(
        window.to_owned(),
        Note {
            text,
            until: now_ms() + NOTE_TTL_MS,
        },
    );
}

pub fn ask(window: &str, text: &str, options: Vec<String>) -> (String, oneshot::Receiver<String>) {
    let (sender, receiver) = oneshot::channel();
    let mut desk = DESK.lock();
    desk.next += 1;
    let id = format!("ask-{}", desk.next);
    desk.questions.insert(
        window.to_owned(),
        Question {
            id: id.clone(),
            text: text.to_owned(),
            options,
        },
    );
    desk.waiters.insert(id.clone(), sender);
    (id, receiver)
}

pub fn answer(window: &str, answer: &str) -> bool {
    let mut desk = DESK.lock();
    let Some(question) = desk.questions.remove(window) else {
        return false;
    };
    if let Some(waiter) = desk.waiters.remove(&question.id) {
        let _ = waiter.send(answer.to_owned());
    }
    true
}

pub fn clear(window: &str) {
    let mut desk = DESK.lock();
    if let Some(question) = desk.questions.remove(window) {
        desk.waiters.remove(&question.id);
    }
}

pub fn panel(window: &str) -> AgentPanel {
    let now = now_ms();
    let mut desk = DESK.lock();
    let (note, until) = match desk.notes.get(window) {
        Some(entry) if entry.until > now => (Some(entry.text.clone()), Some(entry.until)),
        Some(_) => {
            desk.notes.remove(window);
            (None, None)
        }
        None => (None, None),
    };
    let question = desk.questions.get(window).map(|entry| AgentQuestion {
        id: entry.id.clone(),
        text: entry.text.clone(),
        options: entry.options.clone(),
    });
    AgentPanel {
        note,
        note_until: until,
        question,
    }
}
