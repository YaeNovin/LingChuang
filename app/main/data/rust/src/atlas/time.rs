use super::*;
fn assertion_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<Assertion> {
    Ok(Assertion {
        id: r.get(0)?,
        subject_id: r.get(1)?,
        object_id: r.get(2)?,
        key: r.get(3)?,
        value: r.get(4)?,
        span: Span {
            calendar_id: r.get(5)?,
            precision: r.get(6)?,
            start: r.get(7)?,
            end: r.get(8)?,
        },
        source_id: r.get(9)?,
        canon_status: r.get(10)?,
        fact_kind: r.get(11)?,
        author_secret: r.get(12)?,
        revision: r.get(13)?,
    })
}
const A_COLS: &str = "a.id,a.subject_id,coalesce(a.object_id,''),a.key,a.value,coalesce(a.calendar_id,''),a.precision,a.start_day,a.end_day,coalesce(a.source_id,''),a.canon_status,a.fact_kind,a.author_secret,a.revision";
impl Store {
    pub(super) fn atlas_timed_links(
        &self,
        world: &str,
        b: &str,
        center: &str,
        cal: &str,
        day: Option<i64>,
        author: bool,
    ) -> Result<Vec<Assertion>> {
        let frozen = branch(&self.conn, world, b)?;
        let vis = visible_sql(frozen, "e", "a.subject_id");
        let obj = visible_sql(frozen, "o", "a.object_id");
        let src = visible_sql(frozen, "s", "a.source_id");
        let sql = format!(
            "SELECT {A_COLS} FROM temporal_assertions a WHERE a.branch_id=:branch AND (a.subject_id=:center OR a.object_id=:center) AND a.object_id IS NOT NULL AND (:cal='' OR a.calendar_id=:cal) AND (:day IS NULL OR(a.start_day<=:day AND :day<a.end_day)) AND (:author OR(a.canon_status='approved' AND a.author_secret=0)) AND {vis} AND {obj} AND(a.source_id IS NULL OR {src}) ORDER BY a.id LIMIT 201"
        );
        Ok(self.conn.prepare(&sql)?.query_map(rusqlite::named_params!{":branch":b,":center":center,":cal":cal,":day":day,":author":author},assertion_row)?.collect::<rusqlite::Result<_>>()?)
    }
    pub fn atlas_create_calendar(&mut self, world: &str, mut c: Calendar) -> Result<Calendar> {
        c.id = id();
        c.world_id = world.into();
        if !c.valid() {
            return Err(StoreError::Invalid);
        }
        let count: i64 = self.conn.query_row(
            "SELECT count(*) FROM world_calendars WHERE world_id=?1",
            [world],
            |r| r.get(0),
        )?;
        if count >= 32 {
            return Err(StoreError::Invalid);
        }
        self.conn.execute(
            "INSERT INTO world_calendars VALUES(?1,?2,?3)",
            params![c.id, world, encode(&c)?],
        )?;
        Ok(c)
    }
    pub fn atlas_save_date(
        &mut self,
        world: &str,
        b: &str,
        event: &str,
        revision: i64,
        span: Span,
    ) -> Result<()> {
        let e = entity(&self.conn, world, b, event, true)?;
        if e.kind != "event" {
            return Err(StoreError::Invalid);
        }
        check_span(&self.conn, world, &span)?;
        let tx = self.conn.transaction()?;
        let current: Option<i64> = tx
            .query_row(
                "SELECT revision FROM world_dates WHERE branch_id=?1 AND event_id=?2",
                params![b, event],
                |r| r.get(0),
            )
            .optional()?;
        if current.unwrap_or(-1) != revision {
            return Err(StoreError::Conflict);
        }
        tx.execute("INSERT INTO world_dates VALUES(?1,?2,?3,?4,?5,?6,0) ON CONFLICT(branch_id,event_id) DO UPDATE SET calendar_id=excluded.calendar_id,precision=excluded.precision,start_day=excluded.start_day,end_day=excluded.end_day,revision=world_dates.revision+1",params![b,event,crate::world::optional_id(&span.calendar_id),span.precision,span.start,span.end])?;
        tx.commit()?;
        Ok(())
    }
    #[allow(clippy::too_many_arguments)]
    pub fn atlas_timeline(
        &self,
        world: &str,
        b: &str,
        cal: &str,
        from: Option<i64>,
        to: Option<i64>,
        unknown: bool,
        author: bool,
        after: &str,
    ) -> Result<Value> {
        let frozen = branch(&self.conn, world, b)?;
        if !cal.is_empty() {
            calendar(&self.conn, world, cal)?;
        }
        if (from.is_some() && cal.is_empty())
            || from.is_some() != to.is_some()
            || from.zip(to).is_some_and(|(s, e)| s < 0 || e <= s)
        {
            return Err(StoreError::Invalid);
        }
        let v = visible_sql(frozen, "e", "d.event_id");
        // Calendar groups are separate: an unmapped day in one calendar is never compared to another.
        let sql = format!(
            "SELECT d.event_id,coalesce(d.calendar_id,''),d.precision,d.start_day,d.end_day,d.revision FROM world_dates d WHERE d.branch_id=:branch AND (:after='' OR (coalesce(d.calendar_id,''),d.start_day IS NULL,coalesce(d.start_day,0),d.event_id)>(SELECT coalesce(calendar_id,''),start_day IS NULL,coalesce(start_day,0),event_id FROM world_dates WHERE branch_id=:branch AND event_id=:after)) AND {v} AND ((d.precision='unknown' AND :unknown) OR (d.precision<>'unknown' AND (:cal='' OR d.calendar_id=:cal) AND (:from IS NULL OR (d.start_day<:to AND :from<d.end_day)))) ORDER BY coalesce(d.calendar_id,''),d.start_day IS NULL,coalesce(d.start_day,0),d.event_id LIMIT 51"
        );
        let mut rows=self.conn.prepare(&sql)?.query_map(rusqlite::named_params!{":branch":b,":after":after,":author":author,":unknown":unknown,":cal":cal,":from":from,":to":to},|r|Ok((r.get::<_,String>(0)?,Span{calendar_id:r.get(1)?,precision:r.get(2)?,start:r.get(3)?,end:r.get(4)?},r.get::<_,i64>(5)?)))?.collect::<rusqlite::Result<Vec<_>>>()?;
        let more = rows.len() > PAGE;
        rows.truncate(PAGE);
        let mut out = Vec::new();
        for (id, span, revision) in rows {
            let (title, _, _) = entity_summary(&self.conn, world, b, &id, author)?;
            let (start_date, end_date) = span_dates(&self.conn, world, &span)?;
            out.push(json!({"id":id,"title":title,"date_label":span_label(&self.conn,world,&span)?,"start_date":start_date,"end_date":end_date,"span":span,"revision":revision}));
        }
        Ok(
            json!({"items":out,"has_more":more,"next":out.last().and_then(|v|v["id"].as_str()).unwrap_or("")}),
        )
    }
    pub fn atlas_save_assertion(
        &mut self,
        world: &str,
        b: &str,
        mut a: Assertion,
    ) -> Result<Assertion> {
        branch(&self.conn, world, b)?;
        if !a.valid() {
            return Err(StoreError::Invalid);
        }
        check_span(&self.conn, world, &a.span)?;
        for id in [&a.subject_id, &a.object_id, &a.source_id] {
            if !id.is_empty() {
                entity(&self.conn, world, b, id, true)?;
            }
        }
        let tx = self.conn.transaction()?;
        if a.id.is_empty() {
            a.id = id();
            a.revision = 0;
        } else {
            let rev:Option<i64>=tx.query_row("SELECT revision FROM temporal_assertions WHERE id=?1 AND world_id=?2 AND branch_id=?3",params![a.id,world,b],|r|r.get(0)).optional()?;
            if rev != Some(a.revision) {
                return Err(StoreError::Conflict);
            }
            a.revision += 1;
        }
        tx.execute("INSERT INTO temporal_assertions VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16) ON CONFLICT(id) DO UPDATE SET subject_id=excluded.subject_id,object_id=excluded.object_id,key=excluded.key,value=excluded.value,calendar_id=excluded.calendar_id,precision=excluded.precision,start_day=excluded.start_day,end_day=excluded.end_day,source_id=excluded.source_id,canon_status=excluded.canon_status,fact_kind=excluded.fact_kind,author_secret=excluded.author_secret,revision=excluded.revision",params![a.id,world,b,a.subject_id,crate::world::optional_id(&a.object_id),a.key,a.value,crate::world::optional_id(&a.span.calendar_id),a.span.precision,a.span.start,a.span.end,crate::world::optional_id(&a.source_id),a.canon_status,a.fact_kind,a.author_secret,a.revision])?;
        check_budget(&tx)?;
        tx.commit()?;
        Ok(a)
    }
    #[allow(clippy::too_many_arguments)]
    pub fn atlas_assertions(
        &self,
        world: &str,
        b: &str,
        subject: &str,
        cal: &str,
        day: Option<i64>,
        author: bool,
        after: &str,
    ) -> Result<Vec<Assertion>> {
        let frozen = branch(&self.conn, world, b)?;
        if !subject.is_empty() {
            entity(&self.conn, world, b, subject, author)?;
        }
        if !cal.is_empty() {
            calendar(&self.conn, world, cal)?;
        }
        if day.is_some() && cal.is_empty() {
            return Err(StoreError::Invalid);
        }
        let vis = visible_sql(frozen, "e", "a.subject_id");
        let obj = visible_sql(frozen, "o", "a.object_id");
        let src = visible_sql(frozen, "s", "a.source_id");
        let sql = format!(
            "SELECT {A_COLS} FROM temporal_assertions a WHERE a.branch_id=:branch AND a.id>:after AND (:subject='' OR a.subject_id=:subject) AND (:cal='' OR a.calendar_id=:cal) AND (:day IS NULL OR (a.start_day<=:day AND :day<a.end_day)) AND (:author OR(a.canon_status='approved' AND a.author_secret=0)) AND {vis} AND (a.object_id IS NULL OR {obj}) AND (a.source_id IS NULL OR {src}) ORDER BY a.id LIMIT 50"
        );
        Ok(self.conn.prepare(&sql)?.query_map(rusqlite::named_params!{":branch":b,":after":after,":subject":subject,":cal":cal,":day":day,":author":author},assertion_row)?.collect::<rusqlite::Result<_>>()?)
    }
}
pub(super) fn validate(conn: &Connection) -> Result<()> {
    check_budget(conn)?;
    for row in conn
        .prepare(&format!(
            "SELECT {A_COLS},a.world_id,a.branch_id FROM temporal_assertions a"
        ))?
        .query_map([], |r| {
            Ok((
                assertion_row(r)?,
                r.get::<_, String>(14)?,
                r.get::<_, String>(15)?,
            ))
        })?
    {
        let (a, w, b) = row?;
        branch(conn, &w, &b)?;
        if !a.valid() {
            return Err(StoreError::WrongDatabase);
        }
        check_span(conn, &w, &a.span)?;
        for id in [&a.subject_id, &a.object_id, &a.source_id] {
            if !id.is_empty() {
                entity(conn, &w, &b, id, true)?;
            }
        }
    }
    for row in conn.prepare("SELECT b.world_id,d.branch_id,d.event_id,coalesce(d.calendar_id,''),d.precision,d.start_day,d.end_day FROM world_dates d JOIN world_branches b ON b.id=d.branch_id")?.query_map([],|r|Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?,r.get::<_,String>(2)?,Span{calendar_id:r.get(3)?,precision:r.get(4)?,start:r.get(5)?,end:r.get(6)?})))?{
        let(w,b,e,s)=row?;if entity(conn,&w,&b,&e,true)?.kind!="event"{return Err(StoreError::WrongDatabase)}check_span(conn,&w,&s)?;
    }
    Ok(())
}
pub(super) fn check_budget(conn: &Connection) -> Result<()> {
    let bad:bool=conn.query_row("SELECT EXISTS(SELECT 1 FROM temporal_assertions GROUP BY branch_id HAVING count(*)>25000 UNION ALL SELECT count(*) FROM temporal_assertions HAVING coalesce(sum(length(CAST(key AS BLOB))+length(CAST(value AS BLOB))),0)>33554432)",[],|r|r.get(0))?;
    if bad {
        return Err(StoreError::Invalid);
    }
    Ok(())
}
