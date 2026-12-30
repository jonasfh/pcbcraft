//! Stories for coding agents in the Assistant pane: connecting one and answering it.
use super::super::*;
use super::assistant::settle;
#[cfg(not(target_arch = "wasm32"))]
use super::assistant::{acp_bin_fixture, copied_by};
use super::support::*;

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
