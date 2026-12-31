//! Checks the hosted E2E slow tests stay within half of the CI slow timeout.
//!
//! # Contract
//! - `.config/nextest.toml` sets the hosted runner slow limit to five 60 s periods.
//! - Walk and configuration-proof tests are split so each shard stays under half of that.
use super::audit::WalkShard;

/// Default profile `slow-timeout.terminate-after` on hosted runners (see `.config/nextest.toml`).
const HOSTED_SLOW_PERIODS: u32 = 5;
const HOSTED_SLOW_PERIOD_SECS: u64 = 60;
const MAX_PAGES_PER_WALK_SHARD: usize = 12;
const MAX_SLOW_PERIODS_PER_TEST: u32 = 3;

const WALK_TESTS: [&str; 3] = [
    "e2e_audit_walk_tabs",
    "e2e_audit_walk_analyze",
    "e2e_audit_walk_library",
];

const CONFIG_PROOF_TESTS: [&str; 3] = [
    "the_ui_suite_leaves_the_real_configuration_folder_untouched_board_files_settings",
    "the_ui_suite_leaves_the_real_configuration_folder_untouched_datasheet_online_tours",
    "the_library_stories_leave_the_real_configuration_folder_untouched",
];

const RETIRED_SLOW_TESTS: [&str; 2] = [
    "e2e_audit_walk",
    "the_ui_suite_leaves_the_real_configuration_folder_untouched",
];

fn repo_root() -> Result<std::path::PathBuf, String> {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .map_err(|e| e.to_string())
}

fn slow_terminate_after(filter: &str, text: &str) -> Option<u32> {
    let mut in_override = false;
    let mut override_filter = String::new();
    for line in text.lines() {
        let line = line.trim();
        if line == "[[profile.ci.overrides]]" {
            in_override = true;
            override_filter.clear();
            continue;
        }
        if in_override {
            if let Some(rest) = line.strip_prefix("filter = ") {
                override_filter = rest.trim().trim_matches('"').to_owned();
            } else if let Some(rest) = line.strip_prefix("slow-timeout = ") {
                if override_filter.contains(filter) {
                    let after = rest.split("terminate-after").nth(1)?;
                    let digits: String = after.chars().filter(|c| c.is_ascii_digit()).collect();
                    return digits.parse().ok();
                }
            } else if line.starts_with('[') {
                in_override = false;
            }
        }
    }
    None
}

#[test]
fn neither_slow_e2e_test_exceeds_half_the_hosted_runner_time_limit() -> Result<(), String> {
    let half_secs = u64::from(HOSTED_SLOW_PERIODS) * HOSTED_SLOW_PERIOD_SECS / 2;
    let max_allowed_periods = (half_secs + HOSTED_SLOW_PERIOD_SECS - 1) / HOSTED_SLOW_PERIOD_SECS;
    let max_allowed_periods = max_allowed_periods.min(u64::from(MAX_SLOW_PERIODS_PER_TEST)) as u32;
    let nextest = std::fs::read_to_string(repo_root()?.join(".config/nextest.toml"))
        .map_err(|e| e.to_string())?;
    for name in RETIRED_SLOW_TESTS {
        if nextest.contains(&format!("test(={name})")) {
            return Err(format!(
                "nextest still lists the retired slow test {name}; use split tests instead"
            ));
        }
    }
    for shard in WalkShard::ALL {
        if shard.page_count() > MAX_PAGES_PER_WALK_SHARD {
            return Err(format!(
                "walk shard {shard:?} paints {} pages; keep each shard at or below {MAX_PAGES_PER_WALK_SHARD}",
                shard.page_count()
            ));
        }
    }
    for test in WALK_TESTS.into_iter().chain(CONFIG_PROOF_TESTS) {
        let pattern = format!("test(={test})");
        let periods = slow_terminate_after(&pattern, &nextest)
            .ok_or_else(|| format!("missing nextest ci override with slow-timeout for {test}"))?;
        if periods > max_allowed_periods {
            return Err(format!(
                "{test} may run {periods} slow periods ({} s each); half of the hosted limit is {half_secs} s",
                HOSTED_SLOW_PERIOD_SECS
            ));
        }
    }
    Ok(())
}
