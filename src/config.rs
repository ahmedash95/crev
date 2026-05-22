use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProjectTarget {
    CurrentDir,
    LocalDir(PathBuf),
    GitLabRepo(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    pub target: ProjectTarget,
}

impl ProjectTarget {
    pub fn parse(value: &str) -> anyhow::Result<Self> {
        if is_local_path(value) {
            let path = resolve_local_path(value);
            let canonical = path
                .canonicalize()
                .map_err(|_| anyhow::anyhow!("local path not found: {value}"))?;
            if !canonical.is_dir() {
                anyhow::bail!("local path is not a directory: {value}");
            }
            return Ok(Self::LocalDir(canonical));
        }

        Ok(Self::GitLabRepo(value.to_string()))
    }

    pub fn label(&self) -> String {
        match self {
            Self::CurrentDir => "current repo".to_string(),
            Self::LocalDir(path) => path.display().to_string(),
            Self::GitLabRepo(repo) => repo.clone(),
        }
    }
}

fn is_local_path(value: &str) -> bool {
    Path::new(value).is_absolute()
        || value.starts_with("./")
        || value.starts_with("../")
        || value.starts_with("~/")
        || value == "~"
}

fn resolve_local_path(value: &str) -> PathBuf {
    if value == "~" {
        return home_dir().unwrap_or_else(|| PathBuf::from(value));
    }

    if let Some(rest) = value.strip_prefix("~/") {
        return home_dir()
            .map(|home| home.join(rest))
            .unwrap_or_else(|| PathBuf::from(value));
    }

    PathBuf::from(value)
}

fn home_dir() -> Option<PathBuf> {
    std::env::var_os("HOME").map(PathBuf::from)
}

impl Config {
    pub fn from_args(args: impl IntoIterator<Item = String>) -> Result<Self, String> {
        let mut project_path = None;
        let mut args = args.into_iter();

        while let Some(arg) = args.next() {
            match arg.as_str() {
                "--path" => {
                    let value = args.next().ok_or(
                        "--path requires a value (local directory or OWNER/REPO)".to_string(),
                    )?;
                    project_path = Some(value);
                }
                value if value.starts_with("--path=") => {
                    let path = value
                        .strip_prefix("--path=")
                        .filter(|path| !path.is_empty())
                        .ok_or(
                            "--path requires a value (local directory or OWNER/REPO)".to_string(),
                        )?;
                    project_path = Some(path.to_string());
                }
                "--version" | "-V" => {}
                other => {
                    return Err(format!("unknown argument: {other}"));
                }
            }
        }

        let target = match project_path {
            None => ProjectTarget::CurrentDir,
            Some(path) => ProjectTarget::parse(&path)
                .map_err(|error| error.to_string())?,
        };

        Ok(Self { target })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_gitlab_repo_path_flag() {
        let config = Config::from_args(["--path".into(), "gitlab-org/cli".into()]).unwrap();
        assert_eq!(
            config.target,
            ProjectTarget::GitLabRepo("gitlab-org/cli".to_string())
        );
    }

    #[test]
    fn parses_gitlab_repo_equals_form() {
        let config = Config::from_args(["--path=gitlab-org/cli".into()]).unwrap();
        assert_eq!(
            config.target,
            ProjectTarget::GitLabRepo("gitlab-org/cli".to_string())
        );
    }

    #[test]
    fn parses_local_directory_path() {
        let temp = std::env::temp_dir();
        let flag = format!("--path={}", temp.display());
        let config = Config::from_args([flag]).unwrap();
        assert!(matches!(config.target, ProjectTarget::LocalDir(_)));
    }

    #[test]
    fn default_uses_current_dir() {
        let config = Config::from_args(std::iter::empty::<String>()).unwrap();
        assert_eq!(config.target, ProjectTarget::CurrentDir);
    }
}
