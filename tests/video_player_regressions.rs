use zalo_rust::video_player::{
    avcc_sample_to_annexb, build_aac_lc_asc, build_param_sets_annexb,
};

#[test]
fn avcc_to_annexb_converts_nalus_and_prepends_param_sets() {
    let sps = [0x67u8, 0x42, 0x00, 0x1e];
    let pps = [0x68u8, 0xce, 0x3c, 0x80];
    let ps = build_param_sets_annexb(&sps, &pps);
    assert_eq!(&ps[0..4], &[0, 0, 0, 1]);
    assert_eq!(&ps[4..8], &sps);
    assert_eq!(&ps[8..12], &[0, 0, 0, 1]);
    assert_eq!(&ps[12..16], &pps);

    let mut avcc = Vec::new();
    avcc.extend_from_slice(&3u32.to_be_bytes());
    avcc.extend_from_slice(&[0x65, 0x88, 0x84]);
    avcc.extend_from_slice(&2u32.to_be_bytes());
    avcc.extend_from_slice(&[0x41, 0x9a]);

    let annexb = avcc_sample_to_annexb(&avcc, 4, Some(&ps));
    assert!(annexb.starts_with(&ps));
    let tail = &annexb[ps.len()..];
    assert_eq!(tail, &[0, 0, 0, 1, 0x65, 0x88, 0x84, 0, 0, 0, 1, 0x41, 0x9a]);
}

#[test]
fn avcc_to_annexb_handles_truncated_input_without_panicking() {
    let truncated = [0x00, 0x00, 0x00, 0x99, 0x65, 0x88];
    let out = avcc_sample_to_annexb(&truncated, 4, None);
    assert!(out.is_empty());
}

#[test]
fn aac_lc_audio_specific_config_encodes_common_rates() {
    assert_eq!(build_aac_lc_asc(44100, 2), [0x12, 0x10]);
    assert_eq!(build_aac_lc_asc(48000, 2), [0x11, 0x90]);
}

#[test]
fn windows_media_player_toast_is_removed() {
    let modal_src = include_str!("../src/gui/video_player_modal.rs");
    let workspace_src = include_str!("../src/gui/workspace.rs");
    assert!(
        !modal_src.contains("Windows Media Player"),
        "video_player_modal.rs must not reference Windows Media Player toast"
    );
    assert!(
        !workspace_src.contains("Windows Media Player"),
        "workspace.rs must not reference Windows Media Player toast"
    );
}
