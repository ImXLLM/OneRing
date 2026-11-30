//! Server entry point — fail-closed boot: an unhealthy database or broken migration makes the
//! process exit with a non-zero code and an honest message. Logs are JSON — axum trace layer.

use kian_server::fast_boot::{BootPhase, ColdStartBootProfiler};
use kian_server::{AppState, ServerConfig, build_router};

#[tokio::main]
async fn main() {
    // JSON logs — env-filter via RUST_LOG (default info)
    tracing_subscriber::fmt()
        .json()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    // Gem 14 (Seal v8) — the 4-phase cold-start profile; served on GET /system/boot-profile.
    let mut profiler = ColdStartBootProfiler::start();
    let phase_err = |e: kian_server::fast_boot::BootError| {
        eprintln!("boot refused: boot profiler phase error — {e:?}");
        std::process::exit(3);
    };

    profiler
        .start_phase(BootPhase::ConfigParse)
        .unwrap_or_else(phase_err);
    let config = ServerConfig::from_env();
    let admin_enabled = config.admin_key.is_some();
    profiler
        .finish_phase(BootPhase::ConfigParse, true)
        .unwrap_or_else(phase_err);

    profiler
        .start_phase(BootPhase::SqliteWalOpen)
        .unwrap_or_else(phase_err);
    let store = match kian_db::V3Store::connect(&config.database_url).await {
        Ok(s) => s,
        Err(e) => {
            eprintln!(
                "boot refused: cannot open database {} — {e}",
                config.database_url
            );
            std::process::exit(3);
        }
    };
    if let Err(e) = store.migrate().await {
        eprintln!("boot refused: migrations failed — {e}");
        std::process::exit(3);
    }
    if let Err(e) = store.ensure_system_accounts().await {
        eprintln!("boot refused: system accounts failed — {e}");
        std::process::exit(3);
    }
    profiler
        .finish_phase(BootPhase::SqliteWalOpen, true)
        .unwrap_or_else(phase_err);

    // M4 brain — 16 Hermes skills + a fleet of 7 roles (idempotent; admin state is preserved)
    profiler
        .start_phase(BootPhase::HermesRingInit)
        .unwrap_or_else(phase_err);
    if let Err(e) = kian_server::handlers::hermes::seed_skills(&store).await {
        eprintln!("boot refused: hermes skill seed failed — {e}");
        std::process::exit(3);
    }
    if let Err(e) = kian_server::handlers::agents::seed_agents(&store).await {
        eprintln!("boot refused: agent fleet seed failed — {e}");
        std::process::exit(3);
    }
    profiler
        .finish_phase(BootPhase::HermesRingInit, true)
        .unwrap_or_else(phase_err);

    let addr = format!("{}:{}", config.host, config.port);
    profiler
        .start_phase(BootPhase::RouterBind)
        .unwrap_or_else(phase_err);
    let state = AppState::new(store, config).shared();
    let router =
        build_router(state.clone()).into_make_service_with_connect_info::<std::net::SocketAddr>();

    tracing::info!(
        admin_enabled,
        "kian-server listening on http://{addr} — kernel surface under /api/v1"
    );

    let listener = match tokio::net::TcpListener::bind(&addr).await {
        Ok(l) => l,
        Err(e) => {
            eprintln!("boot refused: cannot bind {addr} — {e}");
            std::process::exit(4);
        }
    };
    profiler
        .finish_phase(BootPhase::RouterBind, true)
        .unwrap_or_else(phase_err);
    match profiler.finish() {
        Ok(report) => {
            tracing::info!(
                totalBootUs = report.total_boot_us,
                withinBudget = report.within_budget(),
                "cold-start profile captured"
            );
            let _ = state.boot_report.set(report);
        }
        Err(e) => {
            // the profile is transparency telemetry — a profiling error never kills a healthy boot
            tracing::warn!(error = ?e, "boot profile incomplete");
        }
    }

    if let Err(e) = axum::serve(listener, router).await {
        eprintln!("server error: {e}");
        std::process::exit(5);
    }
}
