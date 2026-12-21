use std::time::Duration;

use serde_json::{Value, json};

use super::kit::{NORMAL, bad, failed, later, window_or_focused};
use super::schema::{empty, id, ids, obj, text};
use super::table::{Done, SocketMethod, method};
use crate::coordinator::AppCoordinator;
use crate::ipc::ControlError;

const ASK_BUDGET: Duration = Duration::from_secs(110);
const ANSWER_WITHIN: Duration = Duration::from_secs(100);

pub const METHODS: &[SocketMethod] = &[
    method! {
        "agent.note", false, Now(note), "{ noted }",
        "Shows what the agent is doing right now in the window's top-right overlay; the note fades out on its own",
        obj(json!({ "text": text("What the agent is doing now"), "window": id("The window to show it in") }), &["text"])
    },
    method! {
        "agent.ask", false, Later(ask) wait Some(ASK_BUDGET), "{ questionId, answer }",
        "Orbit asks the person a question in the window's top-right overlay, rings a small sound, and waits for the answer",
        obj(json!({ "question": text("The question to ask"), "options": ids("Buttons to offer the person", 4), "window": id("The window to ask in") }), &["question"])
    },
    method! {
        "agent.status", false, Now(status), "{ note, question }",
        "What the agent last said in a window, and any question it is still waiting on",
        empty()
    },
];

fn window_for(
    c: &AppCoordinator,
    params: &Value,
) -> Result<std::sync::Arc<ardia_state::windows::BrowserWindow>, ControlError> {
    window_or_focused(&c.store().snapshot(), params.get("window"), NORMAL)
}

fn note(c: &AppCoordinator, _: u64, params: &Value) -> Result<Value, ControlError> {
    let said = params
        .get("text")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .ok_or_else(|| bad("agent.note needs text."))?;
    let window = window_for(c, params)?;
    crate::agent_desk::note(window.id.as_str(), said);
    ardia_telemetry::counts::count("agent_note_shown");
    c.signal.emit(ardia_ui::host_data::HostTopics::AGENT);
    Ok(json!({ "noted": said }))
}

fn status(c: &AppCoordinator, _: u64, params: &Value) -> Result<Value, ControlError> {
    let window = window_for(c, params)?;
    let panel = crate::agent_desk::panel(window.id.as_str());
    Ok(json!({
        "note": panel.note,
        "question": panel.question.map(|question| json!({
            "id": question.id,
            "text": question.text,
            "options": question.options,
        })),
    }))
}

fn ask(c: &AppCoordinator, _: u64, params: Value, done: Done) {
    let Some(question) = params
        .get("question")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(str::to_owned)
    else {
        return done(Err(bad("agent.ask needs a question.")));
    };
    let window = match window_for(c, &params) {
        Ok(window) => window,
        Err(problem) => return done(Err(problem)),
    };
    let options: Vec<String> = params
        .get("options")
        .and_then(Value::as_array)
        .map(|list| {
            list.iter()
                .filter_map(|value| value.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default();
    let (id, answers) = crate::agent_desk::ask(window.id.as_str(), &question, options);
    ardia_telemetry::counts::count("agent_question_asked");
    crate::agent_beep::ring();
    c.signal.emit(ardia_ui::host_data::HostTopics::AGENT);
    let window_id = window.id.as_str().to_owned();
    later(c, done, async move {
        let deadline = crate::counted::sleep_under("agent question wait", ANSWER_WITHIN);
        let answer = match futures::future::select(answers, deadline).await {
            futures::future::Either::Left((answer, _)) => answer.ok(),
            futures::future::Either::Right(_) => None,
        };
        crate::agent_desk::clear(&window_id);
        match answer {
            Some(answer) => Ok(json!({ "questionId": id, "answer": answer })),
            None => Err(failed(
                "The person didn't answer the agent's question in time.",
            )),
        }
    });
}
