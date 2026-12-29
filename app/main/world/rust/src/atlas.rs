//! Calendar coordinates and bounded view contracts. Dates are not wall-clock timestamps.
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Calendar {
    pub id: String,
    pub world_id: String,
    pub title: String,
    pub era: String,
    pub months: Vec<u16>,
    pub leap_every: u16,
    /// One-based month receiving one extra day in leap years.
    pub leap_month: u16,
    /// Explicit mapping to a world-local day axis; None means not convertible.
    pub epoch_day: Option<i64>,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Date {
    pub year: i32,
    pub month: u16,
    pub day: u16,
}
impl Calendar {
    pub fn valid(&self) -> bool {
        !self.title.trim().is_empty()
            && self.title.len() <= 256
            && !self.era.trim().is_empty()
            && self.era.len() <= 256
            && (1..=24).contains(&self.months.len())
            && self.months.iter().all(|d| (1..=1000).contains(d))
            && (self.leap_every == 0 && self.leap_month == 0
                || (2..=1000).contains(&self.leap_every)
                    && (1..=self.months.len() as u16).contains(&self.leap_month))
            && self
                .epoch_day
                .is_none_or(|d| d.abs_diff(0) <= 1_000_000_000_000)
    }
    pub fn ordinal(&self, date: Date) -> Option<i64> {
        if !self.valid()
            || !(1..=1_000_000).contains(&date.year)
            || date.month == 0
            || date.month as usize > self.months.len()
        {
            return None;
        }
        let leap = self.leap_every != 0 && date.year % i32::from(self.leap_every) == 0;
        let days =
            self.months[date.month as usize - 1] + u16::from(leap && date.month == self.leap_month);
        if date.day == 0 || date.day > days {
            return None;
        }
        let years = i64::from(date.year - 1);
        let previous_leaps = if self.leap_every == 0 {
            0
        } else {
            years / i64::from(self.leap_every)
        };
        let months: i64 = self
            .months
            .iter()
            .take(date.month as usize - 1)
            .map(|d| i64::from(*d))
            .sum();
        Some(
            years * self.months.iter().map(|d| i64::from(*d)).sum::<i64>()
                + previous_leaps
                + months
                + i64::from(leap && date.month > self.leap_month)
                + i64::from(date.day - 1),
        )
    }
    pub fn date(&self, ordinal: i64) -> Option<Date> {
        if !self.valid() || ordinal < 0 {
            return None;
        }
        let mut low = 1;
        let mut high = 1_000_001;
        while low + 1 < high {
            let mid = (low + high) / 2;
            if self.ordinal(Date {
                year: mid,
                month: 1,
                day: 1,
            })? <= ordinal
            {
                low = mid;
            } else {
                high = mid;
            }
        }
        let mut rest = ordinal
            - self.ordinal(Date {
                year: low,
                month: 1,
                day: 1,
            })?;
        for (i, days) in self.months.iter().enumerate() {
            let days = i64::from(*days)
                + i64::from(
                    self.leap_every != 0
                        && low % i32::from(self.leap_every) == 0
                        && i + 1 == self.leap_month as usize,
                );
            if rest < days {
                return Some(Date {
                    year: low,
                    month: i as u16 + 1,
                    day: rest as u16 + 1,
                });
            }
            rest -= days;
        }
        None
    }
    pub fn convert(&self, date: Date, target: &Self) -> Option<Date> {
        if self.world_id != target.world_id {
            return None;
        }
        target.date(
            self.ordinal(date)?
                .checked_add(self.epoch_day?)?
                .checked_sub(target.epoch_day?)?,
        )
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Span {
    pub calendar_id: String,
    pub precision: String,
    pub start: Option<i64>,
    pub end: Option<i64>,
}
impl Span {
    pub fn valid(&self) -> bool {
        match self.precision.as_str() {
            "unknown" => self.start.is_none() && self.end.is_none(),
            "exact" | "approximate" => {
                !self.calendar_id.is_empty()
                    && self
                        .start
                        .zip(self.end)
                        .is_some_and(|(s, e)| s >= 0 && e > s && e <= 24_001_000_000)
            }
            _ => false,
        }
    }
    pub fn overlaps(&self, other: &Self) -> bool {
        self.calendar_id == other.calendar_id
            && self
                .start
                .zip(self.end)
                .zip(other.start.zip(other.end))
                .is_some_and(|((a, b), (c, d))| a < d && c < b)
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Assertion {
    #[serde(default)]
    pub id: String,
    pub subject_id: String,
    #[serde(default)]
    pub object_id: String,
    pub key: String,
    pub value: String,
    pub span: Span,
    #[serde(default)]
    pub source_id: String,
    pub canon_status: String,
    pub fact_kind: String,
    pub author_secret: bool,
    #[serde(default)]
    pub revision: i64,
}
impl Assertion {
    pub fn valid(&self) -> bool {
        self.span.valid()
            && !self.subject_id.is_empty()
            && !self.key.trim().is_empty()
            && self.key.len() <= 256
            && !self.value.trim().is_empty()
            && self.value.len() <= 4096
            && self.revision >= 0
            && matches!(self.canon_status.as_str(), "approved" | "draft")
            && matches!(self.fact_kind.as_str(), "fact" | "rumor")
    }
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Viewport {
    pub x: f64,
    pub y: f64,
    pub zoom: f64,
    pub rotation: i32,
}
impl Default for Viewport {
    fn default() -> Self {
        Self {
            x: 0.5,
            y: 0.5,
            zoom: 1.0,
            rotation: 0,
        }
    }
}
impl Viewport {
    pub fn valid(&self) -> bool {
        self.x.is_finite()
            && self.y.is_finite()
            && (0.0..=1.0).contains(&self.x)
            && (0.0..=1.0).contains(&self.y)
            && self.zoom.is_finite()
            && (1.0..=32.0).contains(&self.zoom)
            && matches!(self.rotation, 0 | 90 | 180 | 270)
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Issue {
    pub rule: String,
    pub severity: String,
    pub subject_id: String,
    pub source_id: String,
    pub detail: String,
    pub span: Span,
    pub date_label: String,
}

#[cfg(test)]
mod tests {
    use super::*;
    fn cal() -> Calendar {
        Calendar {
            id: "a".into(),
            world_id: "w".into(),
            title: "星历".into(),
            era: "开元".into(),
            months: vec![30; 12],
            leap_every: 4,
            leap_month: 12,
            epoch_day: Some(0),
        }
    }
    #[test]
    fn custom_dates_and_explicit_conversion() {
        let a = cal();
        let mut b = cal();
        b.id = "b".into();
        b.months = vec![36; 10];
        b.leap_every = 0;
        b.leap_month = 0;
        for n in [0, 359, 360, 1439, 1440, 1441, 1000000] {
            assert_eq!(a.ordinal(a.date(n).unwrap()), Some(n));
        }
        assert!(
            a.ordinal(Date {
                year: 3,
                month: 12,
                day: 31
            })
            .is_none()
        );
        assert!(
            a.ordinal(Date {
                year: 4,
                month: 12,
                day: 31
            })
            .is_some()
        );
        let day = Date {
            year: 5,
            month: 1,
            day: 1,
        };
        assert_eq!(b.ordinal(a.convert(day, &b).unwrap()), a.ordinal(day));
        b.epoch_day = None;
        assert!(a.convert(day, &b).is_none());
        b.world_id = "other".into();
        assert!(a.convert(day, &b).is_none());
        assert!(a.date(-1).is_none());
        assert!(a.date(i64::MAX).is_none());
    }
    #[test]
    fn ranges_and_viewport_are_explicit() {
        let a = Span {
            calendar_id: "a".into(),
            precision: "exact".into(),
            start: Some(1),
            end: Some(3),
        };
        let mut b = a.clone();
        b.start = Some(3);
        b.end = Some(4);
        assert!(!a.overlaps(&b));
        b.start = Some(2);
        assert!(a.overlaps(&b));
        b.calendar_id = "b".into();
        assert!(!a.overlaps(&b));
        assert!(
            Span {
                calendar_id: "".into(),
                precision: "unknown".into(),
                start: None,
                end: None
            }
            .valid()
        );
        assert!(
            !Viewport {
                x: f64::NAN,
                ..Viewport::default()
            }
            .valid()
        );
    }
}
