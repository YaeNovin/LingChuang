//! Versioned reading projection. Original UTF-8 is immutable; display offsets are separate.
use pulldown_cmark::{Event, Options, Parser, Tag};
use serde::Serialize;
use std::collections::BTreeMap;

pub const PROFILE: &str = "lc-reading-v1";
pub const MAX_SOURCE_BYTES: usize = 256 * 1024;
pub const MAX_EVENTS: usize = 20_000;
pub const MAX_PAYLOAD_BYTES: usize = 1024 * 1024;

#[derive(Debug, Serialize)]
pub struct Segment {
    pub kind: String,
    pub source_start_utf8: usize,
    pub source_end_utf8: usize,
    pub source_start_utf16: usize,
    pub source_end_utf16: usize,
    pub visible_start_utf16: usize,
    pub visible_end_utf16: usize,
    pub text: String,
    pub destination: String,
    pub link_label_end_utf16: Option<usize>,
}
#[derive(Debug, Serialize)]
pub struct Footnote {
    pub label: String,
    pub number: usize,
    pub definition_source_utf8: Option<(usize, usize)>,
    pub reference_segments: Vec<usize>,
}
#[derive(Debug, Serialize)]
pub struct Projection {
    pub profile: &'static str,
    pub source: String,
    pub footnotes_enabled: bool,
    pub visible_text: String,
    pub segments: Vec<Segment>,
    pub footnotes: Vec<Footnote>,
}

/// Mapping is segment based, not arithmetic: escapes/entities/code can change width.
/// Breaks are display separators, never edits to the original source.
pub fn project(source: &str, footnotes_enabled: bool) -> Result<Projection, &'static str> {
    if source.len() > MAX_SOURCE_BYTES {
        return Err("Markdown 超过 256 KiB 解析预算");
    }
    let mut options =
        Options::ENABLE_TABLES | Options::ENABLE_TASKLISTS | Options::ENABLE_STRIKETHROUGH;
    if footnotes_enabled {
        options |= Options::ENABLE_FOOTNOTES;
    }
    let mut output = Projection {
        profile: PROFILE,
        source: source.into(),
        footnotes_enabled,
        visible_text: String::new(),
        segments: vec![],
        footnotes: vec![],
    };
    // One pass builds UTF-8 -> UTF-16 boundaries. Per-event prefix rescans are quadratic.
    let mut offsets = vec![0; source.len() + 1];
    let mut units = 0;
    for (byte, c) in source.char_indices() {
        offsets[byte] = units;
        units += c.len_utf16();
        offsets[byte + c.len_utf8()] = units;
    }
    let mut note_indices = BTreeMap::<String, usize>::new();
    let mut visible_units = 0;
    let mut payload_bytes = 0;
    let mut links = Vec::new();
    for (count, (event, range)) in Parser::new_ext(source, options)
        .into_offset_iter()
        .enumerate()
    {
        if count >= MAX_EVENTS {
            return Err("Markdown 超过节点预算");
        }
        let (kind, text, destination) = match event {
            Event::Text(s) => ("text", s.into_string(), String::new()),
            Event::Code(s) => ("code", s.into_string(), String::new()),
            Event::Html(s) | Event::InlineHtml(s) => {
                ("raw_html_literal", s.into_string(), String::new())
            }
            Event::SoftBreak | Event::HardBreak => ("break", "\n".into(), String::new()),
            Event::Rule => ("rule", "\n".into(), String::new()),
            Event::TaskListMarker(done) => {
                ("task", if done { "☑ " } else { "☐ " }.into(), String::new())
            }
            Event::Start(Tag::Link { dest_url, .. }) => {
                links.push(output.segments.len());
                ("link", String::new(), dest_url.into_string())
            }
            Event::Start(Tag::Image { dest_url, .. }) => {
                ("image_blocked", String::new(), dest_url.into_string())
            }
            Event::Start(Tag::Table(_)) => ("table", String::new(), String::new()),
            Event::Start(Tag::Strikethrough) => ("strikethrough", String::new(), String::new()),
            Event::Start(Tag::FootnoteDefinition(label)) => {
                let next = note_indices.len();
                let i = *note_indices.entry(label.to_string()).or_insert(next);
                while output.footnotes.len() <= i {
                    output.footnotes.push(Footnote {
                        label: label.to_string(),
                        number: i + 1,
                        definition_source_utf8: None,
                        reference_segments: vec![],
                    });
                }
                output.footnotes[i].definition_source_utf8 = Some((range.start, range.end));
                ("footnote_definition", String::new(), label.into_string())
            }
            Event::FootnoteReference(label) => {
                let next = note_indices.len();
                let i = *note_indices.entry(label.to_string()).or_insert(next);
                while output.footnotes.len() <= i {
                    output.footnotes.push(Footnote {
                        label: label.to_string(),
                        number: i + 1,
                        definition_source_utf8: None,
                        reference_segments: vec![],
                    });
                }
                output.footnotes[i]
                    .reference_segments
                    .push(output.segments.len());
                (
                    "footnote_reference",
                    format!("[{}]", i + 1),
                    label.into_string(),
                )
            }
            Event::End(tag) => {
                use pulldown_cmark::TagEnd;
                match tag {
                    TagEnd::Link => {
                        if let Some(index) = links.pop() {
                            output.segments[index].link_label_end_utf16 = Some(visible_units);
                        }
                        continue;
                    }
                    TagEnd::Paragraph
                    | TagEnd::Heading(_)
                    | TagEnd::Item
                    | TagEnd::TableRow
                    | TagEnd::FootnoteDefinition => ("break", "\n".into(), String::new()),
                    TagEnd::TableCell => ("break", "\t".into(), String::new()),
                    _ => continue,
                }
            }
            _ => continue,
        };
        payload_bytes += text.len() + destination.len();
        if payload_bytes > MAX_PAYLOAD_BYTES {
            return Err("Markdown 超过投影内容预算");
        }
        let start = visible_units;
        visible_units += text.encode_utf16().count();
        output.visible_text.push_str(&text);
        output.segments.push(Segment {
            kind: kind.into(),
            source_start_utf8: range.start,
            source_end_utf8: range.end,
            source_start_utf16: offsets[range.start],
            source_end_utf16: offsets[range.end],
            visible_start_utf16: start,
            visible_end_utf16: visible_units,
            text,
            destination,
            link_label_end_utf16: None,
        });
    }
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn projection_preserves_source_coordinates_and_changes_visible_width_explicitly() {
        let source =
            "𠮷 **e\u{301}** &amp; `x` [港口](lingchuang://v1/world/w/continuity/b/entity/e) 👨‍👩‍👧‍👦\0";
        let p = project(source, false).unwrap();
        assert!(p.visible_text.contains("𠮷 e\u{301} & x 港口"));
        let link = p.segments.iter().find(|s| s.kind == "link").unwrap();
        let visible: Vec<_> = p.visible_text.encode_utf16().collect();
        assert_eq!(
            String::from_utf16(
                &visible[link.visible_start_utf16..link.link_label_end_utf16.unwrap()]
            )
            .unwrap(),
            "港口"
        );
        for s in p.segments {
            assert!(
                source.is_char_boundary(s.source_start_utf8)
                    && source.is_char_boundary(s.source_end_utf8)
            );
            assert_eq!(
                crate::utf8_to_utf16(source, s.source_start_utf8).unwrap(),
                s.source_start_utf16
            );
            assert_eq!(
                crate::utf8_to_utf16(source, s.source_end_utf8).unwrap(),
                s.source_end_utf16
            );
            let displayed: Vec<_> = p.visible_text.encode_utf16().collect();
            assert_eq!(
                String::from_utf16(&displayed[s.visible_start_utf16..s.visible_end_utf16]).unwrap(),
                s.text
            );
        }
    }
    #[test]
    fn selected_gfm_and_footnotes_are_separate_and_have_backlinks() {
        let source = "| 名称 |\n| --- |\n| ~~旧名~~ |\n\n- [x] 完成\n\n注[^a]与再注[^a]，未知[^missing]。\n\n[^a]: 说明𠮷";
        let p = project(source, true).unwrap();
        for kind in ["table", "strikethrough", "task"] {
            assert!(p.segments.iter().any(|s| s.kind == kind), "{kind}");
        }
        assert_eq!(p.footnotes.len(), 1);
        assert_eq!(p.footnotes[0].reference_segments.len(), 2);
        assert!(p.footnotes[0].definition_source_utf8.is_some());
        assert!(p.visible_text.contains("[^missing]"));
        assert!(project(source, false).unwrap().footnotes.is_empty());
    }
    #[test]
    fn no_html_execution_images_fetch_or_wiki_resolution_and_budgets_are_bounded() {
        let p = project(
            "<script>alert(1)</script>\n\n![图](https://example.org/a.png) [[同名]]",
            true,
        )
        .unwrap();
        assert!(p.segments.iter().any(|s| s.kind == "raw_html_literal"));
        assert!(p.segments.iter().any(|s| s.kind == "image_blocked"));
        assert!(p.visible_text.contains("[[同名]]"));
        assert!(project(&"a".repeat(MAX_SOURCE_BYTES + 1), false).is_err());
    }
    #[test]
    fn shared_fixture_round_trips_with_independent_extensions() {
        let source = include_str!("../../../../test/fixtures/reading-v1.md");
        for enabled in [false, true] {
            let p = project(source, enabled).unwrap();
            assert_eq!(p.source, source);
            let json = serde_json::to_string(&p).unwrap();
            let decoded: serde_json::Value = serde_json::from_str(&json).unwrap();
            assert_eq!(decoded["source"], source);
            for kind in [
                "table",
                "task",
                "strikethrough",
                "link",
                "raw_html_literal",
                "image_blocked",
            ] {
                assert!(p.segments.iter().any(|s| s.kind == kind), "{kind}");
            }
            assert_eq!(p.footnotes.len(), usize::from(enabled));
        }
        assert!(project(&"*a* ".repeat(MAX_EVENTS), false).is_err());
    }
}
