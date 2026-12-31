//! XML entity references in Office previews (`&amp;`, `&lt;`, `&#8217;`) must survive extraction.
use std::io::{Cursor, Write};

use zalo_rust::doc_preview::extract_text;
use zip::write::SimpleFileOptions;

#[test]
fn docx_preview_keeps_escaped_characters() {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    zip.start_file("word/document.xml", SimpleFileOptions::default())
        .unwrap();
    zip.write_all(
        b"<document><p><t>R&amp;D &lt;5% &quot;ok&quot; it&#8217;s &#x41;</t></p></document>",
    )
    .unwrap();
    let bytes = zip.finish().unwrap().into_inner();

    assert_eq!(
        extract_text(&bytes, "docx").unwrap(),
        "R&D <5% \"ok\" it\u{2019}s A"
    );
}
