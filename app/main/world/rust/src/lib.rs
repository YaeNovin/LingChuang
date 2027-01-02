//! World domain contracts. No database, Android, or model access.
use serde::{Deserialize, Serialize};
pub mod reference;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Book {
    pub id: String,
    pub project_id: String,
    pub title: String,
    pub world_id: String,
    pub continuity_id: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Entity {
    pub id: String,
    pub world_id: String,
    pub continuity_id: String,
    pub kind: String,
    pub title: String,
    pub body: String,
    pub summary: String,
    pub aliases: Vec<String>,
    pub tags: Vec<String>,
    pub fields_json: String,
    pub template_version: i64,
    pub revision: i64,
    pub canon_status: String,
    pub fact_kind: String,
    pub author_secret: bool,
    pub trashed: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FieldDefinition {
    pub key: String,
    pub label: String,
    pub value_type: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Template {
    pub kind: String,
    pub label: String,
    pub version: i64,
    pub fields: Vec<FieldDefinition>,
}
pub fn canonical_kind(kind: &str) -> &str {
    match kind {
        "人物" => "person",
        "地点" => "place",
        "组织" => "organization",
        "家族" => "family",
        "物品" => "item",
        "种族" | "种族/物种" => "species",
        "事件" => "event",
        "设定" | "规则/体系" => "rule",
        "文化/语言" => "culture",
        "资料/便签" => "note",
        other => other,
    }
}
pub fn templates() -> Vec<Template> {
    [
        (
            "person",
            "人物",
            vec![
                ("age", "年龄", "number"),
                ("occupation", "身份", "text"),
                ("alive", "在世", "boolean"),
                ("affiliation", "所属组织 ID", "entity"),
            ],
        ),
        (
            "place",
            "地点",
            vec![("region", "区域", "text"), ("population", "人口", "number")],
        ),
        (
            "organization",
            "组织",
            vec![
                ("purpose", "宗旨", "text"),
                ("leader", "负责人 ID", "entity"),
            ],
        ),
        ("family", "家族", vec![("origin", "起源", "text")]),
        ("item", "物品", vec![("owner", "持有者 ID", "entity")]),
        ("species", "种族/物种", vec![("habitat", "栖息地", "text")]),
        ("event", "事件", vec![("outcome", "结果", "text")]),
        ("rule", "规则/体系", vec![("constraints", "约束", "text")]),
        ("culture", "文化/语言", vec![("custom", "习俗", "text")]),
        ("note", "资料/便签", vec![("source", "出处", "text")]),
    ]
    .into_iter()
    .map(|(kind, label, fields)| Template {
        kind: kind.into(),
        label: label.into(),
        version: 1,
        fields: fields
            .into_iter()
            .map(|(key, label, value_type)| FieldDefinition {
                key: key.into(),
                label: label.into(),
                value_type: value_type.into(),
            })
            .collect(),
    })
    .collect()
}
/// Reject unknown schema versions/keys and mistyped values before persistence.
pub fn validate_entity(entity: &Entity) -> bool {
    let Some(template) = templates().into_iter().find(|t| t.kind == entity.kind) else {
        return false;
    };
    if entity.template_version != template.version
        || entity.title.trim().is_empty()
        || entity.title.len() > 1024
        || entity.body.len() > 2_000_000
        || entity.summary.len() > 8192
        || entity.fields_json.len() > 32768
        || !matches!(entity.canon_status.as_str(), "approved" | "draft")
        || !matches!(entity.fact_kind.as_str(), "fact" | "rumor")
    {
        return false;
    }
    for values in [&entity.aliases, &entity.tags] {
        if values.len() > 32
            || values
                .iter()
                .any(|s| s.trim().is_empty() || s.len() > 256 || s.contains('\0'))
        {
            return false;
        }
    }
    let Ok(serde_json::Value::Object(fields)) = serde_json::from_str(&entity.fields_json) else {
        return false;
    };
    fields.iter().all(|(key, value)| {
        template
            .fields
            .iter()
            .find(|f| &f.key == key)
            .is_some_and(|definition| match definition.value_type.as_str() {
                "number" => value.is_number(),
                "boolean" => value.is_boolean(),
                "text" => value.as_str().is_some_and(|s| s.len() <= 4096),
                "entity" => value
                    .as_str()
                    .is_some_and(|s| !s.is_empty() && s.len() <= 128),
                _ => false,
            })
    })
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RelationType {
    pub id: String,
    pub world_id: String,
    pub label: String,
    pub inverse_label: String,
    pub directed: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Relation {
    pub id: String,
    pub world_id: String,
    pub continuity_id: String,
    pub from_id: String,
    pub to_id: String,
    pub type_id: String,
    pub from_title: String,
    pub to_title: String,
    pub label: String,
    pub inverse_label: String,
    pub directed: bool,
    pub source_id: String,
    pub note: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct WorldEvent {
    pub entity_id: String,
    pub world_id: String,
    pub continuity_id: String,
    pub title: String,
    pub date_label: String,
    pub precision: String,
    pub chronology: Option<i64>,
    pub place_id: String,
    pub source_id: String,
    pub participants: Vec<String>,
    pub predecessors: Vec<String>,
}
pub fn validate_event(event: &WorldEvent) -> bool {
    event.date_label.len() <= 1024
        && event.participants.len() <= 64
        && event.predecessors.len() <= 64
        && match event.precision.as_str() {
            "unknown" => event.chronology.is_none(),
            "approximate" | "exact" => !event.date_label.trim().is_empty(),
            _ => false,
        }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Revision {
    pub revision: i64,
    pub saved_ms: i64,
    pub title: String,
}
pub mod atlas;
