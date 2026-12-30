use serde_json::json;
use zalo_rust::chat::{
    extract_group_control_events, group_avatar_version, merge_thread_into, should_replace_avatar,
    Thread,
};

#[test]
fn group_avatar_without_time_query_replaces_older_revision_and_rejects_stale_one() {
    let rev78 = "https://ava-grp-talk.zadn.vn/2/7/a/c/78/360/aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa.jpg";
    let rev79 = "https://ava-grp-talk.zadn.vn/2/7/a/c/79/360/bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb.jpg";
    let rev77 = "https://ava-grp-talk.zadn.vn/2/7/a/c/77/360/cccccccccccccccccccccccccccccccc.jpg";

    assert_eq!(group_avatar_version(rev78), Some(78));
    assert_eq!(group_avatar_version(rev79), Some(79));
    assert_eq!(
        group_avatar_version(
            "https://s160-26-ava-talk.zadn.vn/17/aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa.jpg?time=1803180431"
        ),
        None
    );

    assert!(
        should_replace_avatar(Some(rev78), Some(rev79)),
        "newer group avatar revision without ?time= must replace older cached avatar"
    );
    assert!(
        !should_replace_avatar(Some(rev79), Some(rev78)),
        "older cached group avatar revision must not overwrite a newer revision"
    );
    assert!(
        !should_replace_avatar(Some(rev78), Some(rev77)),
        "strictly older revision must be rejected"
    );
    assert!(
        !should_replace_avatar(Some(rev79), Some(rev79)),
        "identical group avatar must not churn"
    );
}

#[test]
fn custom_group_avatar_replaces_multi_collage_and_never_downgrades() {
    let multi = "multi:3;An|https://s160-26-ava-talk.zadn.vn/1/aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa.jpg?time=100;Binh|https://s160-26-ava-talk.zadn.vn/2/bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb.jpg?time=100;Chi|https://s160-26-ava-talk.zadn.vn/3/cccccccccccccccccccccccccccccccc.jpg?time=100";
    let custom = "https://ava-grp-talk.zadn.vn/a/4/1/f/2/360/dddddddddddddddddddddddddddddddd.jpg";
    let default_avt = "https://s160-26-ava-talk.zadn.vn/default";

    assert!(
        should_replace_avatar(Some(multi), Some(custom)),
        "setting a custom group avatar must replace an auto-generated multi: member collage"
    );
    assert!(
        !should_replace_avatar(Some(custom), Some(multi)),
        "an auto-generated multi: collage must never downgrade a custom group avatar"
    );
    assert!(
        !should_replace_avatar(Some(custom), Some(default_avt)),
        "placeholder /default avatar must never downgrade a real avatar"
    );
    assert!(
        should_replace_avatar(Some(default_avt), Some(custom)),
        "real avatar must replace a /default placeholder"
    );
}

#[test]
fn dm_avatars_preserve_same_file_dedup_and_time_ordering() {
    let s120_old =
        "https://s120-26-ava-talk.zadn.vn/17/aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa.jpg?key=k1&time=1000";
    let s160_same_file =
        "https://s160-26-ava-talk.zadn.vn/17/aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa.jpg?key=k2&time=2000";
    let s160_new_file_newer =
        "https://s160-26-ava-talk.zadn.vn/18/bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb.jpg?key=k3&time=2000";
    let s160_new_file_older =
        "https://s160-26-ava-talk.zadn.vn/16/cccccccccccccccccccccccccccccccc.jpg?key=k0&time=900";

    assert!(
        !should_replace_avatar(Some(s120_old), Some(s160_same_file)),
        "same image file on s120 vs s160 with rotated query params must not churn"
    );
    assert!(
        should_replace_avatar(Some(s120_old), Some(s160_new_file_newer)),
        "newer ?time= with a different image file must replace"
    );
    assert!(
        !should_replace_avatar(Some(s120_old), Some(s160_new_file_older)),
        "older ?time= session snapshot must not overwrite newer DM avatar"
    );
}

#[test]
fn merge_thread_into_updates_group_avatar_on_sync() {
    let old_avt = "https://ava-grp-talk.zadn.vn/2/7/a/c/78/360/aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa.jpg";
    let new_avt = "https://ava-grp-talk.zadn.vn/2/7/a/c/80/360/bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb.jpg";

    let mut target = Thread {
        id: "999000123456".into(),
        name: "Nhóm Dự Án".into(),
        avatar: Some(old_avt.into()),
        is_group: true,
        ..Default::default()
    };
    let incoming = Thread {
        id: "999000123456".into(),
        name: "Nhóm Dự Án".into(),
        avatar: Some(new_avt.into()),
        is_group: true,
        ..Default::default()
    };

    merge_thread_into(&mut target, incoming, true);
    assert_eq!(target.avatar.as_deref(), Some(new_avt));
}

#[test]
fn extract_group_control_events_reads_full_avt_for_update_avatar() {
    let new_avt = "https://ava-grp-talk.zadn.vn/2/7/a/c/80/360/eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee.jpg";
    let payload = json!({
        "controls": [
            {
                "content": {
                    "act_type": "group",
                    "act": "update_avatar",
                    "data": format!(
                        "{{\"groupId\":\"999000123456\",\"sourceId\":\"10001\",\"fullAvt\":\"{new_avt}\",\"time\":\"1798500000000\"}}"
                    )
                }
            },
            {
                "content": {
                    "act_type": "group",
                    "act": "update_avatar",
                    "data": {
                        "groupId": "999000123456",
                        "sourceId": "10001",
                        "avt": "https://ava-grp-talk.zadn.vn/default",
                        "time": 1798500005000_i64
                    }
                }
            }
        ]
    });

    let events = extract_group_control_events(&payload);
    assert_eq!(events.len(), 2);
    assert_eq!(events[0].act, "update_avatar");
    assert_eq!(events[0].full_avt, new_avt);
    assert!(
        events[1].full_avt.is_empty(),
        "/default avatar must not be treated as a custom group avatar"
    );
}
