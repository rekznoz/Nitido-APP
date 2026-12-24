//! Read-only timings on this computer. Run with:
//! `cargo test --release -p nitido-core --test bench -- --ignored --nocapture`
use std::time::Instant;

use nitido_core::{apps, autostart, diagnose, events, launcher, privacy, services};

fn time<T>(name: &str, work: impl FnOnce() -> T) {
    let start = Instant::now();
    std::hint::black_box(work());
    println!(
        "{name:<20} {:>7.0} ms",
        start.elapsed().as_secs_f64() * 1000.0
    );
}

#[test]
#[ignore = "a measurement, not a check"]
fn read_operations() {
    time("privacy state", || {
        privacy::settings()
            .iter()
            .filter(|s| s.is_private(&privacy::Registry).unwrap_or(false))
            .count()
    });
    time("services", services::catalog);
    time("startup entries", autostart::list);
    time("installed apps", apps::list);
    time("launcher apps", launcher::apps);
    time("disk health", nitido_core::smart::disks);
    time("drivers", diagnose::drivers);
    time("recurring errors", events::errors);
}
