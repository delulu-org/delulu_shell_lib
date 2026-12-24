#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    eprintln!("[runner] Booting delulu_shell_lib in-process core...");
    let runner = delulu_shell_lib::runtime::desktop::DesktopInProcessRunner::new();
    let session = runner.start().await?;
    eprintln!(
        "[runner] Core session established: port={}, api_version={}, mode={}",
        session.port, session.api_version, session.mode
    );

    tokio::time::sleep(std::time::Duration::from_secs(2)).await;
    Ok(())
}
