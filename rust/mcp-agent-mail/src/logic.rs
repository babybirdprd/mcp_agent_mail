use crate::models::{Project, Agent};
use crate::storage::{ProjectArchive, Settings};
use sqlx::SqlitePool;
use anyhow::{Result, Context};
use chrono::Utc;

pub struct Logic {
    pool: SqlitePool,
    settings: Settings,
}

impl Logic {
    pub fn new(pool: SqlitePool, settings: Settings) -> Self {
        Self { pool, settings }
    }

    pub async fn ensure_project(&self, human_key: &str) -> Result<Project> {
        let slug = slugify(human_key);

        // Ensure storage archive
        let _archive = ProjectArchive::ensure_archive(self.settings.clone(), slug.clone())?;

        // Upsert project in DB
        let now = Utc::now().naive_utc();
        let project = sqlx::query_as::<_, Project>(
            r#"
            INSERT INTO projects (slug, human_key, created_at)
            VALUES (?, ?, ?)
            ON CONFLICT(slug) DO UPDATE SET human_key = excluded.human_key
            RETURNING id, slug, human_key, created_at
            "#
        )
        .bind(&slug)
        .bind(human_key)
        .bind(now)
        .fetch_one(&self.pool)
        .await
        .context("Failed to upsert project")?;

        Ok(project)
    }

    pub async fn register_agent(
        &self,
        project_key: &str,
        program: &str,
        model: &str,
        name: Option<String>,
        task_description: Option<String>,
    ) -> Result<Agent> {
        // Resolve project
        let project = self.ensure_project(project_key).await?;
        let project_id = project.id.ok_or_else(|| anyhow::anyhow!("Project ID missing"))?;

        let agent_name = name.unwrap_or_else(|| generate_agent_name());
        let description = task_description.unwrap_or_default();
        let now = Utc::now().naive_utc();

        let agent = sqlx::query_as::<_, Agent>(
            r#"
            INSERT INTO agents (project_id, name, program, model, task_description, inception_ts, last_active_ts)
            VALUES (?, ?, ?, ?, ?, ?, ?)
            ON CONFLICT(project_id, name) DO UPDATE SET
                program = excluded.program,
                model = excluded.model,
                task_description = excluded.task_description,
                last_active_ts = excluded.last_active_ts
            RETURNING id, project_id, name, program, model, task_description, inception_ts, last_active_ts, attachments_policy, contact_policy
            "#
        )
        .bind(project_id)
        .bind(&agent_name)
        .bind(program)
        .bind(model)
        .bind(&description)
        .bind(now)
        .bind(now)
        .fetch_one(&self.pool)
        .await
        .context("Failed to upsert agent")?;

        // Write profile to git
        let archive = ProjectArchive::ensure_archive(self.settings.clone(), project.slug.clone())?;

        let agent_dir = archive.root.join("agents").join(&agent_name);
        std::fs::create_dir_all(&agent_dir).context("Failed to create agent directory")?;

        let profile_path = agent_dir.join("profile.json");
        let profile_json = serde_json::to_string_pretty(&agent).context("Failed to serialize agent")?;
        std::fs::write(&profile_path, profile_json).context("Failed to write profile.json")?;

        let rel_path = format!("projects/{}/agents/{}/profile.json", project.slug, agent_name);
        archive.commit(&format!("Register agent {}", agent_name), &[&rel_path])?;

        Ok(agent)
    }
}

// Helpers
fn slugify(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { '-' })
        .collect::<String>()
        .trim_matches('-')
        .to_string()
}

fn generate_agent_name() -> String {
    use uuid::Uuid;
    format!("Agent-{}", Uuid::new_v4().simple().to_string().chars().take(8).collect::<String>())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use sqlx::sqlite::SqlitePoolOptions;

    async fn setup() -> (Logic, String) {
        // Setup in-memory DB
        let pool = SqlitePoolOptions::new()
            .connect("sqlite::memory:")
            .await
            .unwrap();

        sqlx::migrate!("./migrations")
            .run(&pool)
            .await
            .unwrap();

        // Setup temp git dir
        let temp_dir = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        fs::create_dir_all(&temp_dir).unwrap();

        // Initialize git repo
        let _ = git2::Repository::init(&temp_dir).unwrap();

        let settings = Settings {
            storage_root: temp_dir.clone(),
            git_author_name: "Test User".to_string(),
            git_author_email: "test@example.com".to_string(),
        };

        (Logic::new(pool, settings), temp_dir.to_string_lossy().to_string())
    }

    #[tokio::test]
    async fn test_ensure_project_and_register_agent() {
        let (logic, temp_dir) = setup().await;

        // Test ensure_project
        let project = logic.ensure_project("My Project").await.expect("ensure_project failed");
        assert_eq!(project.human_key, "My Project");
        assert_eq!(project.slug, "my-project");

        // Test register_agent
        let agent = logic.register_agent(
            "My Project",
            "test_program",
            "test_model",
            Some("Agent007".to_string()),
            Some("Description".to_string())
        ).await.expect("register_agent failed");

        assert_eq!(agent.name, "Agent007");
        assert_eq!(agent.program, "test_program");

        // Cleanup
        let _ = fs::remove_dir_all(temp_dir);
    }
}
