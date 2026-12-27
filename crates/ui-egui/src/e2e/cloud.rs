//! Stories for cloud open, share invites and read-only saves.

use super::super::{App, Preferences};
use super::support::{TallScope, frame, tap_named_holding, type_into};
use crate::cloud::{
    Account, CloudBackend, Event, Fault, Job, Post, load_shared, open_entry, save, start, status,
};
use craft_cloud::{Capability, Entry, EntryKind, Share, ShareTarget};
use craft_ui::share::{Answer, Replier, Request, ShareBackend};
use pcbcraft_io::save_bytes;
use std::sync::{Arc, Mutex};

fn sample_bytes() -> Result<Vec<u8>, String> {
    save_bytes(
        &pcbcraft_engine::Session::sample()
            .map_err(|e| e.to_string())?
            .project,
    )
}

/// The fake service: what was asked of it, and the grants the share side stored.
#[derive(Clone, Default)]
struct CloudLog(Arc<Mutex<Vec<Job>>>, Arc<Mutex<Vec<Share>>>);

impl CloudBackend for CloudLog {
    fn submit(&self, job: Job, post: Post) {
        let answer = match &job {
            Job::Account => Some(Event::Account(Ok(Account {
                display: "Owner".to_owned(),
                capabilities: vec![
                    Capability::Files,
                    Capability::Etags,
                    Capability::Sharing,
                    Capability::Contacts,
                    Capability::ShareNotify,
                ],
                provider_linked: true,
                git: None,
            }))),
            Job::List(_) => Some(Event::Listed {
                path: String::new(),
                entries: Ok(vec![entry("/mine/design.pcbcraft", true, None)]),
            }),
            // Nothing is shared until a grant is stored.
            Job::SharedWithMe => Some(Event::Shared(Ok(
                if self.1.lock().is_ok_and(|grants| !grants.is_empty()) {
                    vec![entry("/shared/design.pcbcraft", false, Some("Owner"))]
                } else {
                    Vec::new()
                },
            ))),
            Job::Read { entry, into } => Some(Event::Read {
                entry: entry.clone(),
                into: *into,
                bytes: sample_bytes().map_err(Fault::Refused),
            }),
            _ => None,
        };
        if let Ok(mut log) = self.0.lock() {
            log.push(job);
        }
        if let Some(event) = answer {
            post.send(event);
        }
    }
}

fn entry(path: &str, writable: bool, shared_by: Option<&str>) -> Entry {
    Entry {
        id: path.to_owned(),
        room: format!("room:{path}"),
        name: path.rsplit('/').next().unwrap_or(path).to_owned(),
        path: path.to_owned(),
        kind: EntryKind::File,
        size: Some(1024),
        modified: None,
        mime: Some("application/x-pcbcraft".into()),
        etag: Some("v1".to_owned()),
        writable,
        shared_by: shared_by.map(str::to_owned),
    }
}

#[derive(Clone, Default)]
struct ShareLog {
    seen: Arc<Mutex<Vec<Request>>>,
    access: Arc<Mutex<Vec<Share>>>,
}

impl ShareBackend for ShareLog {
    fn submit(&self, request: Request, reply: Replier) {
        if let Ok(mut seen) = self.seen.lock() {
            seen.push(request.clone());
        }
        match request {
            Request::Capabilities => reply.answer(Answer::Capabilities {
                capabilities: vec![
                    Capability::Sharing,
                    Capability::Contacts,
                    Capability::ShareNotify,
                ],
                linked: true,
            }),
            Request::Access { .. } => {
                let list = self
                    .access
                    .lock()
                    .map(|guard| guard.clone())
                    .unwrap_or_default();
                reply.answer(Answer::Access(list));
            }
            Request::Lookup { .. } => reply.answer(Answer::Lookup(vec![])),
            Request::Grant(grant) => {
                reply.answer(Answer::Granted {
                    shared: vec![],
                    failed: vec![],
                });
                if let Ok(mut list) = self.access.lock() {
                    for target in grant.targets {
                        let id = format!("share-{}", list.len() + 1);
                        list.push(Share {
                            id,
                            target: target.clone(),
                            display: None,
                            permission: grant.permission,
                            url: None,
                            note: grant.note.clone(),
                            created: None,
                        });
                    }
                }
            }
            _ => {}
        }
    }
}

fn app_with_cloud() -> Result<(App, egui::Context, ShareLog), String> {
    let _tall = TallScope::enter();
    let shared =
        pcbcraft_mcp::shared(pcbcraft_engine::Session::sample().map_err(|e| e.to_string())?);
    let mut app = App::create(
        shared,
        Preferences {
            setup_wizard_seen: true,
            ..Preferences::default()
        },
        None,
        None,
    );
    let share = ShareLog::default();
    app.cloud
        .connect(CloudLog(Arc::default(), share.access.clone()));
    app.share.connect(share.clone());
    start(&mut app);
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    crate::fonts::install(&ctx);
    Ok((app, ctx, share))
}

fn pumped(app: &mut App, ctx: &egui::Context) {
    frame(ctx, app, vec![], egui::Modifiers::NONE);
}

fn share_recipient_field() -> &'static str {
    "textinput:Share with"
}

#[test]
fn a_newcomer_shares_a_design_and_the_other_person_finds_it() -> Result<(), String> {
    let (mut app, ctx, share) = app_with_cloud()?;
    let mine = entry("/mine/design.pcbcraft", true, None);
    open_entry(&mut app, mine, None);
    for _ in 0..4 {
        pumped(&mut app, &ctx);
    }
    crate::authoring::tests::tap(&ctx, &mut app, "File")?;
    crate::authoring::tests::tap(&ctx, &mut app, "Share…")?;
    for _ in 0..4 {
        pumped(&mut app, &ctx);
    }
    type_into(
        &ctx,
        &mut app,
        share_recipient_field(),
        "friend@example.com",
    )?;
    for _ in 0..3 {
        pumped(&mut app, &ctx);
    }
    tap_named_holding(&ctx, &mut app, "Button Share", egui::Modifiers::NONE)?;
    for _ in 0..4 {
        pumped(&mut app, &ctx);
    }
    let requests = share
        .seen
        .lock()
        .map_err(|_| "share log unavailable".to_string())?;
    let granted = requests.iter().any(|request| {
        matches!(
            request,
            Request::Grant(grant) if grant.targets.iter().any(|target| matches!(target, ShareTarget::Email(addr) if addr.contains("friend")))
        )
    });
    if !granted {
        return Err("sharing should send a Grant request for the recipient".into());
    }
    drop(requests);
    load_shared(&mut app);
    pumped(&mut app, &ctx);
    let report = status(&app);
    let shared = report["shared"].as_array().ok_or("shared list missing")?;
    if shared.is_empty() {
        return Err("the invited person should see the design under Shared with me".into());
    }
    let name = shared[0]["name"]
        .as_str()
        .ok_or("shared entry has no name")?;
    if !name.contains("design") {
        return Err(format!("expected a shared design row, got {name}"));
    }
    app.show_files(crate::files_home::Page::Open);
    app.cloud_browse = true;
    for _ in 0..6 {
        pumped(&mut app, &ctx);
    }
    crate::authoring::tests::tap(&ctx, &mut app, "design.pcbcraft")?;
    Ok(())
}

#[test]
fn a_read_only_shared_design_saves_as_a_copy() -> Result<(), String> {
    let (mut app, ctx, _share) = app_with_cloud()?;
    let theirs = entry("/shared/team.pcbcraft", false, Some("Owner"));
    open_entry(&mut app, theirs, None);
    pumped(&mut app, &ctx);
    if craft_ui::cloud::has_target(&app) {
        return Err("Save should not target a read-only share".into());
    }
    let refused = save(&mut app);
    if refused.is_ok() {
        return Err("a read-only shared design must not save in place".into());
    }
    let message = match refused {
        Err(message) => message,
        Ok(_) => return Err("a read-only shared design must not save in place".into()),
    };
    if !message.contains("reading only") {
        return Err(format!("the refusal should name save as a copy: {message}"));
    }
    app.save_or_ask();
    if !app.cloud_save_window {
        return Err(format!(
            "Save on a read-only share should ask where to keep a copy: {}",
            app.message
        ));
    }
    app.tool_call("new_design", serde_json::json!({}));
    if craft_ui::cloud::origin(&app).is_some() {
        return Err("a new design must not keep the old cloud entry".into());
    }
    Ok(())
}

#[test]
fn without_a_service_url_no_share_control_appears() -> Result<(), String> {
    let _tall = TallScope::enter();
    let shared = pcbcraft_mcp::shared(pcbcraft_engine::Session::default());
    let mut app = App::create(shared, Preferences::default(), None, None);
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    crate::fonts::install(&ctx);
    if status(&app)["available"].as_bool() == Some(true) {
        return Err("cloud should stay unavailable until a backend is wired".into());
    }
    if app.share.available() {
        return Err("File > Share is drawn only when sharing is available".into());
    }
    crate::authoring::tests::tap(&ctx, &mut app, "File")?;
    if crate::authoring::tests::tap(&ctx, &mut app, "Share…").is_ok() {
        return Err("the File menu should not list Share without a cloud service".into());
    }
    Ok(())
}
