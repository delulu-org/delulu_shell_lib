#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    eprintln!("[runner] Booting delulu_shell_lib desktop supervisor...");
    let supervisor = delulu_shell_lib::runtime::desktop::DesktopProcessSupervisor::new();
    let session = supervisor.start().await?;
    eprintln!("[runner] Core session established: port={}, api_version={}, mode={}, token={:?}", 
        session.port, session.api_version, session.mode, session.token);

    tokio::time::sleep(std::time::Duration::from_secs(2)).await;
    supervisor.stop().await;
    eprintln!("[runner] Core supervisor shut down cleanly.");
    Ok(())
}

