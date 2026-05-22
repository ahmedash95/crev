use std::process::Command;

use crate::config::ProjectTarget;
use crate::mr::{parse_mr_list, MergeRequest};

#[derive(Debug, Clone)]
pub struct GlabClient {
    target: ProjectTarget,
}

impl GlabClient {
    pub fn new(target: ProjectTarget) -> Self {
        Self { target }
    }

    pub fn list_open_mrs(&self) -> anyhow::Result<Vec<MergeRequest>> {
        let mut command = Command::new("glab");
        command.args(["mr", "list", "--output", "json", "--per-page", "100"]);

        match &self.target {
            ProjectTarget::CurrentDir => {}
            ProjectTarget::LocalDir(path) => {
                command.current_dir(path);
            }
            ProjectTarget::GitLabRepo(repo) => {
                command.args(["-R", repo]);
            }
        }

        let output = command
            .output()
            .map_err(|error| anyhow::anyhow!("failed to run glab: {error}"))?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            anyhow::bail!("glab mr list failed: {}", stderr.trim());
        }

        let stdout = String::from_utf8(output.stdout)?;
        parse_mr_list(&stdout)
    }

    pub fn fetch_mr_diff(&self, iid: u64) -> anyhow::Result<String> {
        let mut command = Command::new("glab");
        command.args([
            "mr",
            "diff",
            &iid.to_string(),
            "--color=never",
            "--raw",
        ]);

        match &self.target {
            ProjectTarget::CurrentDir => {}
            ProjectTarget::LocalDir(path) => {
                command.current_dir(path);
            }
            ProjectTarget::GitLabRepo(repo) => {
                command.args(["-R", repo]);
            }
        }

        let output = command
            .output()
            .map_err(|error| anyhow::anyhow!("failed to run glab: {error}"))?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            anyhow::bail!("glab mr diff failed: {}", stderr.trim());
        }

        Ok(String::from_utf8(output.stdout)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn list_open_mrs_parses_json_from_glab() {
        if std::env::var("CREV_RUN_GLAB_TESTS").is_err() {
            return;
        }

        let client = GlabClient::new(ProjectTarget::GitLabRepo("gitlab-org/cli".into()));
        let mrs = client.list_open_mrs().expect("glab mr list");
        assert!(!mrs.is_empty());
    }

    #[test]
    fn fetch_mr_diff_returns_patch_from_glab() {
        if std::env::var("CREV_RUN_GLAB_TESTS").is_err() {
            return;
        }

        let client = GlabClient::new(ProjectTarget::GitLabRepo("gitlab-org/cli".into()));
        let mrs = client.list_open_mrs().expect("glab mr list");
        let iid = mrs[0].iid;
        let patch = client.fetch_mr_diff(iid).expect("glab mr diff");
        assert!(patch.contains("diff --git"));
    }
}
