//! Late-join resync: commands that replay relay ops, and the peer snapshot functions.
//!
//! # Rules
//! - Replay refuses when the stored `collab_seq` falls before the relay log window.
//! - Peer snapshots replace the session project, revision and next id together.
//! - `collab_seq` is recorded only while `in_room` is true.
//! - A peer snapshot replaces the whole project and its undo history, so it is a function for the
//!   room transport (#142) and never a command a client can name.
//! - A replay applies every op or none; a failure keeps the project and its undo history.
//! - `room.cloud_bytes` is the serialize path that keeps `collab_seq` for cloud saves in a room.
//!
//! # Dependencies
//! - crates/engine/src/collab/apply.rs
//! - crates/engine/src/collab/mod.rs
//! - crates/engine/src/lib.rs (`Session`)

use super::{
    CollabSnapshot, OrderedRoomApply, ResyncStrategy, RoomOp, apply_room_command, resync_strategy,
};
use crate::{CommandSpec, Error, Session};
use serde::Deserialize;
use serde_json::{Value, json};

const MAX_REPLAY_OPS: usize = 2048;

/// True when `id` is a late-join or room metadata command handled here.
pub fn handles(command: &str) -> bool {
    matches!(
        command,
        "room.collab_seq" | "room.cloud_bytes" | "room.late_join_replay"
    )
}

pub(super) fn commands() -> Vec<CommandSpec> {
    let op_item = json!({
        "type":"object",
        "properties":{
            "seq":{"type":"integer","minimum":1},
            "command":{"type":"string","minLength":1,"maxLength":128},
            "params":{"type":"object"},
            "local":{"type":["integer","null"]}
        },
        "required":["seq","command","params"],
        "additionalProperties":false
    });
    vec![
        CommandSpec {
            id: "room.collab_seq",
            description: "Record the relay sequence number this cloud save reflects, or clear it when leaving a room",
            input_schema: crate::schema(
                json!({
                    "seq":{"type":"integer","minimum":0},
                    "in_room":{"type":"boolean"}
                }),
                &["in_room"],
            ),
        },
        CommandSpec {
            id: "room.cloud_bytes",
            description: "Serialize the project for cloud storage, keeping collab_seq only while a relay sequence is recorded for the room",
            input_schema: crate::schema(json!({}), &[]),
        },
        CommandSpec {
            id: "room.late_join_replay",
            description: "Catch a late joiner up by replaying relay ops after the stored collab_seq when the log still reaches back",
            input_schema: crate::schema(
                json!({
                    "log_start_seq":{"type":"integer","minimum":1},
                    "ops":{"type":"array","maxItems":MAX_REPLAY_OPS,"items":op_item}
                }),
                &["log_start_seq", "ops"],
            ),
        },
    ]
}

/// Run a room join or metadata command against the live session.
pub fn run(session: &mut Session, command: &str, params: &Value) -> Result<Value, Error> {
    match command {
        "room.collab_seq" => run_collab_seq(session, params),
        "room.cloud_bytes" => run_cloud_bytes(session),
        "room.late_join_replay" => run_late_join_replay(session, params),
        _ => Err(Error::Invalid(format!("unknown room command: {command}"))),
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CollabSeqParams {
    #[serde(default)]
    seq: u64,
    in_room: bool,
}

fn run_collab_seq(session: &mut Session, params: &Value) -> Result<Value, Error> {
    let p: CollabSeqParams = crate::parse(params)?;
    super::update_collab_seq_in_room(session, p.seq, p.in_room);
    Ok(json!({"collab_seq": session.project.collab_seq}))
}

fn run_cloud_bytes(session: &Session) -> Result<Value, Error> {
    let in_room = session.project.collab_seq.is_some();
    let bytes =
        pcbcraft_io::save_bytes_for_cloud(&session.project, in_room).map_err(Error::Invalid)?;
    Ok(json!({
        "in_room": in_room,
        "collab_seq": session.project.collab_seq,
        "bytes": bytes,
    }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ReplayParams {
    log_start_seq: u64,
    ops: Vec<RoomOpParams>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RoomOpParams {
    seq: u64,
    #[serde(default)]
    local: Option<u64>,
    command: String,
    params: Value,
}

impl From<RoomOpParams> for RoomOp {
    fn from(v: RoomOpParams) -> RoomOp {
        RoomOp {
            seq: v.seq,
            local: v.local,
            command: v.command,
            params: v.params,
        }
    }
}

fn run_late_join_replay(session: &mut Session, params: &Value) -> Result<Value, Error> {
    let p: ReplayParams = crate::parse(params)?;
    if p.log_start_seq == 0 {
        return Err(Error::Invalid("log_start_seq must be at least 1".into()));
    }
    if p.ops.len() > MAX_REPLAY_OPS {
        return Err(Error::Invalid(format!(
            "at most {MAX_REPLAY_OPS} replay ops are allowed"
        )));
    }
    let stored = session.project.collab_seq;
    let from_seq = match resync_strategy(stored, p.log_start_seq) {
        ResyncStrategy::ReplayFromLog(seq) => seq,
        ResyncStrategy::PeerSnapshot => {
            return Err(Error::Invalid(
                "relay log no longer reaches the stored collab_seq; request a peer snapshot".into(),
            ));
        }
    };
    let applied = replay_ops_after(
        session,
        from_seq,
        p.ops.into_iter().map(Into::into).collect(),
    )?;
    super::update_collab_seq_in_room(session, applied, true);
    Ok(json!({"applied": applied, "from_seq": from_seq}))
}

/// Replay relay ops with sequence numbers strictly greater than `from_seq`.
pub fn replay_ops_after(
    session: &mut Session,
    from_seq: u64,
    ops: Vec<RoomOp>,
) -> Result<u64, Error> {
    // Apply to a copy and swap it in only when every op has landed.
    let mut candidate = session.clone();
    let mut order = OrderedRoomApply::new(from_seq);
    for op in ops {
        if op.seq <= from_seq {
            continue;
        }
        for ready in order.ingest(op) {
            apply_room_command(&mut candidate, &ready.command, ready.params)?;
        }
    }
    if order.has_sequence_gap() {
        return Err(Error::Invalid("relay log has a sequence gap".into()));
    }
    *session = candidate;
    Ok(order.applied())
}

/// Replace the joiner from a peer-encoded snapshot.
pub fn apply_peer_snapshot(session: &mut Session, peer: &CollabSnapshot) -> Result<(), Error> {
    let project: pcbcraft_doc::Project =
        serde_json::from_slice(&peer.project).map_err(|e| Error::Invalid(e.to_string()))?;
    project.validate().map_err(Error::Invalid)?;
    session.apply_collab_state(project, peer.revision, peer.next_id);
    Ok(())
}

/// Encode the current session for sending to a late joiner.
pub fn encode_peer_snapshot(session: &Session) -> Result<CollabSnapshot, Error> {
    CollabSnapshot::from_session(session)
}

#[cfg(test)]
mod tests {
    use super::super::{ResyncStrategy, apply_room_command, update_collab_seq_in_room};
    use super::*;
    use serde_json::json;

    fn ops_through(seq: u64) -> Vec<RoomOp> {
        let mut out = Vec::new();
        if seq >= 1 {
            out.push(RoomOp {
                seq: 1,
                local: None,
                command: "net.create".into(),
                params: json!({"name":"ROOM"}),
            });
        }
        if seq >= 2 {
            out.push(RoomOp {
                seq: 2,
                local: None,
                command: "component.add".into(),
                params: json!({"kind":"resistor","reference":"R9","position":{"x":80,"y":40}}),
            });
        }
        if seq >= 3 {
            out.push(RoomOp {
                seq: 3,
                local: None,
                command: "net.create".into(),
                params: json!({"name":"LATE_NET"}),
            });
        }
        if seq >= 4 {
            out.push(RoomOp {
                seq: 4,
                local: None,
                command: "net.create".into(),
                params: json!({"name":"AFTER_GAP"}),
            });
        }
        out
    }

    /// A joiner saved at sequence 1, with that edit still undoable.
    fn joiner_at_one() -> Result<Session, Error> {
        let mut joiner = Session::sample()?;
        apply_through(&mut joiner, 1)?;
        Ok(joiner)
    }

    fn has_net(session: &Session, name: &str) -> bool {
        session.project.nets.iter().any(|n| n.name == name)
    }

    fn assert_replay_changes_nothing(ops: Vec<RoomOp>) -> Result<(), Error> {
        let mut carol = joiner_at_one()?;
        let before = CollabSnapshot::from_session(&carol)?;
        if replay_ops_after(&mut carol, 1, ops).is_ok() {
            return Err(Error::Invalid("the replay should fail".into()));
        }
        assert_eq!(
            CollabSnapshot::from_session(&carol)?,
            before,
            "a failed replay must change nothing"
        );
        carol.undo()?;
        assert!(
            !has_net(&carol, "ROOM"),
            "the edit made before the replay must still be undoable"
        );
        Ok(())
    }

    fn apply_through(session: &mut Session, seq: u64) -> Result<(), Error> {
        let mut order = OrderedRoomApply::new(0);
        for op in ops_through(seq) {
            for ready in order.ingest(op) {
                apply_room_command(session, &ready.command, ready.params.clone())?;
            }
        }
        update_collab_seq_in_room(session, seq, true);
        Ok(())
    }

    #[test]
    fn a_late_joiner_resyncs_from_the_stored_sequence() -> Result<(), Error> {
        let mut alice = Session::sample()?;
        apply_through(&mut alice, 3)?;
        let peer_snap = CollabSnapshot::from_session(&alice)?;

        let mut carol = Session::sample()?;
        apply_through(&mut carol, 1)?;
        carol.project.collab_seq = Some(1);

        replay_ops_after(&mut carol, 1, ops_through(3))?;
        update_collab_seq_in_room(&mut carol, 3, true);

        assert_eq!(
            CollabSnapshot::from_session(&carol)?,
            peer_snap,
            "replay should reach the same project as the peers"
        );
        assert_eq!(
            resync_strategy(Some(1), 1),
            ResyncStrategy::ReplayFromLog(1)
        );
        Ok(())
    }

    #[test]
    fn a_late_joiner_gets_a_peer_snapshot_when_the_log_no_longer_reaches_back() -> Result<(), Error>
    {
        let mut alice = Session::sample()?;
        apply_through(&mut alice, 2)?;
        let peer_snap = encode_peer_snapshot(&alice)?;

        let mut carol = Session::sample()?;
        carol.project.collab_seq = Some(1);
        assert_eq!(
            resync_strategy(Some(1), 50),
            ResyncStrategy::PeerSnapshot,
            "stale seq should request a snapshot"
        );

        apply_peer_snapshot(&mut carol, &peer_snap)?;
        assert_eq!(
            CollabSnapshot::from_session(&carol)?,
            peer_snap,
            "peer snapshot should match the room"
        );
        Ok(())
    }

    #[test]
    fn a_failed_replay_op_leaves_the_session_unchanged() -> Result<(), Error> {
        // Op 2 lands and op 3 is refused.
        let mut ops = ops_through(3);
        ops[2].command = "track.add".into();
        ops[2].params = json!({"net":99999,"start":{"x":0,"y":0},"end":{"x":1,"y":1},"width":0.2});
        assert_replay_changes_nothing(ops)
    }

    #[test]
    fn a_replay_gap_in_the_relay_log_is_an_error() -> Result<(), Error> {
        // Op 2 lands, op 3 is missing.
        let mut ops = ops_through(4);
        ops.remove(2);
        assert_replay_changes_nothing(ops)
    }

    #[test]
    fn cloud_bytes_keeps_collab_seq_only_inside_a_room() -> Result<(), Error> {
        let mut outside = Session::sample()?;
        update_collab_seq_in_room(&mut outside, 0, false);
        let out = run_cloud_bytes(&outside)?;
        let bytes = out["bytes"].as_array().ok_or_else(missing_bytes)?;
        let text = bytes_to_text(bytes)?;
        if text.contains("collab_seq") {
            return Err(Error::Invalid(
                "cloud bytes outside a room must omit collab_seq".into(),
            ));
        }

        let mut inside = Session::sample()?;
        update_collab_seq_in_room(&mut inside, 12, true);
        let inside_out = run_cloud_bytes(&inside)?;
        let inside_bytes = inside_out["bytes"].as_array().ok_or_else(missing_bytes)?;
        let inside_text = bytes_to_text(inside_bytes)?;
        if !inside_text.contains("\"collab_seq\": 12") {
            return Err(Error::Invalid(
                "cloud bytes in a room must keep collab_seq".into(),
            ));
        }
        Ok(())
    }

    fn missing_bytes() -> Error {
        Error::Invalid("expected byte array".into())
    }

    fn bytes_to_text(bytes: &[serde_json::Value]) -> Result<String, Error> {
        let raw: Vec<u8> = bytes
            .iter()
            .map(|v| {
                v.as_u64()
                    .and_then(|n| u8::try_from(n).ok())
                    .ok_or_else(|| Error::Invalid("byte out of range".into()))
            })
            .collect::<Result<_, _>>()?;
        String::from_utf8(raw).map_err(|e| Error::Invalid(e.to_string()))
    }
}
