use super::*;

#[test]
fn evidence_limit_preserves_boundaries_and_unicode() {
    let blocks = vec!["甲".repeat(4096), "乙".repeat(4095)];
    assert_eq!(limit_evidence(blocks.clone()), (blocks.clone(), true));
    let (limited, complete) = limit_evidence(vec![blocks[0].clone(), "乙".repeat(4096)]);
    assert!(!complete);
    assert_eq!(limited, blocks);
    let (limited, complete) = limit_evidence(vec!["x".repeat(8192), "y".into()]);
    assert!(!complete);
    assert_eq!(limited, vec!["x".repeat(8192)]);
}
