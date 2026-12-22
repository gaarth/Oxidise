//! Decision Records and migration reports. Confidence cannot exceed its evidence tier.

#![deny(missing_docs)]

use std::collections::BTreeMap;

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
    /// Band edges are outside 0..=1 or medium is above high.
    #[error("FR-CNF-006: {detail}")]
    Thresholds {
        /// Why the edges were rejected.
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

impl BandThresholds {
    /// Builds edges that lie in 0..=1 with `medium` at or below `high`.
    pub fn new(high: f64, medium: f64) -> Result<Self, ReportError> {
        let thresholds = Self { high, medium };
        thresholds.check()?;
        Ok(thresholds)
    }

    fn check(self) -> Result<(), ReportError> {
        if !(0.0..=1.0).contains(&self.high) || !(0.0..=1.0).contains(&self.medium) {
            return Err(ReportError::Thresholds {
                detail: format!(
                    "band edges high {} medium {} are outside 0..=1",
                    self.high, self.medium
                ),
            });
        }
        if self.medium > self.high {
            return Err(ReportError::Thresholds {
                detail: format!("medium {} is above high {}", self.medium, self.high),
            });
        }
        Ok(())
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

/// Build gate recorded on a Decision Record.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BuildStatus {
    /// The build gate passed.
    #[serde(rename = "pass")]
    Pass,
    /// The build gate failed.
    #[serde(rename = "fail")]
    Fail,
    /// The build gate was not run.
    #[serde(rename = "not run")]
    NotRun,
}

/// Verifier summary attached to a record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Verification {
    /// `pass`, `fail`, or `not run`.
    pub build: BuildStatus,
    /// Additional gates keyed by their stable name. Legacy records have none.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub checks: BTreeMap<String, Check>,
}

/// A named verification check outcome and its diagnostic.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Check {
    /// Pass, failure, incomplete, or unrun.
    pub status: CheckStatus,
    /// Diagnostic or measurement summary.
    pub detail: String,
}

/// The result of an individual verification check.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CheckStatus {
    /// The applicable check passed.
    Pass,
    /// A check ran and failed.
    Fail,
    /// The supplied evidence did not cover the required inventory.
    Incomplete,
    /// No result is available.
    NotRun,
    /// A measured inventory established that the check did not apply.
    NotApplicable,
}

impl CheckStatus {
    /// Human-readable status text.
    pub fn label(self) -> &'static str {
        match self {
            Self::Pass => "pass",
            Self::Fail => "fail",
            Self::Incomplete => "incomplete",
            Self::NotRun => "not run",
            Self::NotApplicable => "not applicable",
        }
    }
}

/// L1 rule that made the decision. Matches `Lift { rule_id, rule_version }`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rule {
    /// Requirement id, such as `FR-L1-001`.
    pub id: String,
    /// Rule version. The v1 rules are version 1.
    pub version: u32,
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
    /// Rule that made the decision, or `None` when no L1 rule made it.
    pub rule: Option<Rule>,
    /// Evidence tier.
    pub tier: Tier,
    /// Confidence. A value above the tier cap is rejected.
    pub confidence: f64,
    /// Band derived from confidence.
    pub band: Band,
    /// Required action.
    pub action: String,
    /// Previous record id, when this row supersedes one.
    pub supersedes: Option<String>,
}

impl DecisionRecord {
    /// Assigns the band. Rejects a confidence outside 0..=1 or above the tier cap.
    pub fn seal(mut self, thresholds: BandThresholds) -> Result<Self, ReportError> {
        thresholds.check()?;
        if !(0.0..=1.0).contains(&self.confidence) {
            return Err(ReportError::Confidence {
                detail: format!("confidence {} is outside 0..=1", self.confidence),
            });
        }
        let cap = self.tier.cap();
        if self.confidence > cap {
            return Err(ReportError::Confidence {
                detail: format!(
                    "confidence {} is above the {:?} cap {cap}",
                    self.confidence, self.tier
                ),
            });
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
        lines.push(format!("  - action: {}", record.action));
        lines.push(format!("  - location: {}", record.location.c));
        lines.push(format!(
            "  - rust: {}",
            rust_location(&record.location.rust)
        ));
        lines.push(format!(
            "  - build: {}",
            build_label(record.verification.build)
        ));
        for (name, check) in &record.verification.checks {
            lines.push(format!(
                "  - {name}: {} ({})",
                check.status.label(),
                check.detail
            ));
        }
        if record.evidence.is_empty() {
            lines.push("  - evidence: none".to_string());
        } else {
            for item in &record.evidence {
                lines.push(format!(
                    "  - evidence: {} ({}) {}",
                    item.id, item.kind, item.summary
                ));
            }
        }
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
        body.push_str("<li>");
        body.push_str(&format!(
            "<p>{} {:.2} {} {} {}</p>",
            escape(&format!("{:?}", record.band)),
            record.confidence,
            escape(&record.id),
            escape(&record.chosen),
            escape(&format!("{:?}", record.tier))
        ));
        body.push_str(&format!("<p>action: {}</p>", escape(&record.action)));
        body.push_str(&format!("<p>location: {}</p>", escape(&record.location.c)));
        body.push_str(&format!(
            "<p>rust: {}</p>",
            escape(rust_location(&record.location.rust))
        ));
        body.push_str(&format!(
            "<p>build: {}</p>",
            escape(build_label(record.verification.build))
        ));
        for (name, check) in &record.verification.checks {
            body.push_str(&format!(
                "<p>{}: {} ({})</p>",
                escape(name),
                check.status.label(),
                escape(&check.detail)
            ));
        }
        body.push_str("<ul>");
        if record.evidence.is_empty() {
            body.push_str("<li>evidence: none</li>");
        } else {
            for item in &record.evidence {
                body.push_str(&format!(
                    "<li>evidence: {} ({}) {}</li>",
                    escape(&item.id),
                    escape(&item.kind),
                    escape(&item.summary)
                ));
            }
        }
        body.push_str("</ul></li>");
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

fn rust_location(rust: &str) -> &str {
    if rust.is_empty() { "(none)" } else { rust }
}

fn build_label(status: BuildStatus) -> &'static str {
    match status {
        BuildStatus::Pass => "pass",
        BuildStatus::Fail => "fail",
        BuildStatus::NotRun => "not run",
    }
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record_unsealed(id: &str, tier: Tier, confidence: f64) -> DecisionRecord {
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
                build: BuildStatus::NotRun,
                checks: BTreeMap::new(),
            },
            rule: None,
            tier,
            confidence,
            band: Band::Low,
            action: "review".to_string(),
            supersedes: None,
        }
    }

    fn record(id: &str, tier: Tier, confidence: f64) -> DecisionRecord {
        record_unsealed(id, tier, confidence)
            .seal(BandThresholds::default())
            .unwrap()
    }

    #[test]
    fn confidence_above_the_tier_cap_is_rejected() {
        let heuristic = record_unsealed("dr_h", Tier::Heuristic, 0.99)
            .seal(BandThresholds::default())
            .unwrap_err();
        assert!(matches!(heuristic, ReportError::Confidence { .. }));
        let human = record_unsealed("dr_n", Tier::NeedsHuman, 0.90)
            .seal(BandThresholds::default())
            .unwrap_err();
        assert!(matches!(human, ReportError::Confidence { .. }));
        let kept = record("dr_ok", Tier::Heuristic, 0.80);
        assert_eq!(kept.confidence, 0.80);
        assert_eq!(kept.band, Band::Medium);
    }

    #[test]
    fn band_thresholds_outside_range_or_out_of_order_are_rejected() {
        assert!(BandThresholds::new(0.85, 0.90).is_err());
        assert!(BandThresholds::new(1.2, 0.60).is_err());
        assert!(BandThresholds::new(0.85, -0.1).is_err());
        let ok = BandThresholds::new(0.85, 0.60).unwrap();
        assert_eq!(ok, BandThresholds::default());
    }

    #[test]
    fn rule_and_build_status_match_the_schema() {
        let mut raw = record_unsealed("dr_r", Tier::Heuristic, 0.70);
        raw.rule = Some(Rule {
            id: "FR-L1-001".to_string(),
            version: 1,
        });
        raw.verification.build = BuildStatus::Pass;
        let sealed = raw.seal(BandThresholds::default()).unwrap();
        let json = serde_json::to_value(&sealed).unwrap();
        assert_eq!(json["rule"]["id"], "FR-L1-001");
        assert_eq!(json["rule"]["version"], 1);
        assert_eq!(json["verification"]["build"], "pass");
        let none = record("dr_n", Tier::NeedsHuman, 0.20);
        let none_json = serde_json::to_value(&none).unwrap();
        assert!(none_json["rule"].is_null());
        assert_eq!(none_json["verification"]["build"], "not run");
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
        let html_gold = include_str!("../../../tests/gold/report/demo.html").replace('\r', "");
        assert_eq!(first.html, html_gold.trim_end());
        assert!(first.markdown.contains("action: review"));
        assert!(first.markdown.contains("location: demo.c:1"));
        assert!(
            first
                .markdown
                .contains("evidence: ev1 (nullability) unknown stays raw")
        );
        assert!(first.markdown.contains("build: not run"));
    }

    #[test]
    fn a_failed_build_is_named_in_markdown_and_html() {
        let mut failed = record_unsealed("dr_fail", Tier::NeedsHuman, 0.20);
        failed.verification.build = BuildStatus::Fail;
        failed.location.c = "alloc.c:4".to_string();
        failed.location.rust = "src/alloc.rs:9".to_string();
        failed.action = "do not apply".to_string();
        failed.evidence = vec![EvidenceRef {
            id: "ev-build".to_string(),
            kind: "build".to_string(),
            summary: "cargo check failed".to_string(),
        }];
        let input = ReportInput {
            module: "alloc".to_string(),
            records: vec![failed.seal(BandThresholds::default()).unwrap()],
            not_verified: vec!["the build gate failed".to_string()],
        };
        let rendered = render(&input).unwrap();
        let gold = include_str!("../../../tests/gold/report/fail.md").replace('\r', "");
        assert_eq!(rendered.markdown, gold.trim_end());
        let html_gold = include_str!("../../../tests/gold/report/fail.html").replace('\r', "");
        assert_eq!(rendered.html, html_gold.trim_end());
        assert!(rendered.markdown.contains("build: fail"));
        assert!(rendered.html.contains("build: fail"));
        assert!(rendered.json.contains("\"build\": \"fail\""));
    }
}
