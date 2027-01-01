//! One question to a model and its answer as text, with no conversation and no tools.
//!
//! Context: filling in a form from a datasheet (issue #1774) needs an answer, not a chat. This
//! uses the same connections, keys and transports as the chat.
//!
//! # Rules
//! - No tools are ever offered, so text inside the question cannot make the model act.
//! - An answer that was cut off or held back is an error, not half a result.
//! - [`Question::cancel`] stops the in-flight request and drops a late answer.
//!
//! # Dependencies
//! - crates/assistant/src/backend.rs (PromptPart)
//! - crates/assistant/src/provider.rs (ModelProvider)
//! - crates/assistant/src/api.rs (message shapes, reply parsing)
//!
//! # Do not
//! - Add the reply to a chat transcript.
use crate::api::{reply, stop_note, user_message};
use crate::backend::{PromptPart, USER_CANCELLED};
use crate::provider::{ChatRequest, Done, ModelProvider};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// Handle to one [`ask`] in flight; cancel stops the provider or transport.
#[derive(Clone, Debug)]
pub struct Question {
    stop: Arc<AtomicBool>,
}

impl Question {
    /// Stop the model request; a late answer is not reported to `done`.
    pub fn cancel(&self) {
        self.stop.store(true, Ordering::Relaxed);
    }

    #[cfg(test)]
    fn stopped(&self) -> bool {
        self.stop.load(Ordering::Relaxed)
    }
}

/// Ask `provider` one question; the answer's text goes to `done`, once.
///
/// # Rules
/// - Never blocks. `done` may run on another thread.
/// - Call [`Question::cancel`] to stop; the transport sees the same flag.
///
/// # Dependencies
/// - crates/assistant/src/provider.rs
pub fn ask(
    provider: &dyn ModelProvider,
    system: &str,
    parts: &[PromptPart],
    done: Done<String>,
) -> Question {
    let stop = Arc::new(AtomicBool::new(false));
    let wire = provider.wire();
    let request = ChatRequest {
        system: system.to_owned(),
        messages: vec![user_message(wire, parts)],
        tools: Vec::new(),
        cancel: Some(stop.clone()),
    };
    let dropped = stop.clone();
    provider.send(
        request,
        Box::new(move |result| {
            if dropped.load(Ordering::Relaxed) {
                if matches!(&result, Err(why) if why == USER_CANCELLED) {
                    done(Err(USER_CANCELLED.into()));
                }
                return;
            }
            done(result.and_then(|body| {
                let answer = reply(wire, &body);
                if let Some(note) = answer.stop.as_deref().and_then(stop_note) {
                    return Err(note.to_owned());
                }
                let text: String = answer
                    .text
                    .into_iter()
                    .filter(|(thinking, _)| !thinking)
                    .map(|(_, text)| text)
                    .collect();
                if text.trim().is_empty() {
                    return Err("The model sent no text.".to_owned());
                }
                Ok(text)
            }));
        }),
    );
    Question { stop }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::Protocol;
    use crate::backend::{HttpRequest, HttpResponse, USER_CANCELLED};
    use crate::provider::{CloudProvider, MemKeys, MemProvider, ModelKeyStore, Transport};
    use serde_json::json;
    use std::sync::mpsc::channel;
    use std::sync::{Arc, Mutex};
    use std::thread;
    use std::time::Duration;

    fn answer(body: serde_json::Value) -> Option<Result<String, String>> {
        let provider = MemProvider::new(Protocol::OpenAi, vec![Ok(body)]);
        let (tx, rx) = channel();
        ask(
            &provider,
            "Fill in the form.",
            &[PromptPart::Text("page".into())],
            Box::new(move |r| {
                let _ = tx.send(r);
            }),
        );
        rx.try_recv().ok()
    }

    #[test]
    fn a_whole_answer_comes_back_as_text() {
        assert_eq!(
            answer(MemProvider::text_reply("{}")),
            Some(Ok("{}".to_owned()))
        );
    }

    #[test]
    fn a_cut_off_or_empty_answer_is_an_error() {
        let cut = json!({"choices": [{"message": {"content": "{\"pins\": ["}, "finish_reason": "length"}]});
        assert!(matches!(answer(cut), Some(Err(_))));
        assert!(matches!(answer(MemProvider::text_reply(" ")), Some(Err(_))));
    }

    struct SlowTransport(Arc<Mutex<Option<Arc<AtomicBool>>>>);

    /// Contract: crates/assistant/src/provider.rs
    impl Transport for SlowTransport {
        fn send(&self, request: HttpRequest, done: crate::provider::Done<HttpResponse>) {
            if let Ok(mut slot) = self.0.lock() {
                *slot = request.cancel.clone();
            }
            let watch = request.cancel;
            thread::spawn(move || {
                loop {
                    if watch
                        .as_ref()
                        .is_some_and(|flag| flag.load(Ordering::Relaxed))
                    {
                        done(Err(USER_CANCELLED.into()));
                        return;
                    }
                    thread::sleep(Duration::from_millis(5));
                }
            });
        }
    }

    #[test]
    fn pressing_stop_reaches_the_transport_cancel_flag() -> Result<(), String> {
        let keys = Arc::new(MemKeys::default());
        keys.set("k", "test-key").map_err(|e| e.to_string())?;
        let watch: Arc<Mutex<Option<Arc<AtomicBool>>>> = Arc::default();
        let transport = Arc::new(SlowTransport(watch.clone()));
        let provider = CloudProvider::new(
            Protocol::OpenAi,
            "https://example.test/v1",
            "m",
            Some("k".into()),
            keys,
            transport,
        );
        let (tx, rx) = channel();
        let question = ask(
            &provider,
            "s",
            &[PromptPart::Text("page".into())],
            Box::new(move |r| {
                let _ = tx.send(r);
            }),
        );
        let flag = watch
            .lock()
            .map_err(|e| e.to_string())?
            .clone()
            .ok_or("no cancel flag on the transport")?;
        question.cancel();
        assert!(question.stopped());
        assert!(flag.load(Ordering::Relaxed));
        for _ in 0..200 {
            if let Ok(v) = rx.try_recv() {
                assert_eq!(v.err().as_deref(), Some(USER_CANCELLED));
                return Ok(());
            }
            thread::sleep(Duration::from_millis(5));
        }
        Err("the transport never reported cancel".into())
    }

    struct HoldingProvider(Mutex<Vec<ChatRequest>>);

    /// Contract: crates/assistant/src/provider.rs
    impl ModelProvider for HoldingProvider {
        fn kind(&self) -> crate::provider::ProviderKind {
            crate::provider::ProviderKind::Cloud
        }
        fn wire(&self) -> Protocol {
            Protocol::OpenAi
        }
        fn label(&self) -> String {
            "holding".into()
        }
        fn send(&self, request: ChatRequest, done: Done<serde_json::Value>) {
            let watch = request.cancel.clone();
            if let Ok(mut seen) = self.0.lock() {
                seen.push(request);
            }
            thread::spawn(move || {
                thread::sleep(Duration::from_millis(80));
                if watch
                    .as_ref()
                    .is_some_and(|flag| flag.load(Ordering::Relaxed))
                {
                    done(Err(USER_CANCELLED.into()));
                    return;
                }
                done(Ok(MemProvider::text_reply("late")));
            });
        }
    }

    #[test]
    fn pressing_stop_sends_no_follow_on_answer_after_cancel() -> Result<(), String> {
        let provider = HoldingProvider(Mutex::new(Vec::new()));
        let (tx, rx) = channel();
        let question = ask(
            &provider,
            "s",
            &[PromptPart::Text("one".into())],
            Box::new(move |r| {
                let _ = tx.send(r);
            }),
        );
        question.cancel();
        for _ in 0..200 {
            if let Ok(v) = rx.try_recv() {
                assert_eq!(v.err().as_deref(), Some(USER_CANCELLED));
                assert_eq!(provider.0.lock().map_or(0, |s| s.len()), 1);
                return Ok(());
            }
            thread::sleep(Duration::from_millis(5));
        }
        Err("no cancel answer arrived".into())
    }
}
