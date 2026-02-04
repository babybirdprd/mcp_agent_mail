use std::path::{Path, PathBuf};
use git2::{Repository, Signature};
use anyhow::{Result, Context};
use std::fs;
use tracing::info;

#[derive(Clone)]
pub struct Settings {
    pub storage_root: PathBuf,
    pub git_author_name: String,
    pub git_author_email: String,
}

pub struct ProjectArchive {
    pub settings: Settings,
    pub slug: String,
    pub root: PathBuf,
    pub repo_root: PathBuf,
}

impl ProjectArchive {
    pub fn new(settings: Settings, slug: String) -> Self {
        let repo_root = settings.storage_root.clone();
        let root = repo_root.join("projects").join(&slug);
        Self {
            settings,
            slug,
            root,
            repo_root,
        }
    }

    pub fn ensure_archive(settings: Settings, slug: String) -> Result<Self> {
        let repo_root = settings.storage_root.clone();
        fs::create_dir_all(&repo_root).context("Failed to create storage root")?;

        let repo = match Repository::open(&repo_root) {
            Ok(repo) => repo,
            Err(_) => {
                info!("Initializing new git repository at {:?}", repo_root);
                Repository::init(&repo_root).context("Failed to init repo")?
            }
        };

        // Configure repo (e.g. gpgsign = false) if needed, using git config.
        {
            let mut config = repo.config()?;
            config.set_bool("commit.gpgsign", false)?;
        }

        let archive = Self::new(settings, slug);
        fs::create_dir_all(&archive.root).context("Failed to create project root")?;

        Ok(archive)
    }

    pub fn commit(&self, message: &str, rel_paths: &[&str]) -> Result<()> {
        let repo = Repository::open(&self.repo_root)?;
        let mut index = repo.index()?;

        for path in rel_paths {
            let p = Path::new(path);
            index.add_path(p)?;
        }

        let oid = index.write_tree()?;
        let tree = repo.find_tree(oid)?;

        let sig = Signature::now(&self.settings.git_author_name, &self.settings.git_author_email)?;

        let parent_commit = match repo.head() {
            Ok(head) => {
                let target = head.target().unwrap();
                Some(repo.find_commit(target)?)
            },
            Err(_) => None, // Initial commit
        };

        let parents = match &parent_commit {
            Some(c) => vec![c],
            None => vec![],
        };

        repo.commit(
            Some("HEAD"),
            &sig,
            &sig,
            message,
            &tree,
            &parents,
        )?;

        Ok(())
    }
}
