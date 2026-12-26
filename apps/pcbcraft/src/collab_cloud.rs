//! CollabCraft cloud and share workers for the desktop shell.
//!
//! # Dependencies
//! - craft_cloud_client::Client
//! - craft_share_backend::CollabCraft
//!
//! # Do not
//! - Log session tokens or device codes.

use craft_cloud_client::{Client, Error};
use craft_share_backend::CollabCraft;
use craft_ui::cloud::{Account, CloudBackend, Event, Fault, Job, Post};
use craft_ui::share::ShareBackend;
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
    if token.is_empty() {
        None
    } else {
        Some(token)
    }
}

#[expect(dead_code, reason = "wired when device sign-in stores a session in #139 follow-up")]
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
        Error::Refused { code, detail } if code == "conflict" || code == "precondition_failed" => {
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
    }
}

struct DesktopCloud {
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
                Err(event) => post.send(event),
            });
        if let Err(e) = started {
            spare.send(Event::Account(Err(Fault::Refused(format!(
                "no thread to run cloud work: {e}"
            )))));
        }
    }
}

fn run_job(config: &UserConfig, base: &str, job: Job) -> Result<Vec<Event>, Event> {
    let mut client = client_for(config, base);
    match job {
        Job::Account => account_job(config, base, &mut client),
        Job::SignOut => {
            clear_token(config);
            Ok(vec![Event::Account(Err(Fault::Unauthenticated))])
        }
        Job::LinkStart => {
            let start = client.link_start().map_err(fault)?;
            Ok(vec![Event::Browser {
                url: start.login_url,
                handle: Some(start.handle),
            }])
        }
        Job::LinkPoll(handle) => {
            let linked = client.link_poll(&handle).map_err(fault)?;
            Ok(vec![Event::Linked(Ok(linked))])
        }
        Job::List(path) => {
            let entries = client.list(&path).map_err(fault)?;
            Ok(vec![Event::Listed {
                path,
                entries: Ok(entries),
            }])
        }
        Job::SharedWithMe => {
            let entries = client.shared_with_me().map_err(fault)?;
            Ok(vec![Event::Shared(Ok(entries))])
        }
        Job::Read { entry, into } => {
            let bytes = client.read(&entry.id).map_err(fault)?;
            Ok(vec![Event::Read {
                entry,
                into,
                bytes: Ok(bytes),
            }])
        }
        Job::Write { uid, entry, bytes } => {
            let tag = entry.etag.as_deref();
            match client.write(&entry.id, &bytes, tag) {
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
        Job::Conversation(id) => {
            let conversation = client.conversation(&id).map_err(fault)?;
            Ok(vec![Event::Conversation(Ok(conversation))])
        }
    }
}

fn account_job(
    _config: &UserConfig,
    _base: &str,
    client: &mut Client,
) -> Result<Vec<Event>, Event> {
    match client.me() {
        Ok(me) => Ok(vec![Event::Account(Ok(account(me)))]),
        Err(err) => Err(Event::Account(Err(fault(err)))),
    }
}

/// Cloud and share backends when a service URL is configured.
pub fn backends(
    config: &UserConfig,
    base: &str,
) -> Option<(
    Box<dyn CloudBackend + Send + Sync>,
    CollabCraft,
    String,
)> {
    let host = service_host(base);
    let config = config.clone();
    let base_owned = base.to_owned();
    let cloud = DesktopCloud {
        base: base_owned.clone(),
        config: config.clone(),
    };
    let share = CollabCraft::from_fn(move || {
        Some(client_for(&config, &base_owned))
    })
    .for_app("PCBCraft");
    Some((Box::new(cloud), share, host))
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