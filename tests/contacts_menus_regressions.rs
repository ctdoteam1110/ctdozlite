//! Regression tests for Issue #486:
//! Contacts toolbar buttons (`Tên (A-Z)` sort & `Tất cả` filter) must open real
//! popups with working sort/filter options, and the per-row `•••` button must
//! occupy a separate interactive rect with its own popup menu instead of
//! jumping directly into chat.

#[test]
fn contacts_toolbar_sort_filter_and_row_more_menus_are_wired() {
    let modals = include_str!("../src/gui/contacts_feed.rs");
    let start = modals
        .find("ContactsSubTab::Friends | ContactsSubTab::Groups => {")
        .expect("ContactsSubTab::Friends | ContactsSubTab::Groups arm must exist");
    let end = modals[start..]
        .find("ContactsSubTab::FriendRequests")
        .expect("FriendRequests arm follows Friends/Groups");
    let block = &modals[start..start + end];

    assert!(
        block.contains("\"contacts_sort_popup\"")
            && block.contains("Tên (Z-A)")
            && block.contains("if sort_desc { ord.reverse() } else { ord }"),
        "Sort button must open contacts_sort_popup and reverse ordering for Tên (Z-A) (#486)"
    );
    assert!(
        block.contains("\"contacts_filter_popup\"")
            && block.contains("\"__pinned__\"")
            && block.contains("\"__unlabeled__\""),
        "Filter button must open contacts_filter_popup with pinned/unlabeled/label filters (#486)"
    );
    assert!(
        block.contains("\"contact_row_more\"")
            && block.contains("\"contact_row_more_popup\"")
            && block.contains("row_click_rect")
            && block.contains("more_rect"),
        "Row ••• must have its own non-overlapping interactive rect and popup menu (#486)"
    );
}
