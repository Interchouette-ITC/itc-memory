//! Deterministic FR+EN retrieval evaluation harness reporting Recall@5 and MRR.

use itc_memory_core::DatabaseConfig;
use itc_memory_db::{
    CheckpointInput, MIGRATOR, connect, context_pack, record_checkpoint, record_decision,
};
use serde::Deserialize;
use sqlx::{
    Executor, PgPool,
    postgres::{PgConnectOptions, PgPoolOptions},
};
use uuid::Uuid;

const FIXTURE_JSON: &str = include_str!("fixtures/retrieval_eval_queries.json");
const PROJECT_SLUG: &str = "eval-fixture";

#[derive(Debug, Deserialize)]
struct EvalFixture {
    documents: Vec<FixtureDocument>,
    decisions: Vec<FixtureDecision>,
    checkpoints: Vec<FixtureCheckpoint>,
    queries: Vec<EvalQuery>,
}

#[derive(Debug, Deserialize)]
struct FixtureDocument {
    path: String,
    document_kind: String,
    title: String,
    content: String,
}

#[derive(Debug, Deserialize)]
struct FixtureDecision {
    title: String,
    rationale: String,
}

#[derive(Debug, Deserialize)]
struct FixtureCheckpoint {
    title: String,
    summary: String,
}

#[derive(Debug, Deserialize)]
struct EvalQuery {
    id: String,
    lang: String,
    scope: String,
    query: String,
    expected_path: String,
}

#[derive(Default)]
struct Metrics {
    total: usize,
    hits_at_5: usize,
    reciprocal_rank_sum: f64,
}

impl Metrics {
    fn record(&mut self, rank: Option<usize>) {
        self.total += 1;
        if let Some(rank) = rank {
            if rank <= 5 {
                self.hits_at_5 += 1;
            }
            #[allow(clippy::cast_precision_loss)]
            {
                self.reciprocal_rank_sum += 1.0 / rank as f64;
            }
        }
    }

    fn recall_at_5(&self) -> f64 {
        if self.total == 0 {
            0.0
        } else {
            #[allow(clippy::cast_precision_loss)]
            {
                self.hits_at_5 as f64 / self.total as f64
            }
        }
    }

    fn mrr(&self) -> f64 {
        if self.total == 0 {
            0.0
        } else {
            #[allow(clippy::cast_precision_loss)]
            {
                self.reciprocal_rank_sum / self.total as f64
            }
        }
    }
}

#[tokio::test]
async fn evaluates_fr_and_en_retrieval_recall_and_mrr() -> anyhow::Result<()> {
    itc_memory_core::load_environment()?;
    let config = DatabaseConfig::from_environment()?;
    let admin = connect(&config).await?;
    let schema = format!("itc_eval_test_{}", Uuid::new_v4().simple());
    admin
        .execute(format!("CREATE SCHEMA \"{schema}\"").as_str())
        .await?;

    let result = run_eval(&config, &schema).await;
    admin
        .execute(format!("DROP SCHEMA IF EXISTS \"{schema}\" CASCADE").as_str())
        .await?;
    result
}

async fn run_eval(config: &DatabaseConfig, schema: &str) -> anyhow::Result<()> {
    let options = PgConnectOptions::new()
        .host(&config.host)
        .port(config.port)
        .username(&config.user)
        .password(&config.password)
        .database(&config.database)
        .options([("search_path", schema)]);
    let pool: PgPool = PgPoolOptions::new()
        .max_connections(2)
        .connect_with(options)
        .await?;
    MIGRATOR.run(&pool).await?;

    let fixture: EvalFixture = serde_json::from_str(FIXTURE_JSON)?;
    seed_fixture(&pool, &fixture).await?;

    let include_personal = std::env::var("ITC_MEMORY_EVAL_INCLUDE_PERSONAL")
        .is_ok_and(|value| value == "1" || value.eq_ignore_ascii_case("true"));

    let mut overall = Metrics::default();
    let mut en = Metrics::default();
    let mut fr = Metrics::default();
    let mut skipped_personal = 0usize;

    for query in &fixture.queries {
        if query.scope == "personal" && !include_personal {
            skipped_personal += 1;
            continue;
        }
        let pack = context_pack(&pool, PROJECT_SLUG, &query.query, 16_000).await?;
        let rank = pack
            .sources
            .iter()
            .position(|source| source.path == query.expected_path)
            .map(|idx| idx + 1);
        if rank.is_none_or(|value| value > 5) {
            eprintln!(
                "eval miss [{}] ({}): expected {} for {:?}, got {:?}",
                query.id,
                query.lang,
                query.expected_path,
                query.query,
                pack.sources
                    .iter()
                    .take(5)
                    .map(|s| &s.path)
                    .collect::<Vec<_>>()
            );
        }
        overall.record(rank);
        match query.lang.as_str() {
            "en" => en.record(rank),
            "fr" => fr.record(rank),
            _ => {}
        }
    }

    println!(
        "Retrieval eval baseline (skipped_personal={skipped_personal}):\n\
         - Overall (n={}): Recall@5={:.3}, MRR={:.3}\n\
         - EN      (n={}): Recall@5={:.3}, MRR={:.3}\n\
         - FR      (n={}): Recall@5={:.3}, MRR={:.3}",
        overall.total,
        overall.recall_at_5(),
        overall.mrr(),
        en.total,
        en.recall_at_5(),
        en.mrr(),
        fr.total,
        fr.recall_at_5(),
        fr.mrr(),
    );

    assert!(overall.total >= 24, "expected at least 24 project queries");
    assert!(
        overall.recall_at_5() >= 0.70,
        "overall Recall@5 {:.3} dropped below 0.70",
        overall.recall_at_5()
    );
    assert!(
        overall.mrr() >= 0.50,
        "overall MRR {:.3} dropped below 0.50",
        overall.mrr()
    );
    Ok(())
}

async fn seed_fixture(pool: &PgPool, fixture: &EvalFixture) -> anyhow::Result<()> {
    let project_id = Uuid::new_v4();
    let repo_id = Uuid::new_v4();
    let location_id = Uuid::new_v4();
    sqlx::query("INSERT INTO projects (id, slug, display_name) VALUES ($1, $2, 'Eval Fixture')")
        .bind(project_id)
        .bind(PROJECT_SLUG)
        .execute(pool)
        .await?;
    sqlx::query(
        "INSERT INTO repositories (id, project_id, display_name) VALUES ($1, $2, 'eval-repo')",
    )
    .bind(repo_id)
    .bind(project_id)
    .execute(pool)
    .await?;
    sqlx::query(
        "INSERT INTO repository_locations (id, repository_id, machine_name, root_path, git_dir_path) VALUES ($1, $2, 'eval', '/eval-repo', '/eval-repo/.git')",
    )
    .bind(location_id)
    .bind(repo_id)
    .execute(pool)
    .await?;

    for (idx, doc) in fixture.documents.iter().enumerate() {
        let doc_id = Uuid::new_v4();
        let rev_id = Uuid::new_v4();
        let byte_size = i64::try_from(doc.content.len()).unwrap_or(i64::MAX);
        sqlx::query(
            "INSERT INTO source_documents (id, project_id, repository_location_id, path, document_kind, title, is_current, freshness_status) VALUES ($1, $2, $3, $4, $5, $6, true, 'current')",
        )
        .bind(doc_id)
        .bind(project_id)
        .bind(location_id)
        .bind(&doc.path)
        .bind(&doc.document_kind)
        .bind(&doc.title)
        .execute(pool)
        .await?;
        sqlx::query(
            "INSERT INTO document_revisions (id, source_document_id, content_hash, byte_size, is_current) VALUES ($1, $2, $3, $4, true)",
        )
        .bind(rev_id)
        .bind(doc_id)
        .bind(format!("eval-hash-{idx}"))
        .bind(byte_size)
        .execute(pool)
        .await?;
        sqlx::query(
            "INSERT INTO document_chunks (id, document_revision_id, ordinal, heading, content, start_line, end_line) VALUES ($1, $2, 0, $3, $4, 1, 10)",
        )
        .bind(Uuid::new_v4())
        .bind(rev_id)
        .bind(&doc.title)
        .bind(&doc.content)
        .execute(pool)
        .await?;
    }
    for decision in &fixture.decisions {
        record_decision(
            pool,
            PROJECT_SLUG,
            &decision.title,
            &decision.rationale,
            None,
            None,
        )
        .await?;
    }
    for checkpoint in &fixture.checkpoints {
        record_checkpoint(
            pool,
            CheckpointInput {
                project: PROJECT_SLUG,
                title: &checkpoint.title,
                summary: &checkpoint.summary,
                next_steps: "",
                blockers: "",
                task_id: None,
                session_id: None,
            },
        )
        .await?;
    }
    Ok(())
}
