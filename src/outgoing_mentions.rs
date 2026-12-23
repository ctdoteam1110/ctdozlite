//! People tagged in an outgoing group message.
//!
//! The server notifies a tagged member only when the request names their user ID and the range
//! of the visible `@Name` (`mentionInfo`, `docs/re-notes/46_group_mention.md`); the text alone is
//! an ordinary message.
//!
//! A tag is kept as its label and which occurrence of that label it is, not as an offset: the
//! text is trimmed and its Markdown markers are removed before it is sent, which moves offsets.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

/// User ID that stands for the whole group (`@All`).
pub const MENTION_ALL_UID: &str = "-1";

/// One tagged member of an outgoing message.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OutgoingMention {
    uid: String,
    /// Visible text, with the leading `@`.
    label: String,
    /// How many times `label` occurs in the text before this tag.
    nth: usize,
}

impl OutgoingMention {
    /// The tag of `uid` at the character range `range` of `text`. `None` when the ID is not one
    /// the server knows or the range does not hold an `@Name`.
    pub fn at_chars(text: &str, range: std::ops::Range<usize>, uid: &str) -> Option<Self> {
        let uid = uid.trim();
        let known = uid == MENTION_ALL_UID
            || (!uid.is_empty() && uid != "0" && uid.bytes().all(|b| b.is_ascii_digit()));
        if !known || range.start >= range.end {
            return None;
        }
        let byte_of = |at: usize| {
            text.char_indices()
                .map(|(byte, _)| byte)
                .chain(std::iter::once(text.len()))
                .nth(at)
        };
        let start = byte_of(range.start)?;
        let label = text.get(start..byte_of(range.end)?)?.trim_end();
        if !label.starts_with('@') || label.len() < 2 {
            return None;
        }
        Some(Self {
            uid: uid.to_string(),
            label: label.to_string(),
            nth: text[..start].matches(label).count(),
        })
    }
}

/// Tags picked in the composer, followed while the draft is edited. They belong to the draft of one
/// account and conversation; editing a name drops its tag.
#[derive(Default)]
pub struct MentionDraft {
    owner: (String, String),
    text: String,
    ranges: Vec<Tag>,
    /// Text and tags of the other conversations' drafts, so leaving one with an unsent tag and
    /// coming back does not turn the tag into plain text.
    parked: std::collections::HashMap<(String, String), (String, Vec<Tag>)>,
}

/// Character range of `@Name` and the user ID it stands for.
pub type Tag = (std::ops::Range<usize>, String);

impl MentionDraft {
    /// [`Self::sync_at`] when the place of the edit is not known.
    pub fn sync(&mut self, account: &str, thread: &str, text: &str) {
        self.sync_at(account, thread, text, None);
    }

    /// Follow the draft to `text`; another account or conversation switches to its own tags.
    ///
    /// Repeated text can hide where the edit was: `@An @An ` becomes `@An ` whichever name is
    /// deleted. `cursor`, the character position after the edit, settles it; without it a tag
    /// is kept only when the first and the last place the edit can start agree on it.
    pub fn sync_at(&mut self, account: &str, thread: &str, text: &str, cursor: Option<usize>) {
        if self.owner.0 != account || self.owner.1 != thread {
            let owner = (account.to_owned(), thread.to_owned());
            let (parked_text, parked_ranges) = self.parked.remove(&owner).unwrap_or_default();
            let left = std::mem::replace(&mut self.owner, owner);
            let left_text = std::mem::replace(&mut self.text, parked_text);
            let left_ranges = std::mem::replace(&mut self.ranges, parked_ranges);
            if !left_ranges.is_empty() {
                self.parked.insert(left, (left_text, left_ranges));
            }
        }
        if self.text == text {
            return;
        }
        let old: Vec<char> = self.text.chars().collect();
        let new: Vec<char> = text.chars().collect();
        let shorter = old.len().min(new.len());
        let prefix = old.iter().zip(&new).take_while(|(a, b)| a == b).count();
        let suffix = old.iter().rev().zip(new.iter().rev()).take_while(|(a, b)| a == b).count();
        let kept = shorter.min(prefix + suffix);
        let (removed, added) = (old.len() - kept, new.len() - kept);
        let first = kept - suffix.min(kept);
        let at_cursor = cursor
            .and_then(|at| at.checked_sub(added))
            .filter(|start| (first..=prefix).contains(start));
        let after = |start: usize| -> Vec<Tag> {
            self.ranges
                .iter()
                .filter_map(|(range, uid)| {
                    let moved = if range.end <= start {
                        range.clone()
                    } else if range.start >= start + removed {
                        range.start - removed + added..range.end - removed + added
                    } else {
                        return None;
                    };
                    Some((moved, uid.clone()))
                })
                .collect()
        };
        let mut ranges = after(at_cursor.unwrap_or(prefix));
        if at_cursor.is_none() && first < prefix {
            let earliest = after(first);
            ranges.retain(|tag| earliest.contains(tag));
        }
        self.ranges = ranges;
        self.text = text.to_owned();
    }

    /// Replace the draft with `text` and its known `tags`.
    pub fn restore(&mut self, text: &str, tags: Vec<Tag>) {
        self.text = text.to_owned();
        self.ranges = tags;
    }

    /// Tag member `uid` from outside the composer: keep their tag, else use an `@name` already
    /// typed, else append one.
    pub fn tag_member(&mut self, text: &mut String, name: &str, uid: &str) {
        let (account, thread) = self.owner.clone();
        self.sync(&account, &thread, text);
        if self.ranges.iter().any(|(_, tagged)| tagged == uid) {
            return;
        }
        let label: Vec<char> = format!("@{name}").chars().collect();
        let chars: Vec<char> = text.chars().collect();
        let typed = (0..chars.len()).find(|&start| {
            let end = start + label.len();
            let in_word = |c: Option<&char>| c.is_some_and(|c| c.is_alphanumeric());
            chars[start..].starts_with(&label)
                && !in_word(chars.get(end))
                && !in_word(start.checked_sub(1).and_then(|before| chars.get(before)))
                && self.ranges.iter().all(|(r, _)| r.end <= start || end <= r.start)
        });
        let start = typed.unwrap_or_else(|| {
            if chars.last().is_some_and(|c| !c.is_whitespace()) {
                text.push(' ');
            }
            let start = text.chars().count();
            text.push_str(&format!("@{name} "));
            self.sync_at(&account, &thread, text, Some(text.chars().count()));
            start
        });
        self.confirm(text, start, start + label.len(), uid);
    }

    /// Record that characters `start..end` of `text` were picked as the tag of `uid`.
    pub fn confirm(&mut self, text: &str, start: usize, end: usize, uid: &str) {
        let (account, thread) = self.owner.clone();
        self.sync(&account, &thread, text);
        self.ranges.retain(|(range, _)| range.start != start);
        self.ranges.push((start..end, uid.to_owned()));
    }

    /// [`Self::confirm`] for `@name` inserted by the suggestion list. The cursor is after the
    /// name, or after the space added to it.
    pub fn confirm_replaced(&mut self, text: &str, cursor: usize, name: &str, uid: &str) {
        let label = format!("@{name}");
        let len = label.chars().count();
        for end in [cursor, cursor.saturating_sub(1)] {
            let Some(start) = end.checked_sub(len) else {
                continue;
            };
            if text.chars().skip(start).take(len).eq(label.chars()) {
                self.confirm(text, start, end, uid);
                return;
            }
        }
    }

    /// Copy of the tags, for [`Self::restore`].
    pub fn snapshot(&self) -> Vec<Tag> {
        self.ranges.clone()
    }

    /// Tags of the current draft: character range and user ID.
    pub fn tags(&self) -> impl Iterator<Item = (std::ops::Range<usize>, &str)> {
        self.ranges.iter().map(|(range, uid)| (range.clone(), uid.as_str()))
    }
}

impl MentionDraft {
    /// The tags of `text`, the draft about to be sent in `thread`.
    pub fn outgoing(&mut self, account: &str, thread: &str, text: &str) -> Vec<OutgoingMention> {
        self.sync(account, thread, text);
        self.tags()
            .filter_map(|(range, uid)| OutgoingMention::at_chars(text, range, uid))
            .collect()
    }
}

/// The tags still present in `text`: byte position, label and user ID, in text order and without
/// overlaps. Text is sent line by line, so a label with a line break in it is not a tag.
pub(crate) fn locate<'a>(text: &str, mentions: &'a [OutgoingMention]) -> Vec<(usize, &'a str, &'a str)> {
    let mut found: Vec<(usize, &str, &str)> = mentions
        .iter()
        .filter(|m| !m.label.contains('\n'))
        .filter_map(|m| {
            let (byte, _) = text.match_indices(m.label.as_str()).nth(m.nth)?;
            Some((byte, m.label.as_str(), m.uid.as_str()))
        })
        .collect();
    found.sort_by_key(|(byte, ..)| *byte);
    let mut end = 0;
    found.retain(|(byte, label, _)| {
        let free = *byte >= end;
        if free {
            end = byte + label.len();
        }
        free
    });
    found
}

/// One entry of `mentionInfo`; `pos` and `len` count UTF-16 units.
pub(crate) fn wire_mention(pos: usize, label: &str, uid: &str) -> Value {
    json!({
        "pos": pos,
        "len": label.encode_utf16().count(),
        "uid": uid,
        "type": i32::from(uid == MENTION_ALL_UID),
    })
}

/// The tags still present in `text`, as the server reads them.
pub fn wire_mentions(text: &str, mentions: &[OutgoingMention]) -> Vec<Value> {
    locate(text, mentions)
        .into_iter()
        .map(|(byte, label, uid)| wire_mention(text[..byte].encode_utf16().count(), label, uid))
        .collect()
}

/// `mentionInfo` for a request that sends `text`, or `None` when it tags nobody.
pub fn mention_info(text: &str, mentions: &[OutgoingMention]) -> Option<String> {
    let items = wire_mentions(text, mentions);
    (!items.is_empty()).then(|| Value::Array(items).to_string())
}

/// The tags still present in `text`, for [`MentionDraft::restore`].
pub fn draft_tags(text: &str, mentions: &[OutgoingMention]) -> Vec<Tag> {
    locate(text, mentions)
        .into_iter()
        .map(|(byte, label, uid)| {
            let start = text[..byte].chars().count();
            (start..start + label.chars().count(), uid.to_owned())
        })
        .collect()
}

/// Keep the tags of a sent text on its local message, so it can be edited before the server's
/// copy arrives. An edit that removed every tag replaces the old list with an empty one.
pub fn record(message: &mut crate::chat::ChatMessage, mentions: &[OutgoingMention]) {
    let items = wire_mentions(&message.text, mentions);
    if !items.is_empty() || message.edited {
        message.wire_ref.fields.insert("mentions".into(), Value::Array(items));
    }
}

/// The tags recorded on a message, for sending its text again (an edit). A tag stays while
/// its name does.
pub fn of_message(message: &crate::chat::ChatMessage) -> Vec<OutgoingMention> {
    let Some(raw) = message.wire_ref.fields.get("mentions") else {
        return Vec::new();
    };
    let parsed = match raw {
        Value::String(s) => serde_json::from_str(s).unwrap_or(Value::Null),
        other => other.clone(),
    };
    let units: Vec<u16> = message.text.encode_utf16().collect();
    let chars_before = |at: usize| Some(String::from_utf16(units.get(..at)?).ok()?.chars().count());
    parsed
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|item| {
            let pos = usize::try_from(item.get("pos")?.as_u64()?).ok()?;
            let len = usize::try_from(item.get("len")?.as_u64()?).ok()?;
            let uid = item.get("uid")?;
            let uid = uid.as_str().map(str::to_owned).unwrap_or_else(|| uid.to_string());
            let range = chars_before(pos)?..chars_before(pos.checked_add(len)?)?;
            OutgoingMention::at_chars(&message.text, range, &uid)
        })
        .collect()
}
