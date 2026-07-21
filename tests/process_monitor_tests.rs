use per_app_proxy::process_monitor::ProcessMonitor;

#[test]
fn snapshot_returns_successfully() {
    let monitor = ProcessMonitor::new();
    let processes = monitor.snapshot().unwrap();
    assert!(
        !processes.is_empty(),
        "snapshot should return some processes"
    );
}

#[test]
fn current_process_is_discoverable() {
    let monitor = ProcessMonitor::new();
    let processes = monitor.snapshot().unwrap();
    let current_pid = std::process::id();

    let found = processes.iter().any(|p| p.pid == current_pid);
    assert!(
        found,
        "current process (pid={}) should be in snapshot",
        current_pid
    );
}

#[test]
fn exe_name_is_not_empty() {
    let monitor = ProcessMonitor::new();
    let processes = monitor.snapshot().unwrap();

    for p in &processes {
        assert!(
            !p.exe_name.is_empty(),
            "exe_name should not be empty for pid={}",
            p.pid
        );
    }
}

#[test]
fn repeated_snapshots_do_not_panic() {
    let monitor = ProcessMonitor::new();
    for _ in 0..5 {
        let processes = monitor.snapshot().unwrap();
        assert!(!processes.is_empty());
    }
}
