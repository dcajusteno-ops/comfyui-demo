use std::collections::{BTreeMap, BTreeSet};
use std::time::{SystemTime, UNIX_EPOCH};

use chrono::{DateTime, Local, NaiveDate, Utc};

use crate::gallery::{extract_date_key, GalleryImage};
use crate::types::{ImageTagsMap, Tag};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StatisticsSummary {
    pub total_count: usize,
    pub today_count: usize,
    pub total_size: i64,
    pub by_date: BTreeMap<String, usize>,
    pub by_tag: BTreeMap<String, usize>,
    pub active_days: usize,
    pub longest_streak: usize,
    pub current_streak: usize,
    pub first_date: String,
    pub last_date: String,
}

fn mod_time_to_system_time(mod_time: &str) -> Option<SystemTime> {
    DateTime::parse_from_rfc3339(mod_time)
        .ok()
        .map(|value| value.with_timezone(&Utc).into())
}

fn group_key(day_key: &str, mod_time: SystemTime, period: &str) -> String {
    if let Ok(date) = NaiveDate::parse_from_str(day_key, "%Y-%m-%d") {
        return match period {
            "year" => date.format("%Y").to_string(),
            "day" => date.format("%Y-%m-%d").to_string(),
            _ => date.format("%Y-%m").to_string(),
        };
    }
    let local: DateTime<Local> = mod_time.into();
    match period {
        "year" => local.format("%Y").to_string(),
        "day" => local.format("%Y-%m-%d").to_string(),
        _ => local.format("%Y-%m").to_string(),
    }
}

/// Aggregates the gallery index into the counters shown on the 数据视界 screen.
/// Mirrors Go `GetStatistics` (`byDate` grouping by day/month/year, `byTag` counted from
/// image-tags) and adds the streak/active-day summary used by the dashboard cards.
pub fn compute_statistics(
    images: &[GalleryImage],
    tags: &[Tag],
    image_tags: &ImageTagsMap,
    period: &str,
) -> StatisticsSummary {
    let mut summary = StatisticsSummary::default();
    let today = Local::now().date_naive().format("%Y-%m-%d").to_string();
    let mut tag_names: BTreeMap<&str, &str> = BTreeMap::new();
    for tag in tags {
        tag_names.insert(tag.id.as_str(), tag.name.as_str());
    }
    let mut day_counts: BTreeMap<String, usize> = BTreeMap::new();

    for image in images {
        summary.total_count += 1;
        summary.total_size += image.size.max(0);
        let mod_time = mod_time_to_system_time(&image.mod_time).unwrap_or(UNIX_EPOCH);
        let mut date_str = extract_date_key(&image.rel_path, mod_time);
        if date_str.trim().is_empty() {
            let local: DateTime<Local> = mod_time.into();
            date_str = local.format("%Y-%m-%d").to_string();
        }
        if date_str == today {
            summary.today_count += 1;
        }
        *day_counts.entry(date_str.clone()).or_insert(0) += 1;
        let key = group_key(&date_str, mod_time, period);
        *summary.by_date.entry(key).or_insert(0) += 1;

        if let Some(tag_ids) = image_tags.get(&image.rel_path) {
            for tag_id in tag_ids {
                if let Some(name) = tag_names.get(tag_id.as_str()) {
                    if !name.trim().is_empty() {
                        *summary.by_tag.entry((*name).to_owned()).or_insert(0) += 1;
                    }
                }
            }
        }
    }

    summary.active_days = day_counts.len();
    if let Some((first, _)) = day_counts.iter().next() {
        summary.first_date = first.clone();
    }
    if let Some((last, _)) = day_counts.iter().next_back() {
        summary.last_date = last.clone();
    }
    let days: BTreeSet<NaiveDate> = day_counts
        .keys()
        .filter_map(|key| NaiveDate::parse_from_str(key, "%Y-%m-%d").ok())
        .collect();
    let mut longest = 0usize;
    let mut run = 0usize;
    let mut previous: Option<NaiveDate> = None;
    for day in &days {
        if let Some(prev) = previous {
            if (*day - prev).num_days() == 1 {
                run += 1;
            } else {
                run = 1;
            }
        } else {
            run = 1;
        }
        longest = longest.max(run);
        previous = Some(*day);
    }
    summary.longest_streak = longest;
    let mut current = 0usize;
    let mut cursor: Option<NaiveDate> = None;
    for day in days.iter().rev() {
        if let Some(next) = cursor {
            if (next - *day).num_days() == 1 {
                current += 1;
            } else {
                break;
            }
        } else {
            current = 1;
        }
        cursor = Some(*day);
    }
    summary.current_streak = current;
    summary
}

#[cfg(test)]
mod tests {
    use super::*;

    fn image(rel_path: &str, size: i64, mod_time: &str) -> GalleryImage {
        GalleryImage {
            name: rel_path.rsplit('/').next().unwrap_or(rel_path).to_owned(),
            rel_path: rel_path.to_owned(),
            mod_time: mod_time.to_owned(),
            size,
            ..GalleryImage::default()
        }
    }

    #[test]
    fn aggregates_by_day_month_year_and_tags() {
        let images = vec![
            image("output/2026-12-20/a.png", 100, "2026-12-20T10:00:00Z"),
            image("output/2026-12-21/b.png", 250, "2026-12-21T10:00:00Z"),
            image("output/2026-12-21/c.png", 400, "2026-12-21T12:00:00Z"),
            image("output/2026-12-23/d.png", 50, "2026-12-23T12:00:00Z"),
        ];
        let tags = vec![Tag {
            id: "t1".into(),
            name: "精选".into(),
            color: "#f59e0b".into(),
            category: "default".into(),
        }];
        let mut image_tags: ImageTagsMap = Default::default();
        image_tags.insert("output/2026-12-21/c.png".into(), vec!["t1".into()]);
        let by_day = compute_statistics(&images, &tags, &image_tags, "day");
        assert_eq!(by_day.total_count, 4);
        assert_eq!(by_day.total_size, 800);
        assert_eq!(by_day.by_date.get("2026-12-21"), Some(&2));
        assert_eq!(by_day.active_days, 3);
        assert_eq!(by_day.longest_streak, 2);
        assert_eq!(by_day.current_streak, 1);
        assert_eq!(by_day.first_date, "2026-12-20");
        assert_eq!(by_day.last_date, "2026-12-23");
        assert_eq!(by_day.by_tag.get("精选"), Some(&1));
        let by_month = compute_statistics(&images, &tags, &image_tags, "month");
        assert_eq!(by_month.by_date.get("2026-12"), Some(&4));
        let by_year = compute_statistics(&images, &tags, &image_tags, "year");
        assert_eq!(by_year.by_date.get("2026"), Some(&4));
    }

    #[test]
    fn empty_library_has_zero_summary() {
        let summary = compute_statistics(&[], &[], &Default::default(), "month");
        assert_eq!(summary.total_count, 0);
        assert_eq!(summary.longest_streak, 0);
        assert!(summary.first_date.is_empty());
    }
}
