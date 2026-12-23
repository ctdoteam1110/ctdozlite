# Group membership notices (`act_type: "group"`)

## Symptom

A group showed no line when a member joined, left, was added or was removed.

## Cause

These changes are not chat messages. They arrive as control events, in the same
`controls[]` list as `mute`, `typing` and `file_done` (WebSocket `cmd` 601/602/603 and
`lp_control`). No code read `act_type: "group"`, so the events were dropped.

## Data

```json
{
  "actionId": "…",
  "content": {
    "act_type": "group",
    "act": "join",
    "data": "{\"groupId\":\"<group>\",\"groupName\":\"…\",\"sourceId\":\"<uid>\",\"updateMembers\":[{\"id\":\"<uid>\",\"dName\":\"<member>\",\"avatar\":\"…\",\"type\":0}],\"time\":\"<ms>\",…}"
  }
}
```

- `act`: `join`, `leave`, `remove_member`, `block_member` are handled. Other group acts
  (`update_setting`, `update`, `new_link`, `add_admin`, `remove_admin`, pin/board acts,
  `join_request`) are ignored.
- `data` is a JSON string or an object.
- `sourceId` is the member who caused the change. For a join by link and for a leave it
  equals the member in `updateMembers`; for an add or a removal it is another member.

**Evidence status:** the shape above follows the event model of the public `zca-js`
client (`group_event` listener). It has not yet been checked against a capture from a real
account in this repository. The parser is read-only and ignores anything that does not
match, so a mismatch shows as "no notice", not as a wrong one. Replace this paragraph with
a capture reference once one exists.

## Change

- `src/group_events.rs` parses the four membership acts and builds one
  `MessageKind::System` row per event, sent to the UI as a `LiveThreadsUpdated` batch for
  the group thread. System rows render as a centred notice and do not count as unread.
- Row id is `sys_grp_<act>_<group>_<time>_<first member>_<count>`, so the same event
  from the WebSocket and from `lp_control`, or replayed after a reconnect, merges into one
  row. An event with neither `time` nor `actionId` is dropped.
- The acting member's name is looked up in the known 1-1 conversations. When it is not
  known the notice uses the passive form ("… đã được thêm vào nhóm", "… đã bị xóa khỏi
  nhóm").
- An initial-cursor `lp_control` poll does not produce notices, like the other control
  events replayed from history.

No request, signing or frame behaviour changes.

## Verification

- `tests/group_member_events_regressions.rs` (synthetic payloads, no network).
- Not yet tested against a live group.
