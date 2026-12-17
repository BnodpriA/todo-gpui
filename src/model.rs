use std::fmt;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Priority {
    Low,
    #[default]
    Medium,
    High,
}

impl Priority {
    pub const ALL: [Priority; 3] = [Priority::Low, Priority::Medium, Priority::High];

    pub fn as_str(self) -> &'static str {
        match self {
            Priority::Low => "low",
            Priority::Medium => "medium",
            Priority::High => "high",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Priority::Low => "Low",
            Priority::Medium => "Medium",
            Priority::High => "High",
        }
    }

    pub fn from_db_str(value: &str) -> Self {
        match value {
            "low" => Priority::Low,
            "high" => Priority::High,
            _ => Priority::Medium,
        }
    }
}

impl fmt::Display for Priority {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label())
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StatusFilter {
    #[default]
    All,
    Active,
    Completed,
}

impl StatusFilter {
    pub const ALL: [StatusFilter; 3] = [
        StatusFilter::All,
        StatusFilter::Active,
        StatusFilter::Completed,
    ];

    pub fn label(self) -> &'static str {
        match self {
            StatusFilter::All => "All",
            StatusFilter::Active => "Active",
            StatusFilter::Completed => "Completed",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Todo {
    pub id: i64,
    pub title: String,
    pub notes: String,
    pub priority: Priority,
    pub completed: bool,
    pub due_date: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

impl Todo {
    pub fn is_overdue(&self, today: &str) -> bool {
        is_overdue(self.due_date.as_deref(), today, self.completed)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TodoDraft {
    pub title: String,
    pub notes: String,
    pub priority: Priority,
    pub due_date: Option<String>,
}

impl TodoDraft {
    pub fn validate(&self) -> Result<(), String> {
        if self.title.trim().is_empty() {
            return Err("Give the todo a title.".to_string());
        }
        if self.title.trim().chars().count() > 200 {
            return Err("Keep the title under 200 characters.".to_string());
        }
        Ok(())
    }

    #[cfg(test)]
    pub fn normalized(mut self) -> Self {
        self.title = self.title.trim().to_string();
        self.notes = self.notes.trim().to_string();
        self
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stats {
    pub total: usize,
    pub active: usize,
    pub completed: usize,
    pub overdue: usize,
}

impl Stats {
    pub fn completion_percent(&self) -> f32 {
        if self.total == 0 {
            0.0
        } else {
            (self.completed as f32 / self.total as f32) * 100.0
        }
    }
}

pub fn is_overdue(due_date: Option<&str>, today: &str, completed: bool) -> bool {
    if completed {
        return false;
    }
    match due_date {
        Some(due) if !due.is_empty() => due < today,
        _ => false,
    }
}

pub fn normalize_due_date(raw: &str) -> Result<Option<String>, String> {
    let raw = raw.trim();
    if raw.is_empty() {
        return Ok(None);
    }

    let parts: Vec<&str> = raw.split('-').collect();
    if parts.len() != 3 {
        return Err("Use YYYY-MM-DD for the due date.".to_string());
    }
    if parts[0].len() != 4 || !parts[0].chars().all(|c| c.is_ascii_digit()) {
        return Err("Use a four-digit year, e.g. 2026-03-14.".to_string());
    }

    let year: u32 = parts[0]
        .parse()
        .map_err(|_| "Use a valid year, e.g. 2026.".to_string())?;
    let month: u32 = parts[1]
        .parse()
        .map_err(|_| "Use a valid month, e.g. 03.".to_string())?;
    let day: u32 = parts[2]
        .parse()
        .map_err(|_| "Use a valid day, e.g. 14.".to_string())?;

    if year == 0 {
        return Err("Use a year of 1 or later.".to_string());
    }
    if !(1..=12).contains(&month) {
        return Err("Month must be between 01 and 12.".to_string());
    }
    if day == 0 || day > days_in_month(year, month) {
        return Err("That day does not exist in the given month.".to_string());
    }

    Ok(Some(format!("{year:04}-{month:02}-{day:02}")))
}

pub fn days_in_month(year: u32, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_leap_year(year) => 29,
        2 => 28,
        _ => 0,
    }
}

fn is_leap_year(year: u32) -> bool {
    year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400))
}

const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

pub fn format_due_label(due: Option<&str>, today: &str) -> Option<String> {
    let due = due?;
    let (year, month, day) = parse_iso_date(due)?;
    let month_name = MONTHS[(month - 1) as usize];

    if due == today {
        return Some("Due today".to_string());
    }
    if due < today {
        return Some(format!("Overdue · {month_name} {day}"));
    }

    let current_year = parse_iso_date(today).map(|(y, _, _)| y).unwrap_or(year);
    if year == current_year {
        Some(format!("Due {month_name} {day}"))
    } else {
        Some(format!("Due {month_name} {day}, {year}"))
    }
}

fn parse_iso_date(value: &str) -> Option<(u32, u32, u32)> {
    let mut parts = value.split('-');
    let year = parts.next()?.parse().ok()?;
    let month = parts.next()?.parse().ok()?;
    let day = parts.next()?.parse().ok()?;
    if parts.next().is_some() || !(1..=12).contains(&month) || day == 0 || day > 31 {
        return None;
    }
    Some((year, month, day))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_valid_due_dates() {
        assert_eq!(normalize_due_date("").unwrap(), None);
        assert_eq!(normalize_due_date("   ").unwrap(), None);
        assert_eq!(
            normalize_due_date("2026-3-9").unwrap(),
            Some("2026-03-09".to_string())
        );
        assert_eq!(
            normalize_due_date(" 2024-02-29 ").unwrap(),
            Some("2024-02-29".to_string())
        );
    }

    #[test]
    fn rejects_invalid_due_dates() {
        assert!(normalize_due_date("2026-02-30").is_err());
        assert!(normalize_due_date("2026-13-01").is_err());
        assert!(normalize_due_date("26-01-01").is_err());
        assert!(normalize_due_date("2026/01/01").is_err());
        assert!(normalize_due_date("tomorrow").is_err());
        assert!(normalize_due_date("2025-02-29").is_err());
    }

    #[test]
    fn formats_due_labels() {
        let today = "2026-03-10";
        assert_eq!(
            format_due_label(Some("2026-03-10"), today).unwrap(),
            "Due today"
        );
        assert_eq!(
            format_due_label(Some("2026-03-08"), today).unwrap(),
            "Overdue · Mar 8"
        );
        assert_eq!(
            format_due_label(Some("2026-03-14"), today).unwrap(),
            "Due Mar 14"
        );
        assert_eq!(
            format_due_label(Some("2027-01-02"), today).unwrap(),
            "Due Jan 2, 2027"
        );
        assert_eq!(format_due_label(None, today), None);
    }

    #[test]
    fn overdue_ignores_completed() {
        assert!(is_overdue(Some("2026-03-01"), "2026-03-10", false));
        assert!(!is_overdue(Some("2026-03-01"), "2026-03-10", true));
        assert!(!is_overdue(Some("2026-03-10"), "2026-03-10", false));
        assert!(!is_overdue(None, "2026-03-10", false));
    }

    #[test]
    fn validates_drafts() {
        assert!(TodoDraft::default().validate().is_err());
        let draft = TodoDraft {
            title: "  Ship it  ".into(),
            ..Default::default()
        };
        assert!(draft.clone().validate().is_ok());
        assert_eq!(draft.normalized().title, "Ship it");
    }

    #[test]
    fn stats_percent_handles_empty_state() {
        assert_eq!(Stats::default().completion_percent(), 0.0);
        let stats = Stats {
            total: 4,
            active: 1,
            completed: 3,
            overdue: 0,
        };
        assert_eq!(stats.completion_percent(), 75.0);
    }
}
