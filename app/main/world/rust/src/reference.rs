//! L01 identities and matching contracts. A name match never becomes a stored link.
use crate::Entity;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Target {
    pub world_id: String,
    pub continuity_id: String,
    pub entity_id: String,
}

impl Target {
    pub fn uri(&self) -> Option<String> {
        [self.world_id.as_str(), &self.continuity_id, &self.entity_id]
            .into_iter()
            .all(valid_id)
            .then(|| {
                format!(
                    "lingchuang://v1/world/{}/continuity/{}/entity/{}",
                    self.world_id, self.continuity_id, self.entity_id
                )
            })
    }
    pub fn parse(uri: &str) -> Option<Self> {
        if uri.len() > 450 {
            return None;
        }
        let parts: Vec<_> = uri
            .strip_prefix("lingchuang://v1/world/")?
            .split('/')
            .collect();
        if parts.len() != 5 || parts[1] != "continuity" || parts[3] != "entity" {
            return None;
        }
        let target = Self {
            world_id: parts[0].into(),
            continuity_id: parts[2].into(),
            entity_id: parts[4].into(),
        };
        (target.uri()?.as_str() == uri).then_some(target)
    }
}

/// A return location is valid only for the exact route, source revision and whole graphemes.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReturnAnchor {
    pub route_token: u64,
    pub source_id: String,
    pub revision: i64,
    pub start_utf16: usize,
    pub end_utf16: usize,
    pub item_index: u32,
    pub scroll_offset_px: u32,
}
impl ReturnAnchor {
    pub fn valid_for(
        &self,
        route_token: u64,
        source_id: &str,
        revision: i64,
        source: &str,
    ) -> bool {
        self.route_token == route_token
            && self.source_id == source_id
            && self.revision == revision
            && revision >= 0
            && valid_id(source_id)
            && self.start_utf16 <= self.end_utf16
            && lingchuang_text::replace(source, self.start_utf16, self.end_utf16, "").is_ok()
    }
}
fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 128
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_:-".contains(&b))
}

/// Input is a bounded page from a scoped repository, not the full world graph.
/// Callers must continue pagination when a page has no visible matches.
pub fn name_candidates<'a>(
    page: &'a [Entity],
    target_scope: &Target,
    query: &str,
    author: bool,
) -> Vec<&'a Entity> {
    let query = lingchuang_text::nfc(query);
    if query.is_empty() || query.chars().count() > 256 || page.len() > 50 {
        return Vec::new();
    }
    page.iter()
        .filter(|e| {
            e.world_id == target_scope.world_id
                && e.continuity_id == target_scope.continuity_id
                && !e.trashed
                && (author || (e.canon_status == "approved" && !e.author_secret))
                && std::iter::once(&e.title)
                    .chain(&e.aliases)
                    .any(|name| lingchuang_text::nfc(name) == query)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn entity(id: &str) -> Entity {
        Entity {
            id: id.into(),
            world_id: "w".into(),
            continuity_id: "continuity:w".into(),
            kind: "person".into(),
            title: "同名".into(),
            body: String::new(),
            summary: String::new(),
            aliases: vec!["cafe\u{301}".into()],
            tags: vec![],
            fields_json: "{}".into(),
            template_version: 1,
            revision: 1,
            canon_status: "approved".into(),
            fact_kind: "fact".into(),
            author_secret: false,
            trashed: false,
        }
    }
    #[test]
    fn strict_uri_roundtrip_rejects_ambiguous_or_external_forms() {
        let t = Target {
            world_id: "w".into(),
            continuity_id: "continuity:w".into(),
            entity_id: "e".into(),
        };
        assert_eq!(Target::parse(&t.uri().unwrap()), Some(t));
        for uri in [
            "https://example.com",
            "lingchuang://v2/world/w/continuity/b/entity/e",
            "lingchuang://v1/world/w/continuity/b/entity/e?author=true",
            "lingchuang://v1/world/w/continuity/b/entity/%65",
            "lingchuang://v1/world/w/continuity/b/entity/../e",
        ] {
            assert!(Target::parse(uri).is_none(), "{uri}");
        }
    }
    #[test]
    fn homonyms_visibility_aliases_and_continuities_remain_distinct() {
        let t = Target {
            world_id: "w".into(),
            continuity_id: "continuity:w".into(),
            entity_id: "".into(),
        };
        let a = entity("a");
        let b = entity("b");
        let mut hidden = entity("hidden");
        hidden.author_secret = true;
        let mut foreign = entity("foreign");
        foreign.world_id = "other".into();
        let mut branch = entity("branch");
        branch.continuity_id = "branch".into();
        let page = vec![hidden, foreign, branch, a, b];
        assert_eq!(
            name_candidates(&page, &t, "同名", false)
                .iter()
                .map(|e| e.id.as_str())
                .collect::<Vec<_>>(),
            vec!["a", "b"]
        );
        assert_eq!(name_candidates(&page, &t, "café", false).len(), 2);
        assert_eq!(name_candidates(&page, &t, "同名", true).len(), 3);
    }
    #[test]
    fn return_anchor_rejects_stale_routes_revisions_and_split_graphemes() {
        let mut a = ReturnAnchor {
            route_token: 7,
            source_id: "chapter:1".into(),
            revision: 3,
            start_utf16: 2,
            end_utf16: 4,
            item_index: 2,
            scroll_offset_px: 15,
        };
        let text = "𠮷e\u{301}👨‍👩‍👧‍👦";
        assert!(a.valid_for(7, "chapter:1", 3, text));
        assert!(!a.valid_for(8, "chapter:1", 3, text));
        assert!(!a.valid_for(7, "chapter:1", 4, text));
        assert!(!a.valid_for(7, "chapter:2", 3, text));
        for range in [(1, 2), (2, 3), (5, 6), (9, 8), (100, 100)] {
            a.start_utf16 = range.0;
            a.end_utf16 = range.1;
            assert!(!a.valid_for(7, "chapter:1", 3, text));
        }
    }
}
