//! People tagged in an outgoing group message.
//!
//! The server notifies a tagged member only when the request names their user ID and the range
//! of the visible `@Name` (`mentionInfo`, `docs/re-notes/46_group_mention.md`); the text alone is
//! an ordinary message.
//!
//! A tag is kept as its label and which occurrence of that label it is, not as an offset: the
//! text is trimmed and its Markdown markers are removed before it is sent, which moves offsets.

use serde_json::{json, Value};

/// User ID that stands for the whole group (`@All`).
pub const MENTION_ALL_UID: &str = "-1";

/// One tagged member of an outgoing message.
#[derive(Clone, Debug, PartialEq, Eq)]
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
type Tag = (std::ops::Range<usize>, String);

impl MentionDraft {
    /// Follow the draft to `text`; another account or conversation switches to its own tags.
    pub fn sync(&mut self, account: &str, thread: &str, text: &str) {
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
        let prefix = old.iter().zip(&new).take_while(|(a, b)| a == b).count();
        let suffix = old[prefix..]
            .iter()
            .rev()
            .zip(new[prefix..].iter().rev())
            .take_while(|(a, b)| a == b)
            .count();
        let old_end = old.len() - suffix;
        let new_end = new.len() - suffix;
        self.ranges.retain_mut(|(range, _)| {
            if range.end <= prefix {
                true
            } else if range.start >= old_end {
                range.start = range.start - old_end + new_end;
                range.end = range.end - old_end + new_end;
                true
            } else {
                false
            }
        });
        self.text = text.to_owned();
    }

    /// Record that characters `start..end` of `text` were picked as the tag of `uid`.
    pub fn confirm(&mut self, text: &str, start: usize, end: usize, uid: &str) {
        let (account, thread) = self.owner.clone();
        self.sync(&account, &thread, text);
        self.ranges.retain(|(range, _)| range.start != start);
        self.ranges.push((start..end, uid.to_owned()));
    }

    /// [`Self::confirm`] for `@name` inserted by the suggestion list, which leaves the cursor
    /// after the name and one space.
    pub fn confirm_replaced(&mut self, text: &str, cursor: usize, name: &str, uid: &str) {
        let end = cursor.saturating_sub(1);
        if let Some(start) = end.checked_sub(name.chars().count() + 1) {
            self.confirm(text, start, end, uid);
        }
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

/// The tags still present in `text`, as the server reads them: UTF-16 `pos`/`len`, in text order
/// and without overlaps.
pub fn wire_mentions(text: &str, mentions: &[OutgoingMention]) -> Vec<Value> {
    let mut found: Vec<(usize, usize, &str)> = mentions
        .iter()
        .filter_map(|m| {
            let (byte, _) = text.match_indices(m.label.as_str()).nth(m.nth)?;
            let pos = text[..byte].encode_utf16().count();
            Some((pos, m.label.encode_utf16().count(), m.uid.as_str()))
        })
        .collect();
    found.sort_unstable();
    let mut end = 0;
    found.retain(|(pos, len, _)| {
        let free = *pos >= end;
        if free {
            end = pos + len;
        }
        free
    });
    found
        .into_iter()
        .map(|(pos, len, uid)| {
            json!({ "pos": pos, "len": len, "uid": uid, "type": i32::from(uid == MENTION_ALL_UID) })
        })
        .collect()
}

/// `mentionInfo` for a request that sends `text`, or `None` when it tags nobody.
pub fn mention_info(text: &str, mentions: &[OutgoingMention]) -> Option<String> {
    let items = wire_mentions(text, mentions);
    (!items.is_empty()).then(|| Value::Array(items).to_string())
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
