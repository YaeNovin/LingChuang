use super::*;
/// Closed, versioned command set for Kotlin; never accepts SQL or executable expressions.
#[derive(Debug, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum Request {
    Entities {
        world: String,
        branch: String,
        author: bool,
        after: String,
    },
    Overview {
        world: String,
    },
    CalendarCreate {
        world: String,
        calendar: Calendar,
    },
    DateOrdinal {
        world: String,
        calendar: String,
        date: lingchuang_world::atlas::Date,
    },
    DateConvert {
        world: String,
        calendar: String,
        target: String,
        date: lingchuang_world::atlas::Date,
    },
    DateSave {
        world: String,
        branch: String,
        event: String,
        revision: i64,
        span: Span,
    },
    Timeline {
        world: String,
        branch: String,
        calendar: String,
        from: Option<i64>,
        to: Option<i64>,
        unknown: bool,
        author: bool,
        after: String,
    },
    AssertionSave {
        world: String,
        branch: String,
        assertion: Assertion,
    },
    Assertions {
        world: String,
        branch: String,
        subject: String,
        calendar: String,
        day: Option<i64>,
        author: bool,
        after: String,
    },
    AssertionDelete {
        world: String,
        branch: String,
        id: String,
        revision: i64,
    },
    Fork {
        world: String,
        parent: String,
        title: String,
    },
    Entity {
        world: String,
        branch: String,
        id: String,
        author: bool,
    },
    Graph {
        world: String,
        branch: String,
        center: String,
        filter: String,
        calendar: String,
        day: Option<i64>,
        author: bool,
    },
    Checks {
        world: String,
        branch: String,
        author: bool,
        after: String,
    },
    Map {
        world: String,
        branch: String,
        id: String,
        author: bool,
        after: String,
    },
    Layer {
        world: String,
        map: String,
        id: String,
        title: String,
        visible: bool,
    },
    Marker {
        world: String,
        branch: String,
        map: String,
        layer: String,
        entity: String,
        x: f64,
        y: f64,
    },
    MarkerDelete {
        world: String,
        map: String,
        id: String,
    },
    MapDelete {
        world: String,
        map: String,
        revision: i64,
    },
    Viewport {
        world: String,
        map: String,
        revision: i64,
        viewport: Viewport,
    },
}
impl Store {
    pub fn atlas_command(&mut self, raw: &str) -> Result<String> {
        if raw.len() > 65536 {
            return Err(StoreError::Invalid);
        }
        let v = match decode::<Request>(raw)? {
            Request::Entities {
                world,
                branch,
                author,
                after,
            } => self.atlas_entities(&world, &branch, author, &after)?,
            Request::Overview { world } => self.atlas_overview(&world)?,
            Request::CalendarCreate { world, calendar } => {
                json!(self.atlas_create_calendar(&world, calendar)?)
            }
            Request::DateOrdinal {
                world,
                calendar: c,
                date,
            } => {
                json!({"day":calendar(&self.conn,&world,&c)?.ordinal(date).ok_or(StoreError::Invalid)?})
            }
            Request::DateConvert {
                world,
                calendar: c,
                target,
                date,
            } => {
                json!({"date":calendar(&self.conn,&world,&c)?.convert(date,&calendar(&self.conn,&world,&target)?)})
            }
            Request::DateSave {
                world,
                branch,
                event,
                revision,
                span,
            } => {
                self.atlas_save_date(&world, &branch, &event, revision, span)?;
                json!({"saved":true})
            }
            Request::Timeline {
                world,
                branch,
                calendar,
                from,
                to,
                unknown,
                author,
                after,
            } => self.atlas_timeline(
                &world, &branch, &calendar, from, to, unknown, author, &after,
            )?,
            Request::AssertionSave {
                world,
                branch,
                assertion,
            } => json!(self.atlas_save_assertion(&world, &branch, assertion)?),
            Request::Assertions {
                world,
                branch,
                subject,
                calendar,
                day,
                author,
                after,
            } => {
                let mut rows = Vec::new();
                for a in self
                    .atlas_assertions(&world, &branch, &subject, &calendar, day, author, &after)?
                {
                    let mut v = serde_json::to_value(&a).map_err(|_| StoreError::Invalid)?;
                    v["date_label"] = json!(span_label(&self.conn, &world, &a.span)?);
                    let (s, e) = span_dates(&self.conn, &world, &a.span)?;
                    v["start_date"] = json!(s);
                    v["end_date"] = json!(e);
                    for (field, id) in [
                        ("subject_title", &a.subject_id),
                        ("object_title", &a.object_id),
                        ("source_title", &a.source_id),
                    ] {
                        v[field] = json!(if id.is_empty() {
                            String::new()
                        } else {
                            entity_summary(&self.conn, &world, &branch, id, author)?.0
                        });
                    }
                    rows.push(v);
                }
                json!(rows)
            }
            Request::AssertionDelete {
                world,
                branch: b,
                id,
                revision,
            } => {
                branch(&self.conn, &world, &b)?;
                if self.conn.execute("DELETE FROM temporal_assertions WHERE id=?1 AND branch_id=?2 AND world_id=?3 AND revision=?4",params![id,b,world,revision])?!=1{return Err(StoreError::Conflict)}
                json!({"deleted":true})
            }
            Request::Fork {
                world,
                parent,
                title,
            } => json!({"id":self.atlas_fork(&world,&parent,&title)?}),
            Request::Entity {
                world,
                branch,
                id,
                author,
            } => self.atlas_entity(&world, &branch, &id, author)?,
            Request::Graph {
                world,
                branch,
                center,
                filter,
                calendar,
                day,
                author,
            } => self.atlas_graph(&world, &branch, &center, &filter, &calendar, day, author)?,
            Request::Checks {
                world,
                branch,
                author,
                after,
            } => self.atlas_checks(&world, &branch, author, &after)?,
            Request::Map {
                world,
                branch,
                id,
                author,
                after,
            } => self.atlas_map(&world, &branch, &id, author, &after)?,
            Request::Layer {
                world,
                map,
                id,
                title,
                visible,
            } => json!({"id":self.atlas_layer(&world,&map,&id,&title,visible)?}),
            Request::Marker {
                world,
                branch,
                map,
                layer,
                entity,
                x,
                y,
            } => json!({"id":self.atlas_marker(&world,&branch,&map,&layer,&entity,x,y)?}),
            Request::MarkerDelete { world, map, id } => {
                if self.conn.execute("DELETE FROM map_markers WHERE id=?1 AND map_id=?2 AND EXISTS(SELECT 1 FROM world_maps WHERE id=?2 AND world_id=?3)",params![id,map,world])?!=1{return Err(StoreError::NotFound)}
                json!({"deleted":true})
            }
            Request::MapDelete {
                world,
                map,
                revision,
            } => {
                let tx = self.conn.transaction()?;
                let current: Option<i64> = tx
                    .query_row(
                        "SELECT revision FROM world_maps WHERE world_id=?1 AND id=?2",
                        params![world, map],
                        |r| r.get(0),
                    )
                    .optional()?;
                if current != Some(revision) {
                    return Err(StoreError::Conflict);
                }
                tx.execute("DELETE FROM map_markers WHERE map_id=?1", [&map])?;
                tx.execute("DELETE FROM map_layers WHERE map_id=?1", [&map])?;
                tx.execute("DELETE FROM world_maps WHERE id=?1", [map])?;
                tx.commit()?;
                json!({"deleted":true})
            }
            Request::Viewport {
                world,
                map,
                revision,
                viewport,
            } => {
                self.atlas_viewport(&world, &map, revision, viewport)?;
                json!({"saved":true})
            }
        };
        encode(&v)
    }
}
