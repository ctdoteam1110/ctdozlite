//! Regression tests for the zero-bloat Tier-2 sidecar board-games plugin and `UiNode::Grid`.

use zalo_rust::extension_host::{GridCell, UiNode};
use zalo_rust::extension_manifest::{ExtensionManifest, ExtensionPermission, ExtensionTier};

#[test]
fn ui_node_grid_validates_caro_chess_xiangqi_and_rejects_oversized() {
    let caro = UiNode::Grid {
        cols: 15,
        rows: 15,
        cell_size: 30,
        style: "caro".to_string(),
        cells: (0..225)
            .map(|i| GridCell {
                label: if i == 112 { "X".into() } else { String::new() },
                tone: if i == 112 { "blue".into() } else { String::new() },
                selected: false,
                highlighted: i == 112,
                action_id: format!("cell:{}:{}", i / 15, i % 15),
            })
            .collect(),
    };
    assert_eq!(caro.validate(), Ok(1));

    let bad_dims = UiNode::Grid {
        cols: 20,
        rows: 10,
        cell_size: 30,
        style: "caro".to_string(),
        cells: Vec::new(),
    };
    assert!(bad_dims.validate().is_err());

    let bad_cells = UiNode::Grid {
        cols: 2,
        rows: 2,
        cell_size: 30,
        style: "grid".to_string(),
        cells: vec![
            GridCell {
                label: String::new(),
                tone: String::new(),
                selected: false,
                highlighted: false,
                action_id: String::new(),
            };
            5
        ],
    };
    assert!(bad_cells.validate().is_err());
}

#[test]
fn board_games_sidecar_manifest_is_valid_tier2_zero_bloat() {
    let raw = include_str!("../plugins/board-games/manifest.json");
    let manifest: ExtensionManifest =
        serde_json::from_str(raw).expect("plugins/board-games/manifest.json must parse");
    assert_eq!(manifest.id, "board-games");
    assert_eq!(manifest.tier, ExtensionTier::Sidecar);
    assert!(manifest.permissions.contains(&ExtensionPermission::UiTab));
    assert!(manifest.permissions.contains(&ExtensionPermission::UiToast));
    assert!(manifest
        .permissions
        .contains(&ExtensionPermission::ChatSendDraft));
    assert_eq!(manifest.contributes.sidebar_tabs.len(), 1);
    assert_eq!(manifest.contributes.slash_commands.len(), 3);
    assert_eq!(
        manifest.runtime.as_ref().map(|r| r.command.as_str()),
        Some("./bin/ctdozlite-board-games")
    );
}
