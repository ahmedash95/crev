use std::io::IsTerminal;

use crate::config::Config;
use crate::glab::GlabClient;

pub fn run(config: Config) -> anyhow::Result<()> {
    if !std::io::stdin().is_terminal() {
        println!("crev: requires an interactive terminal");
        return Ok(());
    }

    let project_label = config.target.label();
    let client = GlabClient::new(config.target);
    let mrs = client.list_open_mrs()?;

    if mrs.is_empty() {
        anyhow::bail!("no open merge requests found for {project_label}");
    }

    crate::tui::run(mrs, project_label, client)
}
