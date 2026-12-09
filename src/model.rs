use chrono::NaiveDate;

#[derive(Debug, Clone)]
pub struct Cohort {
    /// Stable identifier: the CSV `programme` value and the data file name.
    pub key: String,
    /// Printed on the report ("Programme : ...").
    pub label: String,
    /// Roll number prefix (`MCA001`, ...).
    pub prefix: String,
}

impl Cohort {
    /// File-name token for this cohort's PDF: uppercase alphanumerics only,
    /// so `MCA` stays `MCA` and `M.Sc` becomes `MSC`.
    pub fn file_token(&self) -> String {
        file_token(&self.prefix)
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.key.is_empty()
            || !self
                .key
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
        {
            return Err(format!(
                "cohort key {:?} must be letters, digits, '-' or '_'",
                self.key
            ));
        }
        if self.label.trim().is_empty() {
            return Err(format!("cohort {:?} needs a label", self.key));
        }
        if self.prefix.trim().is_empty() {
            return Err(format!("cohort {:?} needs a roll prefix", self.key));
        }
        Ok(())
    }
}

/// Uppercase, alphanumeric file token: `MCA` -> `MCA`, `M.Sc` -> `MSC`.
pub fn file_token(prefix: &str) -> String {
    let token: String = prefix
        .chars()
        .filter(|character| character.is_ascii_alphanumeric())
        .map(|character| character.to_ascii_uppercase())
        .collect();
    if token.is_empty() {
        "REPORT".into()
    } else {
        token
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Programme {
    First,
    Second,
}

impl Programme {
    pub const ALL: [Programme; 2] = [Programme::First, Programme::Second];

    pub fn slot(self) -> usize {
        match self {
            Programme::First => 0,
            Programme::Second => 1,
        }
    }

    pub fn from_slot(slot: usize) -> Programme {
        if slot == 0 {
            Programme::First
        } else {
            Programme::Second
        }
    }
}

#[derive(Debug, Clone)]
pub struct Student {
    pub name: String,
    pub programme: Programme,
    /// 1-based position within the programme's list.
    pub number: usize,
    /// Roll prefix copied from the cohort, so `roll()` needs no config.
    pub prefix: String,
}

impl Student {
    pub fn roll(&self) -> String {
        format!("{}{:03}", self.prefix, self.number)
    }
}

#[derive(Debug, Clone)]
pub struct Settings {
    pub date: NaiveDate,
    pub batch: String,
    pub semester: String,
    pub cohorts: [Cohort; 2],
}

impl Settings {
    pub fn display_date(&self) -> String {
        self.date.format("%d %B %Y (%A)").to_string()
    }

    /// File-name token matching the existing convention: MM-DD-YYYY.
    pub fn token(&self) -> String {
        self.date.format("%m-%d-%Y").to_string()
    }

    pub fn cohort(&self, programme: Programme) -> &Cohort {
        &self.cohorts[programme.slot()]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn token_is_month_day_year() {
        let cohort = |key: &str| Cohort {
            key: key.into(),
            label: key.into(),
            prefix: key.to_uppercase(),
        };
        let settings = Settings {
            date: NaiveDate::from_ymd_opt(2026, 12, 8).unwrap(),
            batch: "2026".into(),
            semester: "II".into(),
            cohorts: [cohort("mca"), cohort("msc")],
        };
        assert_eq!(settings.token(), "12-08-2026");
        assert_eq!(settings.display_date(), "08 December 2026 (Tuesday)");
    }

    #[test]
    fn rolls_use_the_cohort_prefix() {
        let student = Student {
            name: "ABHISHEK VINCENT".into(),
            programme: Programme::First,
            number: 3,
            prefix: "MCA".into(),
        };
        assert_eq!(student.roll(), "MCA003");
    }

    #[test]
    fn file_tokens_strip_punctuation() {
        assert_eq!(file_token("MCA"), "MCA");
        assert_eq!(file_token("M.Sc"), "MSC");
        assert_eq!(file_token(""), "REPORT");
    }
}
