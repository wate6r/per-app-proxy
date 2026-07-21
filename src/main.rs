use per_app_proxy::app_db::AppDatabase;
use per_app_proxy::bootstrap;
use per_app_proxy::classifier::Classifier;
use per_app_proxy::config::AppConfig;
use per_app_proxy::error::ProjectError;
use per_app_proxy::http_client::HttpClient;
use per_app_proxy::orchestrator;
use per_app_proxy::path_manager::PathManager;
use per_app_proxy::process_monitor::ProcessMonitor;
use per_app_proxy::restore::RestoreManager;

fn main() {
    if let Err(e) = run() {
        eprintln!("Fatal error: {}", e);
        std::process::exit(1);
    }
}

fn run() -> Result<(), ProjectError> {
    let args: Vec<String> = std::env::args().collect();

    if args.get(1).map(|s| s.as_str()) == Some("--classify") {
        return cmd_classify(&args);
    }
    if args.get(1).map(|s| s.as_str()) == Some("--processes") {
        return cmd_processes();
    }

    let pm = PathManager::new()?;
    let config = AppConfig::load(&pm)?;
    let rm = RestoreManager::new(pm);

    match args.get(1).map(|s| s.as_str()) {
        Some("--restore") => cmd_restore(&config, &rm),
        Some("--serve") => cmd_serve(&config, &rm),
        _ => cmd_default(&config, &rm),
    }
}

fn cmd_default(config: &AppConfig, rm: &RestoreManager) -> Result<(), ProjectError> {
    bootstrap::run_startup(config, rm)?;
    rm.mark_running()?;

    eprintln!("Per-App Proxy M5");
    eprintln!("  --restore    Restore original network config");
    eprintln!("  --classify   Classify a process");
    eprintln!("  --processes  List running processes");
    eprintln!("  --serve      Start background orchestrator");

    Ok(())
}

fn cmd_restore(config: &AppConfig, rm: &RestoreManager) -> Result<(), ProjectError> {
    if !rm.has_original() {
        eprintln!("Error: no original backup found");
        eprintln!("Run per-app-proxy first to create a backup");
        std::process::exit(1);
    }

    let original = rm.read_original()?;
    let client = make_client(config);

    match client.apply_config(&original) {
        Ok(()) => {
            println!("Network restored to original state");
            Ok(())
        }
        Err(e) => {
            eprintln!("Restore failed: {}", e);
            eprintln!("Verify Clash is running");
            eprintln!(
                "Manual restore: import {} via Clash Dashboard",
                rm.paths().original_backup().display()
            );
            Err(e)
        }
    }
}

fn cmd_classify(args: &[String]) -> Result<(), ProjectError> {
    if args.len() < 3 {
        eprintln!("Usage: per-app-proxy --classify <exe_name>");
        std::process::exit(1);
    }

    let app_db = AppDatabase::load_builtin();
    let classifier = Classifier::new(app_db);
    let empty: Vec<String> = Vec::new();
    let result = classifier.classify(&empty, &empty, &args[2]);

    println!("Process: {}", result.exe_name);
    println!("Category: {}", result.category);
    println!("Decision: {}", result.decision);
    println!("Confidence: {:.2}", result.confidence);
    println!("Source: {}", result.source);
    if let Some(ref m) = result.matched_by {
        println!("Matched by: {}", m);
    }
    Ok(())
}

fn cmd_processes() -> Result<(), ProjectError> {
    let monitor = ProcessMonitor::new();
    let processes = monitor.snapshot()?;
    println!("{:>8}  EXE", "PID");
    println!("{}", "-".repeat(40));
    for p in &processes {
        println!("{:>8}  {}", p.pid, p.exe_name);
    }
    println!("Total: {} processes", processes.len());
    Ok(())
}

fn cmd_serve(config: &AppConfig, rm: &RestoreManager) -> Result<(), ProjectError> {
    eprintln!("Starting orchestrator (Ctrl+C to stop)...");
    let monitor = ProcessMonitor::new();
    let app_db = AppDatabase::load_builtin();
    let classifier = Classifier::new(app_db);
    let client = make_client(config);

    // Verify External Controller is reachable before entering the loop
    client.verify_connectivity()?;

    orchestrator::init_shutdown_handler();
    orchestrator::run_loop(config, rm, &monitor, &classifier, &client)?;
    rm.mark_stopped()?;

    eprintln!("Orchestrator stopped cleanly");
    Ok(())
}

fn make_client(config: &AppConfig) -> HttpClient {
    HttpClient::new(&config.clash_api_url, config.clash_api_secret.as_deref())
}
