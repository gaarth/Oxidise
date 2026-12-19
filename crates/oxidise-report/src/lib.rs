//! Decision Records and migration reports. Confidence cannot exceed its evidence tier.

#![deny(missing_docs)]

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Schema version written on every record this crate emits.
pub const SCHEMA_VERSION: &str = "1.0.0";

/// Report or record failure.
#[derive(Debug, Error)]
pub enum ReportError {
    /// Confidence is outside 0..=1 or above the tier cap.
    #[error("FR-CNF-007: {detail}")]
    Confidence {
        /// Why the value was rejected.
        detail: String,
    },
    /// JSON could not be written.
    #[error("FR-RPT-001: {detail}")]
    Json {
        /// Serializer text.
        detail: String,
    },
}

/// Evidence tier. Assigned by rule, not by a model.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Tier {
    /// Bounded proof or exhaustive test.
    Proven,
    /// Tests plus differential runs.
    Verified,
    /// Analysis agreement only.
    Heuristic,
    /// Unresolved or contradictory.
    NeedsHuman,
}

impl Tier {
    /// Highest confidence this tier may carry in schema 1.0.0.
    pub fn cap(self) -> f64 {
        match self {
            Self::Proven => 1.0,
            Self::Verified => 0.95,
            Self::Heuristic => 0.80,
            Self::NeedsHuman => 0.40,
        }
    }
}

/// Action band.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Band {
    /// Auto-apply, spot-check sample.
    High,
    /// Apply and flag for review.
    Medium,
    /// Do not apply. Ask a human.
    Low,
}

/// Configurable band edges. Defaults match ADR-015.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BandThresholds {
    /// Inclusive HIGH floor.
    pub high: f64,
    /// Inclusive MEDIUM floor.
    pub medium: f64,
}

impl Default for BandThresholds {
    fn default() -> Self {
        Self {
            high: 0.85,
            medium: 0.60,
        }
    }
}

/// C and Rust locations for one decision.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Location {
    /// C file and line.
    pub c: String,
    /// Rust file and line, empty when none exists yet.
    pub rust: String,
}

/// An option that was not chosen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Alternative {
    /// Option text.
    pub option: String,
    /// Why it was rejected.
    pub reason_rejected: String,
}

/// Evidence cited by a record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EvidenceRef {
    /// Evidence id.
    pub id: String,
    /// Evidence kind.
    #[serde(rename = "type")]
    pub kind: String,
    /// One sentence.
    pub summary: String,
}

/// Verifier summary attached to a record. v1 records the build gate.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Verification {
    /// `pass`, `fail`, or `not run`.
    pub build: String,
}

/// One Decision Record at schema 1.0.0.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DecisionRecord {
    /// Must be [`SCHEMA_VERSION`].
    pub schema_version: String,
    /// Stable id.
    pub id: String,
    /// Decision kind, such as `NULLABILITY`.
    pub kind: String,
    /// Module name.
    pub module: String,
    /// Source locations.
    pub location: Location,
    /// Chosen option.
    pub chosen: String,
    /// Rejected options.
    pub alternatives: Vec<Alternative>,
    /// Evidence objects.
    pub evidence: Vec<EvidenceRef>,
    /// Verifier summary.
    pub verification: Verification,
    /// Evidence tier.
    pub tier: Tier,
    /// Confidence after the tier cap.
    pub confidence: f64,
    /// Band derived from confidence.
    pub band: Band,
    /// Required action.
    pub action: String,
    /// Previous record id, when this row supersedes one.
    pub supersedes: Option<String>,
}

impl DecisionRecord {
    /// Caps `confidence` to the tier and assigns the band. Rejects a value outside 0..=1.
    pub fn seal(mut self, thresholds: BandThresholds) -> Result<Self, ReportError> {
        if !(0.0..=1.0).contains(&self.confidence) {
            return Err(ReportError::Confidence {
                detail: format!("confidence {} is outside 0..=1", self.confidence),
            });
        }
        let cap = self.tier.cap();
        if self.confidence > cap {
            self.confidence = cap;
        }
        self.band = band_for(self.confidence, thresholds);
        self.schema_version = SCHEMA_VERSION.to_string();
        Ok(self)
    }
}

/// Assigns a band from confidence and thresholds.
pub fn band_for(confidence: f64, thresholds: BandThresholds) -> Band {
    if confidence >= thresholds.high {
        Band::High
    } else if confidence >= thresholds.medium {
        Band::Medium
    } else {
        Band::Low
    }
}

/// Inputs for one report. Records are sorted worst first at render time.
#[derive(Debug, Clone, PartialEq)]
pub struct ReportInput {
    /// Module name.
    pub module: String,
    /// Decision records.
    pub records: Vec<DecisionRecord>,
    /// Limits the report must print.
    pub not_verified: Vec<String>,
}

/// Renders JSON, Markdown, and HTML. Record order is LOW, then MEDIUM, then HIGH, then id.
pub fn render(input: &ReportInput) -> Result<RenderedReport, ReportError> {
    let mut records = input.records.clone();
    records.sort_by(|left, right| {
        band_rank(left.band)
            .cmp(&band_rank(right.band))
            .then(left.id.cmp(&right.id))
    });
    let json = serde_json::to_string_pretty(&records).map_err(|err| ReportError::Json {
        detail: err.to_string(),
    })?;
    let markdown = render_markdown(input, &records);
    let html = render_html(input, &records);
    Ok(RenderedReport {
        json,
        markdown,
        html,
    })
}

/// Three report forms of the same run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderedReport {
    /// JSON array of records, worst first.
    pub json: String,
    /// Markdown report.
    pub markdown: String,
    /// HTML report.
    pub html: String,
}

fn band_rank(band: Band) -> u8 {
    match band {
        Band::Low => 0,
        Band::Medium => 1,
        Band::High => 2,
    }
}

fn render_markdown(input: &ReportInput, records: &[DecisionRecord]) -> String {
    let mut lines = vec![
        format!("# Migration report: {}", input.module),
        String::new(),
        "## Decisions, worst first".to_string(),
    ];
    for record in records {
        lines.push(format!(
            "- [{:?}] {:.2} {} {} ({:?})",
            record.band, record.confidence, record.id, record.chosen, record.tier
        ));
    }
    lines.push(String::new());
    lines.push("## Not verified".to_string());
    if input.not_verified.is_empty() {
        lines.push(
            "- The caller listed no limits. This report still does not claim verification."
                .to_string(),
        );
    } else {
        for item in &input.not_verified {
            lines.push(format!("- {item}"));
        }
    }
    lines.join("\n")
}

fn render_html(input: &ReportInput, records: &[DecisionRecord]) -> String {
    let mut body = format!(
        "<article><h1>Migration report: {}</h1><ol>",
        escape(&input.module)
    );
    for record in records {
        body.push_str(&format!(
            "<li>{} {} {}</li>",
            escape(&format!("{:?}", record.band)),
            escape(&record.id),
            escape(&record.chosen)
        ));
    }
    body.push_str("</ol><h2>Not verified</h2><ul>");
    if input.not_verified.is_empty() {
        body.push_str(
            "<li>The caller listed no limits. This report still does not claim verification.</li>",
        );
    } else {
        for item in &input.not_verified {
            body.push_str(&format!("<li>{}</li>", escape(item)));
        }
    }
    body.push_str("</ul></article>");
    body
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(id: &str, tier: Tier, confidence: f64) -> DecisionRecord {
        DecisionRecord {
            schema_version: SCHEMA_VERSION.to_string(),
            id: id.to_string(),
            kind: "NULLABILITY".to_string(),
            module: "demo".to_string(),
            location: Location {
                c: "demo.c:1".to_string(),
                rust: String::new(),
            },
            chosen: "raw pointer".to_string(),
            alternatives: vec![],
            evidence: vec![EvidenceRef {
                id: "ev1".to_string(),
                kind: "nullability".to_string(),
                summary: "unknown stays raw".to_string(),
            }],
            verification: Verification {
                build: "not run".to_string(),
            },
            tier,
            confidence,
            band: Band::Low,
            action: "review".to_string(),
            supersedes: None,
        }
        .seal(BandThresholds::default())
        .unwrap()
    }

    #[test]
    fn heuristic_confidence_is_capped_and_needs_human_stays_low() {
        let heuristic = record("dr_h", Tier::Heuristic, 0.99);
        assert_eq!(heuristic.confidence, 0.80);
        assert_eq!(heuristic.band, Band::Medium);
        let human = record("dr_n", Tier::NeedsHuman, 0.90);
        assert_eq!(human.confidence, 0.40);
        assert_eq!(human.band, Band::Low);
    }

    #[test]
    fn worst_records_come_first_and_ids_are_stable() {
        let input = ReportInput {
            module: "demo".to_string(),
            records: vec![
                record("dr_b", Tier::Heuristic, 0.80),
                record("dr_a", Tier::NeedsHuman, 0.20),
            ],
            not_verified: vec!["timing".to_string(), "source UB".to_string()],
        };
        let first = render(&input).unwrap();
        let second = render(&input).unwrap();
        assert_eq!(first, second);
        let low_at = first.markdown.find("dr_a").unwrap();
        let medium_at = first.markdown.find("dr_b").unwrap();
        assert!(low_at < medium_at);
        assert!(first.markdown.contains("## Not verified"));
        assert!(first.html.contains("Not verified"));
        assert!(first.json.contains("dr_a"));
        let gold = include_str!("../../../tests/gold/report/demo.md").replace('\r', "");
        assert_eq!(first.markdown, gold.trim_end());
    }
}
