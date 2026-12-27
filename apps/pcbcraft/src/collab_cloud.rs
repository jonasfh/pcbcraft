//! CollabCraft cloud and share workers for the desktop shell.
//!
//! # Dependencies
//! - Cargo.toml (`craft-cloud-client`, `collabcraft-share`, `craft-ui` workspace pins)
//!
//! # Do not
//! - Log session tokens or device codes.

use collabcraft_share::CollabCraft;
use craft_cloud_client::{Client, Error};
use craft_ui::cloud::{Account, CloudBackend, Event, Fault, GitView, Job, Post};
use pcbcraft_engine::user_config::UserConfig;

const TOKEN_FILE: &str = "collabcraft_session";

/// Service base URL from the process environment, if any.
pub fn service_url_from_env() -> Option<String> {
    for key in ["COLLABCRAFT_URL", "PCBCRAFT_CLOUD_URL", "CRAFT_CLOUD_URL"] {
        if let Ok(value) = std::env::var(key) {
            let trimmed = value.trim().to_owned();
            if !trimmed.is_empty() {
                return Some(trimmed);
            }
        }
    }
    None
}

/// Host label for the account menu from a service URL.
pub fn service_host(url: &str) -> String {
    url.trim_start_matches("https://")
        .trim_start_matches("http://")
        .split('/')
        .next()
        .unwrap_or(url)
        .to_owned()
}

fn read_token(config: &UserConfig) -> Option<String> {
    let path = config.file(TOKEN_FILE).ok()?;
    let text = std::fs::read_to_string(path).ok()?;
    let token = text.trim().to_owned();
    if token.is_empty() { None } else { Some(token) }
}

#[expect(
    dead_code,
    reason = "wired when device sign-in stores a session in #139 follow-up"
)]
fn write_token(config: &UserConfig, token: &str) -> Result<(), String> {
    let path = config.file(TOKEN_FILE)?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    std::fs::write(path, token).map_err(|e| e.to_string())
}

fn clear_token(config: &UserConfig) {
    if let Ok(path) = config.file(TOKEN_FILE) {
        let _ = std::fs::remove_file(path);
    }
}

fn client_for(config: &UserConfig, base: &str) -> Client {
    let mut client = Client::new(base);
    if let Some(token) = read_token(config) {
        client = client.with_token(token);
    }
    client
}

fn fault(err: Error) -> Fault {
    match err {
        Error::Unauthenticated => Fault::Unauthenticated,
        Error::NotLinked => Fault::NotLinked,
        Error::Refused { code, detail: _ }
            if code == "conflict" || code == "precondition_failed" =>
        {
            Fault::Conflict
        }
        Error::Unreachable(detail) => Fault::Unreachable(detail),
        Error::Refused { detail, .. } => Fault::Refused(detail),
        Error::Malformed(detail) => Fault::Refused(detail),
        Error::Unsendable(detail) => Fault::Refused(detail),
    }
}

fn account(me: craft_cloud_client::Me) -> Account {
    Account {
        display: me.display,
        capabilities: me.capabilities,
        provider_linked: me.provider_linked,
        git: me.git.map(|git| GitView {
            branch: git.branch,
            remote: git.remote,
        }),
    }
}

pub struct DesktopCloud {
    base: String,
    config: UserConfig,
}

impl CloudBackend for DesktopCloud {
    fn submit(&self, job: Job, post: Post) {
        let base = self.base.clone();
        let config = self.config.clone();
        let spare = post.dup();
        let started = std::thread::Builder::new()
            .name("pcbcraft-cloud".to_owned())
            .spawn(move || match run_job(&config, &base, job) {
                Ok(events) => {
                    for event in events {
                        post.send(event);
                    }
                }
                Err(event) => post.send(*event),
            });
        if let Err(e) = started {
            spare.send(Event::Account(Err(Fault::Refused(format!(
                "no thread to run cloud work: {e}"
            )))));
        }
    }
}

fn run_job(config: &UserConfig, base: &str, job: Job) -> Result<Vec<Event>, Box<Event>> {
    let mut client = client_for(config, base);
    match job {
        Job::Account => account_job(&mut client),
        Job::SignOut => {
            clear_token(config);
            Ok(vec![Event::Account(Err(Fault::Unauthenticated))])
        }
        Job::LinkStart => match client.link_start() {
            Ok(start) => Ok(vec![Event::Browser {
                url: start.login_url,
                handle: Some(start.handle),
            }]),
            Err(err) => Err(Box::new(Event::Account(Err(fault(err))))),
        },
        Job::LinkPoll(handle) => match client.link_poll(&handle) {
            Ok(linked) => Ok(vec![Event::Linked(Ok(linked))]),
            Err(err) => Err(Box::new(Event::Linked(Err(fault(err))))),
        },
        Job::List(path) => match client.list(&path) {
            Ok(entries) => Ok(vec![Event::Listed {
                path,
                entries: Ok(entries),
            }]),
            Err(err) => Err(Box::new(Event::Listed {
                path,
                entries: Err(fault(err)),
            })),
        },
        Job::SharedWithMe => match client.shared_with_me() {
            Ok(entries) => Ok(vec![Event::Shared(Ok(entries))]),
            Err(err) => Err(Box::new(Event::Shared(Err(fault(err))))),
        },
        Job::Read { entry, into } => match client.read(&entry.id) {
            Ok(bytes) => Ok(vec![Event::Read {
                entry,
                into,
                bytes: Ok(bytes),
            }]),
            Err(err) => Err(Box::new(Event::Read {
                entry,
                into,
                bytes: Err(fault(err)),
            })),
        },
        Job::Write { uid, entry, bytes } => {
            match client.write(&entry.id, &bytes, entry.etag.as_deref()) {
                Ok(stored) => Ok(vec![Event::Saved {
                    uid,
                    entry: Ok(stored),
                }]),
                Err(err) => Ok(vec![Event::Saved {
                    uid,
                    entry: Err(fault(err)),
                }]),
            }
        }
        Job::Create {
            uid,
            folder,
            name,
            bytes,
        } => match client.create(&folder, &name, &bytes) {
            Ok(stored) => Ok(vec![Event::Saved {
                uid,
                entry: Ok(stored),
            }]),
            Err(err) => Ok(vec![Event::Saved {
                uid,
                entry: Err(fault(err)),
            }]),
        },
        Job::Conversation(id) => match client.conversation(&id) {
            Ok(conversation) => Ok(vec![Event::Conversation(Ok(conversation))]),
            Err(err) => Err(Box::new(Event::Conversation(Err(fault(err))))),
        },
    }
}

fn account_job(client: &mut Client) -> Result<Vec<Event>, Box<Event>> {
    match client.me() {
        Ok(me) => Ok(vec![Event::Account(Ok(account(me)))]),
        Err(err) => Err(Box::new(Event::Account(Err(fault(err))))),
    }
}

/// Cloud and share backends when a service URL is configured.
pub fn backends(config: &UserConfig, base: &str) -> Option<(DesktopCloud, CollabCraft, String)> {
    let host = service_host(base);
    let config = config.clone();
    let base_owned = base.to_owned();
    let cloud = DesktopCloud {
        base: base_owned.clone(),
        config: config.clone(),
    };
    let share =
        CollabCraft::from_fn(move || Some(client_for(&config, &base_owned))).for_app("PCBCraft");
    Some((cloud, share, host))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn service_host_reads_the_hostname() {
        assert_eq!(
            service_host("https://cloud.example.com/api"),
            "cloud.example.com"
        );
    }
}
