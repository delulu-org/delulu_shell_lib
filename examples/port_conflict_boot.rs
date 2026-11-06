use std::net::TcpListener;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    eprintln!("[port_conflict_test] Pre-occupying ports 27650, 27651, 27652...");

    let _l1 = TcpListener::bind("127.0.0.1:27650")?;
    let _l2 = TcpListener::bind("127.0.0.1:27651")?;
    let _l3 = TcpListener::bind("127.0.0.1:27652")?;

    eprintln!("[port_conflict_test] Successfully occupied ports 27650, 27651, 27652.");
    eprintln!("[port_conflict_test] Now booting delulu_shell_lib desktop supervisor...");

    let supervisor = delulu_shell_lib::runtime::desktop::DesktopProcessSupervisor::new();
    let session = supervisor.start().await?;

    eprintln!(
        "[port_conflict_test] SUCCESS: Core resolved to port={}, api_version={}, mode={}, token={:?}",
        session.port, session.api_version, session.mode, session.token
    );

    assert_eq!(session.port, 27653, "Expected port 27653 after skipping 3 occupied ports");
    assert_eq!(session.http_url, "http://127.0.0.1:27653");

    tokio::time::sleep(std::time::Duration::from_secs(2)).await;
    supervisor.stop().await;
    eprintln!("[port_conflict_test] Supervisor shut down cleanly. Test PASSED!");

    Ok(())
}

