use modesa::{analyze_trip, sample_request, PriorityTier};

#[test]
fn sample_analysis_has_trip_readiness_outputs() {
    let report = analyze_trip(sample_request());
    assert!(report.summary.critical_count >= 1);
    assert_eq!(
        report.sorted_failures[0].priority_tier,
        PriorityTier::Critical
    );
    assert!(!report.action_cards.is_empty());
    assert!(!report.verification_timeline.is_empty());
    assert!(!report.post_trip_recommendations.is_empty());
}
