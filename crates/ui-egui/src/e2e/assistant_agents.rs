//! Stories for coding agents in the Assistant pane: connecting one and answering it.
use super::super::*;
#[cfg(not(target_arch = "wasm32"))]
use super::assistant::{acp_bin_fixture, copied_by};
use super::assistant::{settle, with_calls};
use super::support::*;
use pcbcraft_assistant::{ChatBackend, Event, PromptPart};

/// The app with the Assistant pane open and exactly these agents found on the computer.
#[cfg(not(target_arch = "wasm32"))]
fn with_agents(
    ctx: &egui::Context,
    detection: pcbcraft_assistant::AcpDetection,
) -> Result<App, String> {
    let shared = pcbcraft_mcp::shared(pcbcraft_engine::Session::default());
    let mut app = App::create(shared, Preferences::default(), None, None);
    app.refresh();
    app.preferences.aside_lower_tab = 1;
    for _ in 0..2000 {
        settle(ctx, &mut app);
        if app.assistant.agent_detection.is_some() {
            // What this computer has installed differs: the story brings its own.
            app.assistant.agent_detection = Some(detection);
            settle(ctx, &mut app);
            return Ok(app);
        }
        std::thread::sleep(std::time::Duration::from_millis(25));
    }
    Err("the search for agents did not finish".into())
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn a_newcomer_connects_a_found_agent_with_one_press() -> Result<(), String> {
    let (agent, app_exe) = acp_bin_fixture("one-press")?;
    let ctx = egui::Context::default();
    let mut app = with_agents(
        &ctx,
        pcbcraft_assistant::AcpDetection {
            found: vec![pcbcraft_assistant::AcpFound {
                id: "example",
                name: "Example agent",
                argv: vec![agent.display().to_string()],
                version: None,
                login: pcbcraft_assistant::Login::Unknown,
            }],
            ..Default::default()
        },
    )?;
    app.assistant_set_app_exe_for_tests(app_exe.clone());
    assert_eq!(app.assistant.phase(), crate::assistant::Phase::Off);
    authoring::tests::tap(&ctx, &mut app, "Connect Example agent")?;
    for _ in 0..400 {
        settle(&ctx, &mut app);
        if app.assistant.phase() == crate::assistant::Phase::Ready {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(25));
    }
    assert_eq!(app.assistant.phase(), crate::assistant::Phase::Ready);
    assert_eq!(
        app.assistant.agent_prefs.backend,
        pcbcraft_assistant::AssistantBackend::Agent {
            id: "example".into()
        },
        "the next start connects the same agent"
    );
    if let Some(folder) = app_exe.parent() {
        let _ = std::fs::remove_dir_all(folder);
    }
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn a_newcomer_without_an_agent_copies_an_install_command_in_the_pane() -> Result<(), String> {
    const INSTALL: &str = "npm install -g example-agent";
    let ctx = egui::Context::default();
    let mut app = with_agents(
        &ctx,
        pcbcraft_assistant::AcpDetection {
            missing: vec![pcbcraft_assistant::AcpMissing {
                id: "example",
                name: "Example agent",
                install: INSTALL,
            }],
            ..Default::default()
        },
    )?;
    assert!(paints_text(&ctx, &mut app, INSTALL)?);
    assert!(copied_by(&ctx, &mut app, "Button Copy")?.contains(&INSTALL.to_string()));
    Ok(())
}

/// An agent that asks before running a command of its own, and keeps what it was answered.
struct AskingAgent {
    events: Vec<Event>,
    title: &'static str,
    heard: std::sync::Arc<std::sync::Mutex<Vec<String>>>,
}

impl AskingAgent {
    fn hear(&self, what: &str) {
        if let Ok(mut heard) = self.heard.lock() {
            heard.push(what.to_string());
        }
    }
}

impl ChatBackend for AskingAgent {
    fn poll(&mut self) -> Vec<Event> {
        std::mem::take(&mut self.events)
    }
    fn prompt(&mut self, _: &[PromptPart]) {
        let option = |id: &str, name: &str| pcbcraft_assistant::PermissionOption {
            id: id.into(),
            name: name.into(),
            kind: id.into(),
        };
        self.events.push(Event::Permission {
            key: 7,
            title: self.title.into(),
            options: vec![
                option("reject_once", "Reject"),
                option("allow_always", "Allow every time"),
                option("allow_once", "Allow this once"),
            ],
        });
    }
    fn cancel(&mut self) {
        self.hear("cancelled");
    }
    fn new_session(&mut self) {}
    fn answer_permission(&mut self, key: u64, option: Option<&str>) {
        self.hear(&format!("{key} {}", option.unwrap_or("none")));
    }
    fn authenticate(&mut self, _: &str) {}
    fn set_model(&mut self, _: &str) {}
    fn set_mode(&mut self, _: &str) {}
    fn shutdown(&mut self, _: bool) {}
}

/// Send a message to an agent that asks about `title`, press `answer` and return what it heard.
fn asked(title: &'static str, answer: Option<&str>) -> Result<(App, Vec<String>), String> {
    let heard = std::sync::Arc::default();
    let mut app = with_calls(vec![]);
    app.assistant_use(Box::new(AskingAgent {
        events: vec![Event::Ready {
            agent: "asking".into(),
            images: false,
        }],
        title,
        heard: std::sync::Arc::clone(&heard),
    }));
    let ctx = egui::Context::default();
    settle(&ctx, &mut app);
    app.assistant.input = "look around".into();
    authoring::tests::tap(&ctx, &mut app, "Send")?;
    settle(&ctx, &mut app);
    if let Some(answer) = answer {
        assert!(paints_text(&ctx, &mut app, title)?, "the card says what");
        assert_eq!(app.assistant.phase(), crate::assistant::Phase::Waiting);
        authoring::tests::tap(&ctx, &mut app, answer)?;
        settle(&ctx, &mut app);
    }
    assert_eq!(app.assistant.waiting(), 0);
    let heard = heard.lock().map_err(|e| e.to_string())?.clone();
    Ok((app, heard))
}

#[test]
fn a_newcomer_answers_what_the_agent_asks() -> Result<(), String> {
    const TITLE: &str = "ls notes";
    assert_eq!(asked(TITLE, Some("Allow this once"))?.1, ["7 allow_once"]);
    assert_eq!(asked(TITLE, Some("Reject"))?.1, ["7 reject_once"]);
    assert_eq!(asked(TITLE, Some("Stop"))?.1, ["cancelled"]);
    let (app, heard) = asked(TITLE, Some("Allow every time"))?;
    assert_eq!(heard, ["7 allow_always"]);
    assert!(
        app.preferences
            .assistant_always_allow
            .values()
            .flatten()
            .any(|key| key.contains(TITLE)),
        "the agent's action is not asked about again"
    );
    Ok(())
}

#[test]
fn a_newcomer_is_not_asked_twice_about_a_design_tool() -> Result<(), String> {
    let (_, heard) = asked("pcbcraft-app_batch", None)?;
    assert_eq!(heard, ["7 allow_once"], "the review card asks instead");
    Ok(())
}
