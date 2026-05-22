use std::io::IsTerminal;

pub fn run() -> anyhow::Result<()> {
    if !std::io::stdin().is_terminal() {
        println!("crev: requires an interactive terminal");
        return Ok(());
    }

    crate::tui::run()
}
