//! Group membership notices ("X joined", "X left", "X was removed", "X was added").
//!
//! Zalo does not deliver these as chat messages. They arrive as control events
//! (`act_type: "group"`) over the WebSocket control frames and `lp_control`, and the client
//! builds the centred notice itself. This module parses the membership acts and turns each
//! into a `MessageKind::System` row with a deterministic id, so the same event received over
//! both channels, or replayed after a reconnect, merges into one row.

use serde_json::Value;
use std::borrow::Cow;

use crate::chat::{ChatMessage, Thread};

/// Membership change carried by a group control event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GroupMemberAct {
    /// `act: "join"`: members joined by link or were added by `actor_id`.
    Join,
    /// `act: "leave"`: members left on their own.
    Leave,
    /// `act: "remove_member"`: members were removed by `actor_id`.
    Remove,
    /// `act: "block_member"`: members were removed and blocked by `actor_id`.
    Block,
}

impl GroupMemberAct {
    fn from_wire(act: &str) -> Option<Self> {
        Some(match act {
            "join" => Self::Join,
            "leave" => Self::Leave,
            "remove_member" => Self::Remove,
            "block_member" => Self::Block,
            _ => return None,
        })
    }

    fn id_tag(self) -> &'static str {
        match self {
            Self::Join => "join",
            Self::Leave => "leave",
            Self::Remove => "remove",
            Self::Block => "block",
        }
    }
}

/// One member named by a group control event (`updateMembers[]`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupEventMember {
    pub id: String,
    pub name: String,
}

/// Parsed `act_type: "group"` membership control event.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupMemberEvent {
    pub act: GroupMemberAct,
    /// Bare group id (no `g` prefix), as used for thread ids.
    pub group_id: String,
    pub group_name: String,
    /// `sourceId`: the member who triggered the change; may be empty.
    pub actor_id: String,
    pub members: Vec<GroupEventMember>,
    /// Event time in milliseconds; `0` when the event carries none.
    pub ts_ms: i64,
    /// Control `actionId`, used for the row id only when the event has no time.
    pub action_id: String,
}

/// Prefix of the row ids built by [`GroupMemberEvent::message_id`].
const NOTICE_ID_PREFIX: &str = "sys_grp_";

/// True when `id` names a membership notice row built by this module.
pub fn is_notice_id(id: &str) -> bool {
    id.starts_with(NOTICE_ID_PREFIX)
}

fn object_or_json(v: &Value) -> Option<Cow<'_, Value>> {
    match v {
        Value::Object(_) => Some(Cow::Borrowed(v)),
        Value::String(s) if s.trim_start().starts_with('{') => serde_json::from_str::<Value>(s.trim())
            .ok()
            .filter(Value::is_object)
            .map(Cow::Owned),
        _ => None,
    }
}

fn str_field(v: &Value, key: &str) -> String {
    match v.get(key) {
        Some(Value::String(s)) => s.trim().to_string(),
        Some(Value::Number(n)) => n.to_string(),
        _ => String::new(),
    }
}

fn control_items(data_node: &Value) -> Vec<&Value> {
    let mut out = Vec::new();
    if let Some(arr) = data_node.get("controls").and_then(Value::as_array) {
        out.extend(arr.iter());
    } else if let Some(arr) = data_node.as_array() {
        for item in arr {
            match item.get("controls").and_then(Value::as_array) {
                Some(sub) => out.extend(sub.iter()),
                None => out.push(item),
            }
        }
    } else {
        out.push(data_node);
    }
    out
}

/// Extract membership events (`join`, `leave`, `remove_member`, `block_member`) from a control
/// payload (WebSocket `cmd 601`/`602`/`603` or `lp_control`). Other group acts are ignored.
pub fn extract_group_member_controls(data_node: &Value) -> Vec<GroupMemberEvent> {
    let mut out = Vec::new();
    for item in control_items(data_node) {
        let Some(content) = object_or_json(item.get("content").unwrap_or(item)) else {
            continue;
        };
        if content.get("act_type").and_then(Value::as_str) != Some("group") {
            continue;
        }
        let Some(act) = content
            .get("act")
            .and_then(Value::as_str)
            .and_then(GroupMemberAct::from_wire)
        else {
            continue;
        };
        let Some(data) = content.get("data").and_then(object_or_json) else {
            continue;
        };
        let group_id = crate::chat::canonical_group_id(&str_field(&data, "groupId"));
        if group_id.is_empty() {
            continue;
        }
        let members: Vec<GroupEventMember> = data
            .get("updateMembers")
            .and_then(Value::as_array)
            .map(|arr| {
                arr.iter()
                    .map(|m| GroupEventMember {
                        id: str_field(m, "id"),
                        name: str_field(m, "dName"),
                    })
                    .filter(|m| !m.id.is_empty() || !m.name.is_empty())
                    .collect()
            })
            .unwrap_or_default();
        if members.is_empty() {
            continue;
        }
        let raw_ts = str_field(&data, "time").parse::<i64>().unwrap_or(0);
        let ts_ms = if raw_ts > 0 && raw_ts < 100_000_000_000 {
            raw_ts.saturating_mul(1000)
        } else {
            raw_ts.max(0)
        };
        let mut action_id = str_field(item, "actionId");
        if action_id.is_empty() {
            action_id = str_field(&content, "actionId");
        }
        out.push(GroupMemberEvent {
            act,
            group_id,
            group_name: str_field(&data, "groupName"),
            actor_id: str_field(&data, "sourceId"),
            members,
            ts_ms,
            action_id,
        });
    }
    out
}

impl GroupMemberEvent {
    /// Stable row id: the same event always maps to the same id. `None` when the event has
    /// neither a time nor an action id, because such a row could not be de-duplicated.
    pub fn message_id(&self) -> Option<String> {
        let stamp = if self.ts_ms > 0 {
            self.ts_ms.to_string()
        } else if !self.action_id.is_empty() {
            format!("a{}", self.action_id)
        } else {
            return None;
        };
        let first = self
            .members
            .iter()
            .map(|m| m.id.as_str())
            .find(|id| !id.is_empty())
            .unwrap_or("0");
        Some(format!(
            "{NOTICE_ID_PREFIX}{}_{}_{stamp}_{first}_{}",
            self.act.id_tag(),
            self.group_id,
            self.members.len()
        ))
    }

    /// Vietnamese notice line. `self_uin` marks the signed-in user ("Bạn"/"bạn");
    /// `resolve_name` maps the acting member's id to a display name when one is known.
    pub fn notice_text(&self, self_uin: &str, resolve_name: impl Fn(&str) -> Option<String>) -> String {
        let is_self = |id: &str| !id.is_empty() && !self_uin.is_empty() && id == self_uin;
        let self_is_member = self.members.iter().any(|m| is_self(&m.id));
        let only_self = self_is_member && self.members.len() == 1;
        let names: Vec<String> = self
            .members
            .iter()
            .map(|m| {
                if is_self(&m.id) {
                    "bạn".to_string()
                } else if m.name.is_empty() {
                    "một thành viên".to_string()
                } else {
                    m.name.clone()
                }
            })
            .collect();
        let who = names.join(", ");
        let who_cap = {
            let mut chars = who.chars();
            match chars.next() {
                Some(first) => first.to_uppercase().chain(chars).collect::<String>(),
                None => String::new(),
            }
        };
        let actor_is_member = self.members.iter().any(|m| !m.id.is_empty() && m.id == self.actor_id);
        let actor: Option<String> = if self.actor_id.is_empty() || actor_is_member {
            None
        } else if is_self(&self.actor_id) {
            Some("Bạn".to_string())
        } else {
            resolve_name(&self.actor_id)
                .map(|n| n.trim().to_string())
                .filter(|n| !n.is_empty())
        };
        match self.act {
            GroupMemberAct::Join => match actor {
                Some(a) => format!("{a} đã thêm {who} vào nhóm"),
                None if self.actor_id.is_empty() || actor_is_member => {
                    format!("{who_cap} đã tham gia nhóm")
                }
                None => format!("{who_cap} đã được thêm vào nhóm"),
            },
            GroupMemberAct::Leave => format!("{who_cap} đã rời khỏi nhóm"),
            GroupMemberAct::Remove => match actor {
                Some(a) if !only_self => format!("{a} đã xóa {who} khỏi nhóm"),
                Some(a) => format!("{a} đã xóa bạn khỏi nhóm"),
                None => format!("{who_cap} đã bị xóa khỏi nhóm"),
            },
            GroupMemberAct::Block => match actor {
                Some(a) => format!("{a} đã chặn {who} khỏi nhóm"),
                None => format!("{who_cap} đã bị chặn khỏi nhóm"),
            },
        }
    }

    /// Build the system row for this event. `now_ms` is used only when the event has no time.
    pub fn to_message(
        &self,
        self_uin: &str,
        now_ms: i64,
        resolve_name: impl Fn(&str) -> Option<String>,
    ) -> Option<ChatMessage> {
        let id = self.message_id()?;
        let ts = if self.ts_ms > 0 { self.ts_ms } else { now_ms };
        Some(ChatMessage {
            kind: crate::message_model::MessageKind::System,
            id,
            text: self.notice_text(self_uin, resolve_name),
            time: crate::clock::message_time(ts),
            ts,
            ..Default::default()
        })
    }
}

/// Group the notices of `events` into one live thread update per group.
pub fn notice_threads(
    events: &[GroupMemberEvent],
    self_uin: &str,
    now_ms: i64,
    resolve_name: impl Fn(&str) -> Option<String>,
) -> Vec<Thread> {
    let mut threads: Vec<Thread> = Vec::new();
    for ev in events {
        let Some(msg) = ev.to_message(self_uin, now_ms, &resolve_name) else {
            continue;
        };
        let idx = match threads.iter().position(|t| t.id == ev.group_id) {
            Some(idx) => idx,
            None => {
                threads.push(Thread {
                    id: ev.group_id.clone(),
                    name: ev.group_name.clone(),
                    is_group: true,
                    ..Default::default()
                });
                threads.len() - 1
            }
        };
        let Some(thread) = threads.get_mut(idx) else {
            continue;
        };
        if thread.name.is_empty() {
            thread.name = ev.group_name.clone();
        }
        if !thread.messages.iter().any(|m| m.id == msg.id) {
            thread.messages.push(msg);
        }
    }
    threads
}
