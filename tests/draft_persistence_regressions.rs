use zalo_rust::store::MessageStore;

#[test]
fn clearing_a_draft_reports_a_rejected_sqlite_delete() {
    let mut store = MessageStore::open(":memory:").expect("isolated draft store");
    store
        .set_draft("thread-a", "Old draft", "quoted-a", 1)
        .unwrap();
    store
        .conn
        .execute_batch(
            "CREATE TRIGGER reject_draft_delete BEFORE DELETE ON drafts
             BEGIN SELECT RAISE(ABORT, 'injected draft delete failure'); END;",
        )
        .unwrap();

    assert!(
        store.set_draft("thread-a", "", "", 2).is_err(),
        "account switching must not treat a failed draft delete as durable success"
    );
    assert_eq!(store.get_draft("thread-a").unwrap().text, "Old draft");

    store
        .conn
        .execute_batch("DROP TRIGGER reject_draft_delete")
        .unwrap();
    store.set_draft("thread-a", "", "", 3).unwrap();
    assert!(store.get_draft("thread-a").is_none());
}

#[test]
fn saving_a_draft_reports_schema_initialization_errors() {
    let mut store = MessageStore::open(":memory:").expect("isolated draft store");
    store
        .conn
        .execute_batch("DROP TABLE drafts; PRAGMA query_only = ON;")
        .unwrap();

    assert!(
        store.set_draft("thread-a", "", "", 2).is_err(),
        "an empty draft must not hide failure to initialize its database table"
    );
}

#[test]
fn account_draft_snapshot_rejects_query_errors_instead_of_returning_empty() {
    let store = MessageStore::open(":memory:").unwrap();
    store.conn.execute_batch("DROP TABLE drafts").unwrap();
    assert!(store.draft_snapshot().is_err());
}

#[test]
fn account_draft_snapshot_rejects_a_partial_snapshot_on_row_decode_failure() {
    let mut store = MessageStore::open(":memory:").unwrap();
    store
        .set_draft("thread-a", "first private draft", "", 1)
        .unwrap();
    store
        .set_draft("thread-b", "second private draft", "quote-b", 2)
        .unwrap();
    store.conn.execute(
        "UPDATE drafts SET updated_at = 'injected invalid integer' WHERE thread_id = 'thread-b'", [],
    ).unwrap();
    assert!(
        store.draft_snapshot().is_err(),
        "never publish a partial account snapshot"
    );
    store
        .conn
        .execute(
            "UPDATE drafts SET updated_at = 2 WHERE thread_id = 'thread-b'",
            [],
        )
        .unwrap();
    let drafts = store.draft_snapshot().unwrap();
    assert_eq!(drafts.len(), 2);
    assert_eq!(drafts[0].text, "first private draft");
    assert_eq!(drafts[1].text, "second private draft");
    assert_eq!(drafts[1].reply_ref, "quote-b");
}
