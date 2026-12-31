//! XML entity references in Office previews (`&amp;`, `&lt;`, `&#8217;`) must survive extraction.
use std::io::{Cursor, Write};

use zalo_rust::doc_preview::extract_text;
use zip::write::SimpleFileOptions;

fn preview(ext: &str, entry: &str, xml: &str) -> String {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    zip.start_file(entry, SimpleFileOptions::default()).unwrap();
    zip.write_all(xml.as_bytes()).unwrap();
    extract_text(&zip.finish().unwrap().into_inner(), ext).unwrap()
}

fn docx(paragraph: &str) -> String {
    let xml = format!("<document><p><t>{paragraph}</t></p></document>");
    preview("docx", "word/document.xml", &xml)
}

#[test]
fn docx_preview_keeps_escaped_characters() {
    assert_eq!(docx("R&amp;D: x &lt; 5 &gt; y"), "R&D: x < 5 > y");
    assert_eq!(docx("it&#8217;s &#x41;"), "it\u{2019}s A");
}

#[test]
fn pptx_preview_keeps_escaped_characters() {
    let text = preview(
        "pptx",
        "ppt/slides/slide1.xml",
        "<sld><p><t>Q&amp;A</t></p></sld>",
    );
    assert!(text.contains("Q&A"), "{text}");
}

#[test]
fn docx_preview_unescapes_once_and_keeps_unknown_entities() {
    assert_eq!(docx("&amp;lt;"), "&lt;");
    assert_eq!(docx("a &nope; b"), "a &nope; b");
    // Outside a text run nothing is added.
    let xml = "<document><p>&amp;<t>a</t></p></document>";
    assert_eq!(preview("docx", "word/document.xml", xml), "a");
}
