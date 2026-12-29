use super::*;
impl Store {
    /// Advisory consistency checks over one bounded page, never a proof of fictional truth.
    pub fn atlas_checks(&self, world: &str, b: &str, author: bool, after: &str) -> Result<Value> {
        let rows = self.atlas_assertions(world, b, "", "", None, author, after)?;
        let mut issues = Vec::new();
        for a in &rows {
            if a.span.precision == "unknown" {
                issues.push(Issue {
                    rule: "unknown_interval".into(),
                    severity: "info".into(),
                    subject_id: a.subject_id.clone(),
                    source_id: a.id.clone(),
                    detail: "有效时间未知，不能证明它与其它时期相同或相异".into(),
                    span: a.span.clone(),
                    date_label: span_label(&self.conn, world, &a.span)?,
                });
                continue;
            }
            if a.source_id.is_empty() {
                issues.push(Issue {
                    rule: "missing_source".into(),
                    severity: "info".into(),
                    subject_id: a.subject_id.clone(),
                    source_id: a.id.clone(),
                    detail: format!("{} 尚未填写资料来源", a.key),
                    span: a.span.clone(),
                    date_label: span_label(&self.conn, world, &a.span)?,
                });
            }
            // Filter conflicting peers before LIMIT, so late conflicts are not hidden by earlier history.
            let frozen = branch(&self.conn, world, b)?;
            let subj = visible_sql(frozen, "s", "p.subject_id");
            let obj = visible_sql(frozen, "o", "p.object_id");
            let src = visible_sql(frozen, "r", "p.source_id");
            let sql = format!(
                "SELECT p.id,p.precision,p.fact_kind FROM temporal_assertions p WHERE p.branch_id=:branch AND p.subject_id=:subject AND p.calendar_id=:cal AND p.key=:key AND coalesce(p.object_id,'')=:object AND p.id>:id AND p.value<>:value AND p.start_day<:end AND :start<p.end_day AND (:author OR(p.canon_status='approved' AND p.author_secret=0)) AND {subj} AND(p.object_id IS NULL OR {obj}) AND(p.source_id IS NULL OR {src}) ORDER BY p.id LIMIT 4"
            );
            let peers=self.conn.prepare(&sql)?.query_map(rusqlite::named_params!{":branch":b,":subject":a.subject_id,":cal":a.span.calendar_id,":key":a.key,":object":a.object_id,":id":a.id,":value":a.value,":start":a.span.start,":end":a.span.end,":author":author},|r|Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?,r.get::<_,String>(2)?)))?.collect::<rusqlite::Result<Vec<_>>>()?;
            for (other, precision, fact_kind) in peers {
                let certain = a.span.precision == "exact"
                    && precision == "exact"
                    && a.fact_kind == "fact"
                    && fact_kind == "fact";
                issues.push(Issue{rule:"overlapping_values".into(),severity:if certain{"warning"}else{"hint"}.into(),subject_id:a.subject_id.clone(),source_id:a.id.clone(),span:a.span.clone(),date_label:span_label(&self.conn,world,&a.span)?,detail:format!("{}：{}；同历法区间重叠且值不同，对照记录 {}。需检查是否允许并存、传闻或时间不确定",a.key,span_label(&self.conn,world,&a.span)?,other)});
            }
        }
        let truncated = issues.len() > 200;
        issues.truncate(200);
        Ok(
            json!({"items":issues,"next":rows.last().map(|a|a.id.as_str()).unwrap_or(""),"has_more":rows.len()==PAGE,"truncated":truncated,"scope":"当前页最多50条状态；每条最多4个冲突提示；不是全世界一致性证明","ai_used":false}),
        )
    }
}
