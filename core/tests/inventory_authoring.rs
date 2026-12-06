#![cfg(feature = "postgres-tests")]

//! Exercise committed inventory and revision transactions against isolated databases.
use axum::http::StatusCode;
use magicmtn_contracts::{compute::*, configuration::*, models::*};
use magicmtn_engine::{
    agent::definition::{self, Actor},
    auth::Principal,
    compute, models,
};
use serde_json::{json, Value};
use sqlx::PgPool;
use uuid::Uuid;

async fn inventory(pool: &PgPool) -> (Uuid, Uuid) {
    let p = Principal::local();
    let mut model: Value = serde_json::from_str(include_str!(
        "../../tests/fixtures/harness-models-configuration-requests.example.json"
    ))
    .unwrap();
    model = model["inventory_create"].clone();
    model["task_type"] = json!("chat");
    model["capabilities"]["tasks"] = json!(["chat"]);
    model["capabilities"]["tool_calls"] = json!(true);
    let request = CreateModel::parse(model.clone()).unwrap();
    let created = models::create(pool, &p, request.clone()).await.unwrap();
    assert_eq!(created.outcome, "created");
    assert_eq!(
        models::create(pool, &p, request).await.unwrap().outcome,
        "replayed"
    );
    model["display_name"] = json!("Conflicting retry");
    assert_eq!(
        models::create(pool, &p, CreateModel::parse(model).unwrap())
            .await
            .unwrap_err()
            .0,
        StatusCode::CONFLICT
    );
    let mut update = UpdateModel {
        fields: created.model.fields.clone(),
        expected_generation: created.model.generation,
        idempotency_key: "model-noop".into(),
    };
    assert_eq!(
        models::update(pool, &p, created.model.id, update.clone())
            .await
            .unwrap()
            .outcome,
        "unchanged"
    );
    update.idempotency_key = "model-edit".into();
    update.fields.description = "Updated model".into();
    let edited = models::update(pool, &p, created.model.id, update.clone())
        .await
        .unwrap();
    assert_eq!(edited.model.generation, created.model.generation + 1);
    assert_eq!(
        models::update(pool, &p, created.model.id, update.clone())
            .await
            .unwrap()
            .outcome,
        "replayed"
    );
    update.idempotency_key = "model-stale".into();
    assert_eq!(
        models::update(pool, &p, created.model.id, update)
            .await
            .unwrap_err()
            .0,
        StatusCode::CONFLICT
    );
    assert_eq!(
        models::list(pool, &p).await.unwrap().models[0]
            .fields
            .description,
        "Updated model"
    );

    let fixture: Value =
        serde_json::from_str(include_str!("../../tests/fixtures/compute-examples.json")).unwrap();
    let request = CreateCompute::parse(fixture["registration_create"].clone()).unwrap();
    let created_compute = compute::create(pool, &p, request.clone()).await.unwrap();
    assert_eq!(created_compute.outcome, "created");
    assert_eq!(
        compute::create(pool, &p, request).await.unwrap().outcome,
        "replayed"
    );
    let mut update = UpdateCompute {
        fields: created_compute.compute.fields.clone(),
        expected_generation: created_compute.compute.generation,
        idempotency_key: "compute-noop".into(),
    };
    assert_eq!(
        compute::update(pool, &p, created_compute.compute.id, update.clone())
            .await
            .unwrap()
            .outcome,
        "unchanged"
    );
    update.idempotency_key = "compute-edit".into();
    update.fields.description = "Updated compute".into();
    let edited = compute::update(pool, &p, created_compute.compute.id, update.clone())
        .await
        .unwrap();
    assert_eq!(
        edited.compute.generation,
        created_compute.compute.generation + 1
    );
    assert_eq!(
        compute::update(pool, &p, created_compute.compute.id, update.clone())
            .await
            .unwrap()
            .outcome,
        "replayed"
    );
    update.idempotency_key = "compute-stale".into();
    assert_eq!(
        compute::update(pool, &p, created_compute.compute.id, update)
            .await
            .unwrap_err()
            .0,
        StatusCode::CONFLICT
    );
    assert_eq!(compute::list(pool, &p).await.unwrap().compute.len(), 1);
    let mut denied = p.clone();
    denied.principal_ref = "service:denied".into();
    denied.actions.clear();
    assert_eq!(
        compute::list(pool, &denied).await.unwrap_err().0,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        models::list(pool, &denied).await.unwrap_err().0,
        StatusCode::FORBIDDEN
    );
    (created.model.id, created_compute.compute.id)
}

#[sqlx::test(migrator = "magicmtn_engine::schema::MIGRATOR")]
async fn inventory_retries_and_optimistic_concurrency(pool: PgPool) {
    inventory(&pool).await;
}

#[sqlx::test(migrator = "magicmtn_engine::schema::MIGRATOR")]
async fn revision_publication_and_rollback(pool: PgPool) {
    let (model, compute) = inventory(&pool).await;
    let id = Uuid::new_v4();
    let runtime = magicmtn_engine::agent::runtime::interactive_runtime("ubuntu:24.04");
    sqlx::query("INSERT INTO harnesses(id,name,workflow) VALUES($1,'Review agent','interactive')")
        .bind(id)
        .execute(&pool)
        .await
        .unwrap();
    let request = SaveRequest {
        expected_base_revision_id: None,
        expected_active_revision_id: None,
        changes: Changes {
            model_selection: Some(ModelSelection {
                model_ids: vec![model],
                default_model_id: model,
                refresh_snapshots: false,
            }),
            compute_selection: Some(ComputeSelection {
                compute_ids: vec![compute],
                default_compute_id: compute,
                refresh_snapshots: false,
            }),
            prompt: Some(PromptChange {
                system_prompt: "Review the code".into(),
                library_prompt_id: None,
                expected_library_content_digest: None,
                update_library: false,
            }),
            runtime: Some(runtime),
        },
        activation: Activation::Required,
        idempotency_key: "initial-save".into(),
    };
    let published = definition::save(&pool, Actor::Local, id, request.clone())
        .await
        .unwrap();
    assert_eq!(
        definition::save(&pool, Actor::Local, id, request)
            .await
            .unwrap(),
        published
    );
    let revision: Uuid = serde_json::from_value(published["revision_id"].clone()).unwrap();
    assert_eq!(published["active_revision_id"], json!(revision));
    let current = definition::read_configuration(&pool, Actor::Local, id)
        .await
        .unwrap();
    assert_eq!(current["artifact"]["system_prompt"], "Review the code");
    let request = SaveRequest {
        expected_base_revision_id: Some(revision),
        expected_active_revision_id: Some(revision),
        changes: Changes {
            prompt: Some(PromptChange {
                system_prompt: "Second revision".into(),
                library_prompt_id: None,
                expected_library_content_digest: None,
                update_library: false,
            }),
            ..Default::default()
        },
        activation: Activation::Required,
        idempotency_key: "second".into(),
    };
    let second = definition::save(&pool, Actor::Local, id, request.clone())
        .await
        .unwrap();
    assert_ne!(second["revision_id"], json!(revision));
    assert_eq!(
        definition::save(&pool, Actor::Local, id, request)
            .await
            .unwrap(),
        second
    );
    let head: Uuid = serde_json::from_value(second["revision_id"].clone()).unwrap();
    let request = ActivationRequest {
        expected_base_revision_id: Some(head),
        expected_active_revision_id: Some(head),
        revision_id: revision,
        idempotency_key: "rollback".into(),
    };
    let rollback = definition::activate(&pool, Actor::Local, id, request.clone(), true)
        .await
        .unwrap();
    assert_eq!(rollback["active_revision_id"], json!(revision));
    assert_eq!(
        definition::activate(&pool, Actor::Local, id, request, true)
            .await
            .unwrap(),
        rollback
    );
    let metadata = MetadataRequest {
        name: "Renamed".into(),
        description: Some("Reviewed".into()),
        expected_metadata_generation: 1,
        idempotency_key: "metadata".into(),
    };
    let updated = definition::patch_metadata(&pool, Actor::Local, id, metadata.clone())
        .await
        .unwrap();
    assert_eq!(updated["outcome"], "updated");
    assert_eq!(
        definition::patch_metadata(&pool, Actor::Local, id, metadata)
            .await
            .unwrap(),
        updated
    );
    // Selecting the same resources retains their frozen snapshots and revision.
    let noop = SaveRequest {
        expected_base_revision_id: Some(head),
        expected_active_revision_id: Some(revision),
        changes: Changes {
            model_selection: Some(ModelSelection {
                model_ids: vec![model],
                default_model_id: model,
                refresh_snapshots: false,
            }),
            compute_selection: Some(ComputeSelection {
                compute_ids: vec![compute],
                default_compute_id: compute,
                refresh_snapshots: false,
            }),
            ..Default::default()
        },
        activation: Activation::Draft,
        idempotency_key: "same-selection".into(),
    };
    let unchanged = definition::save(&pool, Actor::Local, id, noop.clone())
        .await
        .unwrap();
    assert_eq!(unchanged["outcome"], "unchanged");
    assert_eq!(unchanged["revision_id"], json!(head));
    let prompt_id = Uuid::new_v4();
    sqlx::query("INSERT INTO system_prompts(id,harness_id,name,content) VALUES($1,$2,'Review','Library prompt')")
        .bind(prompt_id).bind(id).execute(&pool).await.unwrap();
    let mut request = noop;
    request.idempotency_key = "library-prompt".into();
    request.changes.prompt = Some(PromptChange {
        system_prompt: "Updated library prompt".into(),
        library_prompt_id: Some(prompt_id),
        expected_library_content_digest: Some("stale".into()),
        update_library: true,
    });
    assert_eq!(
        definition::save(&pool, Actor::Local, id, request.clone())
            .await
            .unwrap_err()
            .0,
        StatusCode::CONFLICT
    );
    request
        .changes
        .prompt
        .as_mut()
        .unwrap()
        .expected_library_content_digest = Some(definition::content_digest("Library prompt"));
    let saved = definition::save(&pool, Actor::Local, id, request.clone())
        .await
        .unwrap();
    let content: String = sqlx::query_scalar("SELECT content FROM system_prompts WHERE id=$1")
        .bind(prompt_id)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(content, "Updated library prompt");
    let current = definition::read_configuration(&pool, Actor::Local, id)
        .await
        .unwrap();
    assert_eq!(
        current["artifact"]["prompt_provenance"]["library_prompt_id"],
        json!(prompt_id)
    );
    assert_eq!(current["active_revision_id"], json!(revision));
    request.expected_base_revision_id =
        serde_json::from_value(saved["revision_id"].clone()).unwrap();
    request.idempotency_key = "library-noop".into();
    let prompt = request.changes.prompt.as_mut().unwrap();
    prompt.update_library = false;
    prompt.expected_library_content_digest = Some(definition::content_digest(&content));
    request
        .changes
        .model_selection
        .as_mut()
        .unwrap()
        .refresh_snapshots = true;
    request
        .changes
        .compute_selection
        .as_mut()
        .unwrap()
        .refresh_snapshots = true;
    assert_eq!(
        definition::save(&pool, Actor::Local, id, request)
            .await
            .unwrap()["outcome"],
        "unchanged"
    );
}

#[sqlx::test(migrator = "magicmtn_engine::schema::MIGRATOR")]
async fn inventory_http_contract(pool: PgPool) {
    use axum::{
        body::{to_bytes, Body},
        http::Request,
        Router,
    };
    use magicmtn_engine::auth::AuthPolicy;
    use tower::ServiceExt;
    let (model, compute) = inventory(&pool).await;
    let router: Router = models::router(models::ModelApiState {
        pool: pool.clone(),
        auth: AuthPolicy::local(),
    })
    .merge(compute::router(compute::ComputeApiState {
        pool: pool.clone(),
        auth: AuthPolicy::local(),
    }));
    for path in ["/v1/models", "/v1/compute"] {
        let response = router
            .clone()
            .oneshot(Request::builder().uri(path).body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(response.headers()["cache-control"], "no-store");
        assert_eq!(response.headers()["vary"], "Authorization");
        let body: Value =
            serde_json::from_slice(&to_bytes(response.into_body(), 65536).await.unwrap()).unwrap();
        assert_eq!(
            body.as_object()
                .unwrap()
                .values()
                .next()
                .unwrap()
                .as_array()
                .unwrap()
                .len(),
            1
        );
    }
    let p = Principal::local();
    let fields = models::list(&pool, &p).await.unwrap().models.remove(0);
    let update = UpdateModel {
        fields: fields.fields,
        expected_generation: fields.generation,
        idempotency_key: "http-model".into(),
    };
    let fields = compute::list(&pool, &p).await.unwrap().compute.remove(0);
    let compute_update = UpdateCompute {
        fields: fields.fields,
        expected_generation: fields.generation,
        idempotency_key: "http-compute".into(),
    };
    for (path, body) in [
        (format!("/v1/models/{model}"), json!(update)),
        (format!("/v1/compute/{compute}"), json!(compute_update)),
    ] {
        let response = router
            .clone()
            .oneshot(
                Request::builder()
                    .method("PATCH")
                    .uri(&path)
                    .header("content-type", "application/json")
                    .body(Body::from(body.to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let response = router
            .clone()
            .oneshot(
                Request::builder()
                    .method("PATCH")
                    .uri(path)
                    .header("content-type", "application/json")
                    .body(Body::from("{}"))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
    }
}
