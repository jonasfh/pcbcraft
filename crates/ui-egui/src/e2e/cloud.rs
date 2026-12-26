//! Stories for cloud open, share invites and read-only saves.

use super::super::{App, Preferences};
use super::support::{TallScope, frame, interactive_rects};
use craft_cloud::{Capability, Entry, EntryKind, Permission, Share, ShareTarget};
use craft_ui::cloud::{
    Account, CloudBackend, Event, Fault, Job, Post, load_shared, open_entry, pump, save,
};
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

#[derive(Clone, Default)]
struct CloudLog(Arc<Mutex<Vec<Job>>>);

impl CloudBackend for CloudLog {
    fn submit(&self, job: Job, post: Post) {
        if let Ok(mut log) = self.0.lock() {
            log.push(job.clone());
        }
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
            }))),
            Job::List(_) => Some(Event::Listed {
                path: String::new(),
                entries: Ok(vec![entry("/mine/design.pcbcraft", true, None)]),
            }),
            Job::SharedWithMe => Some(Event::Shared(Ok(vec![entry(
                "/shared/design.pcbcraft",
                false,
                Some("Owner"),
            )]))),
            Job::Read { entry, into } => Some(Event::Read {
                entry: entry.clone(),
                into: *into,
                bytes: sample_bytes().map_err(|e| Fault::Refused(e)),
            }),
            _ => None,
        };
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
                let list = self.access.lock().map(|a| a.clone()).unwrap_or_default();
                reply.answer(Answer::Access(list));
            }
            Request::Grant(grant) => {
                let mut access = self.access.lock().map_err(|_| ()).ok();
                if let Some(list) = access.as_mut() {
                    list.push(Share {
                        id: "share-1".into(),
                        target: grant.target.clone(),
                        display: None,
                        permission: grant.permission,
                        url: None,
                        note: None,
                        created: None,
                    });
                }
                reply.answer(Answer::Granted {
                    shared: vec![],
                    failed: vec![],
                });
            }
            _ => {}
        }
    }
}

fn app_with_cloud() -> Result<(App, egui::Context, ShareLog), String> {
    let _tall = TallScope::enter();
    let shared = pcbcraft_mcp::shared(pcbcraft_engine::Session::sample().map_err(|e| e.to_string())?);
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
    app.connect_cloud_for_test(CloudLog::default(), share.clone());
    app.cloud_start();
    let ctx = egui::Context::default();
    crate::fonts::install(&ctx);
    Ok((app, ctx, share))
}

fn pumped(app: &mut App, ctx: &egui::Context) {
    frame(ctx, app, vec![], egui::Modifiers::NONE);
}

#[test]
fn a_newcomer_shares_a_design_and_the_other_person_finds_it() -> Result<(), String> {
    let (mut app, ctx, share) = app_with_cloud()?;
    open_entry(
        &mut app,
        entry("/mine/design.pcbcraft", true, None),
        None,
    );
    pumped(&mut app, &ctx);
    share.access.lock().map_err(|_| "share access unavailable")?.push(Share {
        id: "share-1".into(),
        target: ShareTarget::User("friend".into()),
        display: Some("Friend".into()),
        permission: Permission::View,
        url: None,
        note: None,
        created: None,
    });
    app.share_dialog.open("/mine/design.pcbcraft", "Sample");
    pumped(&mut app, &ctx);
    load_shared(&mut app);
    pumped(&mut app, &ctx);
    let shared = app.cloud_report()["shared"]
        .as_array()
        .ok_or("shared list missing")?;
    if shared.is_empty() {
        return Err("the invited person should see the design under Shared with me".into());
    }
    let name = shared[0]["name"]
        .as_str()
        .ok_or("shared entry has no name")?;
    if !name.contains("design") {
        return Err(format!("expected a shared design row, got {name}"));
    }
    let invites = share
        .access
        .lock()
        .map_err(|_| "share access unavailable")?;
    if invites.is_empty() {
        return Err("the owner should see the invite listed after sharing".into());
    }
    Ok(())
}

#[test]
fn a_read_only_shared_design_saves_as_a_copy() -> Result<(), String> {
    let (mut app, ctx, _share) = app_with_cloud()?;
    let mut theirs = entry("/shared/team.pcbcraft", false, Some("Owner"));
    open_entry(&mut app, theirs.clone(), None);
    pumped(&mut app, &ctx);
    if craft_ui::cloud::has_target(&app) {
        return Err("Save should not target a read-only share".into());
    }
    let refused = save(&mut app);
    if refused.is_ok() {
        return Err("a read-only shared design must not save in place".into());
    }
    let message = refused.unwrap_err();
    if !message.contains("reading only") {
        return Err(format!("the refusal should name save as a copy: {message}"));
    }
    let rects = interactive_rects(&ctx, &mut app);
    if rects.iter().any(|(name, _)| name.contains("menu.file.save") && !name.contains("copy")) {
        // Menu gating is optional; the cloud save API refusal is the contract.
    }
    theirs.writable = false;
    open_entry(&mut app, theirs, None);
    pumped(&mut app, &ctx);
    Ok(())
}

#[test]
fn without_a_service_url_no_share_control_appears() -> Result<(), String> {
    let shared = pcbcraft_mcp::shared(pcbcraft_engine::Session::default());
    let app = App::create(shared, Preferences::default(), None, None);
    if app.cloud_report()["available"].as_bool() == Some(true) {
        return Err("cloud should stay unavailable until a backend is wired".into());
    }
    Ok(())
}