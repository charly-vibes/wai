//! Unit tests for second-reviewer finding-set overlap (wai-vqd8.14,
//! EGRP G6/Q6): match key, E3 agreement, weak/correlated same-model tags,
//! Lincoln–Petersen estimate, and the INSUFFICIENT verdict on zero overlap.

use super::findings::{EvidenceLevel, Finding, FindingKind, FindingStatus, Location, Severity};
use super::orchestration::overlap;

fn finding(id: &str, loc: (&str, u32), spec: (FindingKind, EvidenceLevel), quote: &str) -> Finding {
    let (path, line) = loc;
    let (kind, level) = spec;
    Finding {
        id: id.to_string(),
        severity: Severity::Medium,
        location: Location {
            path: path.to_string(),
            line,
        },
        kind,
        evidence_level: level,
        evidence: quote.to_string(),
        status: FindingStatus::Open,
        resolution: None,
    }
}

#[test]
fn agreement_on_one_finding_yields_e3() {
    let a = vec![
        finding(
            "F1",
            ("src/lib.rs", 10),
            (FindingKind::Presence, EvidenceLevel::E0),
            "q",
        ),
        finding(
            "F2",
            ("src/other.rs", 20),
            (FindingKind::Absence, EvidenceLevel::E0),
            "q",
        ),
    ];
    let b = vec![finding(
        "F9",
        ("src/lib.rs", 10),
        (FindingKind::Presence, EvidenceLevel::E0),
        "q",
    )];
    let r = overlap(&a, &b, Some("m1"), Some("m2"));
    assert!(r.e3);
    assert_eq!(r.common, vec!["F1".to_string()]);
    assert_eq!(r.only_a, vec!["F2".to_string()]);
    assert!(r.only_b.is_empty());
    assert!(!r.insufficient);
}

#[test]
fn zero_overlap_is_insufficient_without_estimate() {
    let a = vec![finding(
        "F1",
        ("src/a.rs", 1),
        (FindingKind::Presence, EvidenceLevel::E0),
        "q",
    )];
    let b = vec![finding(
        "F9",
        ("src/b.rs", 2),
        (FindingKind::FalseStatement, EvidenceLevel::E0),
        "q",
    )];
    let r = overlap(&a, &b, Some("m1"), Some("m2"));
    assert!(!r.e3);
    assert!(r.insufficient);
    assert_eq!(r.capture_recapture, None);
}

#[test]
fn lincoln_petersen_estimate_and_same_model_tags() {
    // |A|=3, |B|=2, intersection=1 → N = 3·2/1 = 6.
    let a = vec![
        finding(
            "F1",
            ("src/lib.rs", 10),
            (FindingKind::Presence, EvidenceLevel::E0),
            "q",
        ),
        finding(
            "F2",
            ("src/lib.rs", 30),
            (FindingKind::Presence, EvidenceLevel::E0),
            "q",
        ),
        finding(
            "F3",
            ("src/lib.rs", 50),
            (FindingKind::Presence, EvidenceLevel::E0),
            "q",
        ),
    ];
    let b = vec![
        finding(
            "F9",
            ("src/lib.rs", 10),
            (FindingKind::Presence, EvidenceLevel::E0),
            "q",
        ),
        finding(
            "F8",
            ("src/lib.rs", 99),
            (FindingKind::Absence, EvidenceLevel::E0),
            "q",
        ),
    ];
    let r = overlap(&a, &b, Some("glm-x"), Some("glm-x"));
    assert_eq!(r.capture_recapture, Some(6.0));
    assert!(r.weak, "same model agreement is weak");
    assert!(
        r.correlated,
        "same-model estimate is a correlated lower bound"
    );
    assert!(r.e3);
}

#[test]
fn different_models_strong_e3() {
    let a = vec![finding(
        "F1",
        ("src/lib.rs", 10),
        (FindingKind::Presence, EvidenceLevel::E0),
        "q",
    )];
    let b = vec![finding(
        "F9",
        ("src/lib.rs", 10),
        (FindingKind::Presence, EvidenceLevel::E0),
        "q",
    )];
    let r = overlap(&a, &b, Some("glm-x"), Some("claude-y"));
    assert!(r.e3 && !r.weak && !r.correlated);
}

#[test]
fn e1_quote_mismatch_prevents_match() {
    let a = vec![finding(
        "F1",
        ("src/lib.rs", 10),
        (FindingKind::Presence, EvidenceLevel::E1),
        "let x = 1;",
    )];
    let b = vec![finding(
        "F9",
        ("src/lib.rs", 10),
        (FindingKind::Presence, EvidenceLevel::E1),
        "let x = 2;",
    )];
    let r = overlap(&a, &b, Some("m1"), Some("m2"));
    assert!(r.insufficient, "same location, different E1 quotes: {r:?}");
}

#[test]
fn e1_quotes_match_after_whitespace_normalisation() {
    let a = vec![finding(
        "F1",
        ("src/lib.rs", 10),
        (FindingKind::Presence, EvidenceLevel::E1),
        "let   x =\n 1;",
    )];
    let b = vec![finding(
        "F9",
        ("src/lib.rs", 10),
        (FindingKind::Presence, EvidenceLevel::E1),
        "let x = 1;",
    )];
    let r = overlap(&a, &b, Some("m1"), Some("m2"));
    assert!(r.e3, "whitespace-only quote difference must match: {r:?}");
}

#[test]
fn e0_vs_e1_matches_on_path_and_kind_alone() {
    let a = vec![finding(
        "F1",
        ("src/lib.rs", 10),
        (FindingKind::Presence, EvidenceLevel::E0),
        "uncheckable",
    )];
    let b = vec![finding(
        "F9",
        ("src/lib.rs", 10),
        (FindingKind::Presence, EvidenceLevel::E1),
        "let x = 1;",
    )];
    let r = overlap(&a, &b, Some("m1"), Some("m2"));
    assert!(r.e3, "quote only participates when BOTH are E1: {r:?}");
}

#[test]
fn path_separators_and_case_of_kind_do_not_split_matches() {
    let a = vec![finding(
        "F1",
        ("src\\lib.rs", 10),
        (FindingKind::FalseStatement, EvidenceLevel::E0),
        "q",
    )];
    let b = vec![finding(
        "F9",
        ("src/lib.rs", 10),
        (FindingKind::FalseStatement, EvidenceLevel::E0),
        "q",
    )];
    let r = overlap(&a, &b, None, None);
    assert!(r.e3, "windows-style separators normalise: {r:?}");
}

#[test]
fn different_lines_in_one_file_do_not_merge() {
    // Same path + kind but distinct cited lines are distinct defects; the
    // match key is exact (no tolerance), so the intersection stays empty.
    let a = vec![finding(
        "F2",
        ("src/lib.rs", 40),
        (FindingKind::Presence, EvidenceLevel::E0),
        "q",
    )];
    let b = vec![finding(
        "F8",
        ("src/lib.rs", 70),
        (FindingKind::Presence, EvidenceLevel::E0),
        "q",
    )];
    let r = overlap(&a, &b, Some("m1"), Some("m2"));
    assert!(r.insufficient, "line-exact key must not merge: {r:?}");
    assert_eq!(r.capture_recapture, None);
}

#[test]
fn two_findings_one_shared_estimates_population() {
    // |A|=2, |B|=2, intersection=1 → N = 4.
    let a = vec![
        finding(
            "F1",
            ("src/lib.rs", 10),
            (FindingKind::Presence, EvidenceLevel::E0),
            "q",
        ),
        finding(
            "F2",
            ("src/lib.rs", 40),
            (FindingKind::Presence, EvidenceLevel::E0),
            "q",
        ),
    ];
    let b = vec![
        finding(
            "F9",
            ("src/lib.rs", 10),
            (FindingKind::Presence, EvidenceLevel::E0),
            "q",
        ),
        finding(
            "F8",
            ("src/lib.rs", 70),
            (FindingKind::Presence, EvidenceLevel::E0),
            "q",
        ),
    ];
    let r = overlap(&a, &b, Some("m1"), Some("m2"));
    assert_eq!(r.capture_recapture, Some(4.0));
    assert!(!r.insufficient);
}
