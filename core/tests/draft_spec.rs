use magicmtn_engine::agent::authoring::{DraftSpec, Implementation};
use uuid::Uuid;

fn spec() -> DraftSpec {
    DraftSpec {
        schema_version: 1,
        name: "Reviewer".into(),
        description: String::new(),
        category: String::new(),
        instructions: "Review code".into(),
        output_guidance: String::new(),
        examples: vec![],
        implementation: Implementation::default(),
        capabilities: vec!["sandbox_commands".into()],
        model_ids: vec![],
        default_model_id: None,
        compute_ids: vec![],
        default_compute_id: None,
    }
}

#[test]
fn normalize_preserves_prompt_and_deduplicates_resource_choices() {
    let mut draft = spec();
    let id = Uuid::new_v4();
    draft.name = "  Reviewer  ".into();
    draft.description = "  Description  ".into();
    draft.category = "  Engineering  ".into();
    draft.instructions = "  Preserve whitespace  ".into();
    draft.model_ids = vec![id, id];
    draft.compute_ids = vec![id, id];
    draft.default_model_id = Some(id);
    draft.default_compute_id = Some(id);
    draft.normalize();
    draft.validate().unwrap();
    assert_eq!(draft.name, "Reviewer");
    assert_eq!(draft.description, "Description");
    assert_eq!(draft.category, "Engineering");
    assert_eq!(draft.model_ids, vec![id]);
    assert_eq!(draft.compute_ids, vec![id]);
    assert_eq!(draft.prompt(), "  Preserve whitespace  ");
    draft.output_guidance = "Return findings".into();
    assert_eq!(
        draft.prompt(),
        "  Preserve whitespace  \n\nExpected output:\nReturn findings"
    );
}

#[test]
fn rejects_invalid_draft_fields_and_accepts_limits() {
    let valid = spec();
    valid.validate().unwrap();
    let mut invalid = vec![];
    let mut d = valid.clone();
    d.schema_version = 2;
    invalid.push(d);
    let mut d = valid.clone();
    d.name.clear();
    invalid.push(d);
    let mut d = valid.clone();
    d.name = "é".repeat(121);
    invalid.push(d);
    let mut d = valid.clone();
    d.description = "a".repeat(2001);
    invalid.push(d);
    let mut d = valid.clone();
    d.category = "a".repeat(121);
    invalid.push(d);
    let mut d = valid.clone();
    d.instructions = "a".repeat(100001);
    invalid.push(d);
    let mut d = valid.clone();
    d.output_guidance = "a".repeat(5001);
    invalid.push(d);
    let mut d = valid.clone();
    d.instructions = "a".repeat(100000);
    d.output_guidance = "b".into();
    invalid.push(d);
    let mut d = valid.clone();
    d.examples = vec!["task".into(); 7];
    invalid.push(d);
    let mut d = valid.clone();
    d.examples = vec!["x".repeat(2001)];
    invalid.push(d);
    let mut d = valid.clone();
    d.implementation.adapter_version = "unknown".into();
    invalid.push(d);
    let mut d = valid.clone();
    d.capabilities.clear();
    invalid.push(d);
    let mut d = valid.clone();
    d.model_ids = vec![Uuid::nil()];
    invalid.push(d);
    let mut d = valid.clone();
    d.compute_ids = vec![Uuid::nil()];
    invalid.push(d);
    let mut d = valid.clone();
    d.default_model_id = Some(Uuid::new_v4());
    invalid.push(d);
    let mut d = valid.clone();
    d.default_compute_id = Some(Uuid::new_v4());
    invalid.push(d);
    let mut d = valid.clone();
    d.model_ids = (0..101).map(|_| Uuid::new_v4()).collect();
    invalid.push(d);
    for draft in invalid {
        assert!(
            draft.validate().is_err(),
            "accepted invalid draft: {draft:?}"
        );
    }
    let mut boundary = valid;
    boundary.name = "é".repeat(120);
    boundary.description = "a".repeat(2000);
    boundary.category = "a".repeat(120);
    boundary.examples = vec!["x".repeat(2000); 6];
    boundary.validate().unwrap();
}
