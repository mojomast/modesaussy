use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Trip {
    pub title: String,
    pub trip_type: String,
    pub start_date: String,
    pub end_date: String,
    pub transport_mode: String,
    pub travelers: Vec<String>,
    pub bags: Vec<String>,
    pub constraint_tags: Vec<String>,
    pub destination_notes: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct FailureModeRow {
    pub id: String,
    pub process_area: String,
    pub item_function: String,
    pub owner: String,
    pub bag_location: String,
    pub required_by: String,
    pub failure_mode: String,
    pub cause: String,
    pub local_effect: String,
    pub downstream_effect: String,
    pub severity: u8,
    pub occurrence: u8,
    pub detection: u8,
    pub current_control: String,
    pub confidence: String,
    #[serde(default)]
    pub failure_occurred: bool,
    #[serde(default)]
    pub control_effective: Option<bool>,
    #[serde(default)]
    pub reusable_template_flag: bool,
    #[serde(default)]
    pub lesson_note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TripAnalysisRequest {
    pub trip: Trip,
    pub rows: Vec<FailureModeRow>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ScoredFailureMode {
    #[serde(flatten)]
    pub row: FailureModeRow,
    pub rpn: u16,
    pub priority_tier: PriorityTier,
    pub severe_low_detectability: bool,
    pub rationale: String,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "lowercase")]
pub enum PriorityTier {
    Low,
    Medium,
    High,
    Critical,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ActionCard {
    pub row_id: String,
    pub item_function: String,
    pub action_type: ActionType,
    pub description: String,
    pub owner: String,
    pub verification_moment: String,
    pub due_time: String,
    pub residual_risk_note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ActionType {
    Prevention,
    Detection,
    Contingency,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TimelineGroup {
    pub moment: String,
    pub checkpoints: Vec<ActionCard>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct LearningRecommendation {
    pub row_id: String,
    pub recommendation: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct FmeaReport {
    pub trip: Trip,
    pub sorted_failures: Vec<ScoredFailureMode>,
    pub severe_low_detectability: Vec<String>,
    pub action_cards: Vec<ActionCard>,
    pub verification_timeline: Vec<TimelineGroup>,
    pub post_trip_recommendations: Vec<LearningRecommendation>,
    pub summary: ReportSummary,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ReportSummary {
    pub row_count: usize,
    pub critical_count: usize,
    pub high_count: usize,
    pub top_rpn: u16,
    pub message: String,
}

pub fn clamp_score(score: u8) -> u8 {
    score.clamp(1, 10)
}

pub fn score_row(row: &FailureModeRow) -> ScoredFailureMode {
    let severity = clamp_score(row.severity);
    let occurrence = clamp_score(row.occurrence);
    let detection = clamp_score(row.detection);
    let rpn = severity as u16 * occurrence as u16 * detection as u16;
    let severe_low_detectability = severity >= 9 && detection >= 7;
    let priority_tier = if severe_low_detectability || rpn >= 280 {
        PriorityTier::Critical
    } else if rpn >= 150 || (severity >= 8 && detection >= 6) {
        PriorityTier::High
    } else if rpn >= 60 || severity >= 6 {
        PriorityTier::Medium
    } else {
        PriorityTier::Low
    };

    let rationale = format!(
        "severity {severity} × occurrence {occurrence} × detection-risk {detection} = RPN {rpn}; tier {:?}",
        priority_tier
    );

    ScoredFailureMode {
        row: FailureModeRow {
            severity,
            occurrence,
            detection,
            ..row.clone()
        },
        rpn,
        priority_tier,
        severe_low_detectability,
        rationale,
    }
}

pub fn analyze_trip(request: TripAnalysisRequest) -> FmeaReport {
    let mut sorted_failures: Vec<ScoredFailureMode> = request.rows.iter().map(score_row).collect();
    sorted_failures.sort_by(|a, b| {
        b.priority_tier
            .cmp(&a.priority_tier)
            .then_with(|| b.rpn.cmp(&a.rpn))
            .then_with(|| b.row.severity.cmp(&a.row.severity))
            .then_with(|| b.row.detection.cmp(&a.row.detection))
            .then_with(|| a.row.item_function.cmp(&b.row.item_function))
    });

    let action_cards: Vec<ActionCard> = sorted_failures.iter().flat_map(action_cards_for).collect();
    let verification_timeline = build_timeline(&action_cards);
    let post_trip_recommendations = build_learning_recommendations(&sorted_failures);
    let severe_low_detectability = sorted_failures
        .iter()
        .filter(|row| row.severe_low_detectability)
        .map(|row| row.row.id.clone())
        .collect::<Vec<_>>();
    let critical_count = sorted_failures
        .iter()
        .filter(|row| row.priority_tier == PriorityTier::Critical)
        .count();
    let high_count = sorted_failures
        .iter()
        .filter(|row| row.priority_tier == PriorityTier::High)
        .count();
    let top_rpn = sorted_failures.first().map(|row| row.rpn).unwrap_or(0);

    FmeaReport {
        trip: request.trip,
        summary: ReportSummary {
            row_count: sorted_failures.len(),
            critical_count,
            high_count,
            top_rpn,
            message: if critical_count > 0 {
                "Review critical rows before departure; they combine high impact with weak detection."
                    .to_string()
            } else if high_count > 0 {
                "Resolve high-priority controls, then use the timeline for final checks."
                    .to_string()
            } else {
                "No critical readiness risks detected; keep the departure timeline short."
                    .to_string()
            },
        },
        sorted_failures,
        severe_low_detectability,
        action_cards,
        verification_timeline,
        post_trip_recommendations,
    }
}

fn action_cards_for(scored: &ScoredFailureMode) -> Vec<ActionCard> {
    let row = &scored.row;
    let failure = row.failure_mode.to_lowercase();
    let mut cards = Vec::new();

    let (prevention, detection, default_moment) =
        if contains_any(&failure, &["inaccessible", "unreachable", "checked bag"]) {
            (
                format!(
                    "Move {} to carry-on or a named reachable pocket; label backup location.",
                    row.item_function
                ),
                "Open the bag at bag-close and confirm the item is reachable without unpacking."
                    .to_string(),
                "bag-close",
            )
        } else if contains_any(
            &failure,
            &["expired", "passport", "visa", "rule", "not allowed"],
        ) {
            (
            format!(
                "Verify authoritative rule/date for {} and record the source checked.",
                row.item_function
            ),
            "Night-before document audit: confirm validity window, copies, and required originals."
                .to_string(),
            "night-before",
        )
        } else if contains_any(
            &failure,
            &["incompatible", "adapter", "wrong version", "fit"],
        ) {
            (
                format!(
                    "Test-fit {} with the real destination/device interface before packing.",
                    row.item_function
                ),
                "Photograph or note the passing compatibility test in the departure card."
                    .to_string(),
                "night-before",
            )
        } else if contains_any(&failure, &["uncharged", "dead", "battery", "power"]) {
            (
                format!(
                    "Create a charge window and pack a charged backup for {} if practical.",
                    row.item_function
                ),
                "Door check: power on the device and verify charger/cable pair is present."
                    .to_string(),
                "door",
            )
        } else if contains_any(&failure, &["delayed", "lost bag", "luggage"]) {
            (
                format!(
                    "Split critical supply of {} into carry-on/personal item when allowed.",
                    row.item_function
                ),
                "Transit check: confirm the critical split is not only in checked luggage."
                    .to_string(),
                "transit",
            )
        } else if contains_any(&failure, &["forgotten", "left", "missing"]) {
            (
                format!(
                    "Stage {} in its departure bag and assign {} as owner.",
                    row.item_function, row.owner
                ),
                "Door audit: touch the staged item or confirm its bag/location aloud.".to_string(),
                "door",
            )
        } else {
            (
                format!(
                    "Add one preventive control for {} targeted at cause: {}.",
                    row.item_function, row.cause
                ),
                format!(
                    "Verify {} at {} and mark residual risk explicitly.",
                    row.item_function, row.required_by
                ),
                normalize_moment(&row.required_by),
            )
        };

    cards.push(ActionCard {
        row_id: row.id.clone(),
        item_function: row.item_function.clone(),
        action_type: ActionType::Prevention,
        description: prevention,
        owner: row.owner.clone(),
        verification_moment: default_moment.to_string(),
        due_time: row.required_by.clone(),
        residual_risk_note: residual_note(scored),
    });

    if scored.priority_tier >= PriorityTier::Medium {
        cards.push(ActionCard {
            row_id: row.id.clone(),
            item_function: row.item_function.clone(),
            action_type: ActionType::Detection,
            description: detection,
            owner: row.owner.clone(),
            verification_moment: default_moment.to_string(),
            due_time: row.required_by.clone(),
            residual_risk_note: residual_note(scored),
        });
    }

    if scored.priority_tier == PriorityTier::Critical {
        cards.push(ActionCard {
            row_id: row.id.clone(),
            item_function: row.item_function.clone(),
            action_type: ActionType::Contingency,
            description: format!(
                "Define a fallback for {} before travel; do not rely on discovery after consequence.",
                row.item_function
            ),
            owner: row.owner.clone(),
            verification_moment: "night-before".to_string(),
            due_time: "before departure".to_string(),
            residual_risk_note: residual_note(scored),
        });
    }

    cards
}

fn contains_any(haystack: &str, needles: &[&str]) -> bool {
    needles.iter().any(|needle| haystack.contains(needle))
}

fn residual_note(scored: &ScoredFailureMode) -> String {
    match scored.priority_tier {
        PriorityTier::Critical => {
            "Residual risk must be accepted consciously or reduced with redundancy.".to_string()
        }
        PriorityTier::High => {
            "Residual risk acceptable only after owner verifies the detection control.".to_string()
        }
        PriorityTier::Medium => {
            "Residual risk is moderate; keep the check lightweight and explicit.".to_string()
        }
        PriorityTier::Low => "Residual risk is low; avoid adding checklist bloat.".to_string(),
    }
}

fn normalize_moment(required_by: &str) -> &'static str {
    let lower = required_by.to_lowercase();
    if lower.contains("night") {
        "night-before"
    } else if lower.contains("bag") || lower.contains("pack") {
        "bag-close"
    } else if lower.contains("door") || lower.contains("depart") {
        "door"
    } else if lower.contains("airport") || lower.contains("station") || lower.contains("transit") {
        "transit"
    } else if lower.contains("arrival") || lower.contains("lodging") {
        "arrival"
    } else if lower.contains("return") || lower.contains("checkout") {
        "return"
    } else {
        "night-before"
    }
}

fn build_timeline(cards: &[ActionCard]) -> Vec<TimelineGroup> {
    let order = [
        "night-before",
        "bag-close",
        "door",
        "transit",
        "arrival",
        "return",
    ];
    let mut groups: BTreeMap<String, Vec<ActionCard>> = BTreeMap::new();
    for card in cards {
        groups
            .entry(card.verification_moment.clone())
            .or_default()
            .push(card.clone());
    }

    let mut timeline = Vec::new();
    for moment in order {
        if let Some(mut checkpoints) = groups.remove(moment) {
            checkpoints.sort_by(|a, b| a.item_function.cmp(&b.item_function));
            timeline.push(TimelineGroup {
                moment: moment.to_string(),
                checkpoints,
            });
        }
    }
    for (moment, mut checkpoints) in groups {
        checkpoints.sort_by(|a, b| a.item_function.cmp(&b.item_function));
        timeline.push(TimelineGroup {
            moment,
            checkpoints,
        });
    }
    timeline
}

fn build_learning_recommendations(rows: &[ScoredFailureMode]) -> Vec<LearningRecommendation> {
    rows.iter()
        .map(|scored| {
            let row = &scored.row;
            let recommendation = if row.failure_occurred {
                format!(
                    "Carry forward '{}' with stronger controls; recorded lesson: {}",
                    row.item_function,
                    if row.lesson_note.is_empty() { "add a specific post-trip lesson" } else { &row.lesson_note }
                )
            } else if row.control_effective == Some(false) {
                format!(
                    "Revise the control for '{}' because the post-trip review marked it ineffective.",
                    row.item_function
                )
            } else if row.reusable_template_flag && scored.priority_tier >= PriorityTier::Medium {
                format!(
                    "Keep '{}' in the reusable template, but preserve the FMEA reason rather than a generic checklist item.",
                    row.item_function
                )
            } else if scored.priority_tier == PriorityTier::Low {
                format!(
                    "Consider downgrading '{}' to avoid stale checklist bloat if it did not occur.",
                    row.item_function
                )
            } else {
                format!(
                    "Review '{}' after the trip and record whether the control worked.",
                    row.item_function
                )
            };
            LearningRecommendation {
                row_id: row.id.clone(),
                recommendation,
            }
        })
        .collect()
}

pub fn sample_request() -> TripAnalysisRequest {
    TripAnalysisRequest {
        trip: Trip {
            title: "International conference with medication".to_string(),
            trip_type: "international-conference".to_string(),
            start_date: "2026-06-12".to_string(),
            end_date: "2026-06-18".to_string(),
            transport_mode: "flight + rail".to_string(),
            travelers: vec!["Alex".to_string(), "Sam".to_string()],
            bags: vec![
                "carry-on".to_string(),
                "checked suitcase".to_string(),
                "personal item".to_string(),
            ],
            constraint_tags: vec![
                "medication".to_string(),
                "passport".to_string(),
                "presentation".to_string(),
            ],
            destination_notes:
                "Conference presentation, border entry, hotel transfer, formal dinner.".to_string(),
        },
        rows: vec![
            FailureModeRow {
                id: "passport-validity".to_string(),
                process_area: "documents".to_string(),
                item_function: "Passport proves entry eligibility".to_string(),
                owner: "Alex".to_string(),
                bag_location: "document folder in personal item".to_string(),
                required_by: "night-before".to_string(),
                failure_mode: "expired or rule-limited passport".to_string(),
                cause: "valid date assumed without checking destination validity window"
                    .to_string(),
                local_effect: "airline or border rejects travel".to_string(),
                downstream_effect: "missed conference and rebooking cost".to_string(),
                severity: 10,
                occurrence: 3,
                detection: 8,
                current_control: "passport folder exists".to_string(),
                confidence: "medium".to_string(),
                failure_occurred: false,
                control_effective: None,
                reusable_template_flag: true,
                lesson_note: "".to_string(),
            },
            FailureModeRow {
                id: "meds-carryon".to_string(),
                process_area: "medication/health".to_string(),
                item_function: "Prescription medication available during layover".to_string(),
                owner: "Sam".to_string(),
                bag_location: "carry-on front pouch".to_string(),
                required_by: "bag-close".to_string(),
                failure_mode: "inaccessible medication in checked bag".to_string(),
                cause: "packing by category instead of by access need".to_string(),
                local_effect: "missed dose during delay".to_string(),
                downstream_effect: "health risk and urgent pharmacy search".to_string(),
                severity: 9,
                occurrence: 4,
                detection: 8,
                current_control: "daily pill case".to_string(),
                confidence: "high".to_string(),
                failure_occurred: true,
                control_effective: Some(false),
                reusable_template_flag: true,
                lesson_note: "Keep two days of medication in personal item.".to_string(),
            },
            FailureModeRow {
                id: "presentation-adapter".to_string(),
                process_area: "devices/power".to_string(),
                item_function: "Laptop displays slides on projector".to_string(),
                owner: "Alex".to_string(),
                bag_location: "tech pouch".to_string(),
                required_by: "night-before".to_string(),
                failure_mode: "incompatible adapter".to_string(),
                cause: "conference room port type assumed".to_string(),
                local_effect: "slides cannot display".to_string(),
                downstream_effect: "presentation degraded".to_string(),
                severity: 8,
                occurrence: 5,
                detection: 6,
                current_control: "generic cable pouch".to_string(),
                confidence: "medium".to_string(),
                failure_occurred: false,
                control_effective: Some(true),
                reusable_template_flag: true,
                lesson_note: "".to_string(),
            },
            FailureModeRow {
                id: "phone-power".to_string(),
                process_area: "devices/power".to_string(),
                item_function: "Phone remains powered for tickets and maps".to_string(),
                owner: "Sam".to_string(),
                bag_location: "personal item".to_string(),
                required_by: "door".to_string(),
                failure_mode: "uncharged battery pack".to_string(),
                cause: "battery used at home and not recharged".to_string(),
                local_effect: "mobile tickets unavailable".to_string(),
                downstream_effect: "stress and delayed transit".to_string(),
                severity: 6,
                occurrence: 6,
                detection: 4,
                current_control: "phone charger on desk".to_string(),
                confidence: "high".to_string(),
                failure_occurred: false,
                control_effective: None,
                reusable_template_flag: true,
                lesson_note: "".to_string(),
            },
            FailureModeRow {
                id: "formal-outfit".to_string(),
                process_area: "clothing".to_string(),
                item_function: "Formal outfit ready for dinner".to_string(),
                owner: "Alex".to_string(),
                bag_location: "garment sleeve".to_string(),
                required_by: "bag-close".to_string(),
                failure_mode: "forgotten garment bag".to_string(),
                cause: "left hanging by door separately from suitcase".to_string(),
                local_effect: "improper attire".to_string(),
                downstream_effect: "extra purchase or embarrassment".to_string(),
                severity: 5,
                occurrence: 4,
                detection: 5,
                current_control: "laundry reminder".to_string(),
                confidence: "medium".to_string(),
                failure_occurred: false,
                control_effective: Some(true),
                reusable_template_flag: false,
                lesson_note: "".to_string(),
            },
            FailureModeRow {
                id: "return-keys".to_string(),
                process_area: "return-home".to_string(),
                item_function: "Home keys available after return flight".to_string(),
                owner: "Sam".to_string(),
                bag_location: "personal item zip pocket".to_string(),
                required_by: "return".to_string(),
                failure_mode: "forgotten home keys in car".to_string(),
                cause: "ride-share departure breaks normal key habit".to_string(),
                local_effect: "locked out after late return".to_string(),
                downstream_effect: "locksmith cost and fatigue".to_string(),
                severity: 7,
                occurrence: 3,
                detection: 7,
                current_control: "spare key with neighbor".to_string(),
                confidence: "medium".to_string(),
                failure_occurred: false,
                control_effective: None,
                reusable_template_flag: true,
                lesson_note: "".to_string(),
            },
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scoring_uses_detection_as_risk_of_non_detection() {
        let row = &sample_request().rows[0];
        let scored = score_row(row);
        assert_eq!(scored.rpn, 240);
        assert_eq!(scored.priority_tier, PriorityTier::Critical);
        assert!(scored.severe_low_detectability);
    }

    #[test]
    fn analysis_sorts_critical_rows_first_and_builds_timeline() {
        let report = analyze_trip(sample_request());
        assert_eq!(report.summary.row_count, 6);
        assert_eq!(report.sorted_failures[0].row.id, "meds-carryon");
        assert!(report
            .verification_timeline
            .iter()
            .any(|group| group.moment == "night-before"));
        assert!(report
            .action_cards
            .iter()
            .any(|card| card.description.contains("carry-on")));
    }

    #[test]
    fn post_trip_learning_mentions_occurrence_and_lessons() {
        let report = analyze_trip(sample_request());
        let meds = report
            .post_trip_recommendations
            .iter()
            .find(|rec| rec.row_id == "meds-carryon")
            .unwrap();
        assert!(meds.recommendation.contains("Carry forward"));
        assert!(meds.recommendation.contains("two days"));
    }
}
