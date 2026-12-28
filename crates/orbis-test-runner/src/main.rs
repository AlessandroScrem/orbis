use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::thread;

#[derive(Default)]
struct Totals {
    suites: u64,
    passed: u64,
    failed: u64,
    ignored: u64,
    measured: u64,
    filtered: u64,
}

impl Totals {
    fn add_summary(&mut self, line: &str) {
        let Some(values) = parse_summary(line) else {
            return;
        };

        self.suites += 1;
        self.passed += values[0];
        self.failed += values[1];
        self.ignored += values[2];
        self.measured += values[3];
        self.filtered += values[4];
    }
}

fn parse_summary(line: &str) -> Option<[u64; 5]> {
    let summary = line.split("test result: ").nth(1)?;
    let mut values = [0_u64; 5];

    for (index, label) in ["passed;", "failed;", "ignored;", "measured;", "filtered out;"]
        .iter()
        .enumerate()
    {
        let position = summary.find(label)?;
        values[index] = summary[..position]
            .split_whitespace()
            .last()?
            .parse()
            .ok()?;
    }

    Some(values)
}

#[cfg(test)]
mod tests {
    use super::{Totals, parse_summary};

    #[test]
    fn parses_successful_test_summary() {
        assert_eq!(
            parse_summary(
                "test result: ok. 40 passed; 0 failed; 2 ignored; 0 measured; 0 filtered out; finished in 0.01s"
            ),
            Some([40, 0, 2, 0, 0])
        );
    }

    #[test]
    fn parses_failed_test_summary() {
        assert_eq!(
            parse_summary(
                "test result: FAILED. 3 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s"
            ),
            Some([3, 1, 0, 0, 0])
        );
    }

    #[test]
    fn aggregates_multiple_test_suites() {
        let mut totals = Totals::default();
        totals.add_summary("test result: ok. 5 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out;");
        totals.add_summary("test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 2 filtered out;");

        assert_eq!(totals.suites, 2);
        assert_eq!(totals.passed, 12);
        assert_eq!(totals.failed, 0);
        assert_eq!(totals.ignored, 1);
        assert_eq!(totals.filtered, 2);
    }
}

fn main() {
    println!("Running workspace tests: cargo test --workspace\n");

    let mut child = match Command::new("cargo")
        .args(["test", "--workspace"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
    {
        Ok(child) => child,
        Err(error) => {
            eprintln!("Failed to start cargo test: {error}");
            std::process::exit(1);
        }
    };

    let stdout = child.stdout.take().expect("piped stdout");
    let stderr = child.stderr.take().expect("piped stderr");
    let (sender, receiver) = mpsc::channel();

    let stdout_sender = sender.clone();
    let stdout_thread = thread::spawn(move || {
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            if stdout_sender.send((false, line)).is_err() {
                break;
            }
        }
    });

    let stderr_thread = thread::spawn(move || {
        for line in BufReader::new(stderr).lines().map_while(Result::ok) {
            if sender.send((true, line)).is_err() {
                break;
            }
        }
    });

    let mut totals = Totals::default();
    for (is_stderr, line) in receiver {
        totals.add_summary(&line);
        if is_stderr {
            eprintln!("{line}");
        } else {
            println!("{line}");
        }
    }

    let _ = stdout_thread.join();
    let _ = stderr_thread.join();

    let status = match child.wait() {
        Ok(status) => status,
        Err(error) => {
            eprintln!("Failed to wait for cargo test: {error}");
            std::process::exit(1);
        }
    };
    let exit_code = status.code().unwrap_or(1);

    println!();
    println!("================ WORKSPACE TEST SUMMARY ================");
    println!("Test suites: {:>6}", totals.suites);
    println!("  Passed:   {:>6}", totals.passed);
    println!("  Failed:   {:>6}", totals.failed);
    println!("  Ignored:  {:>6}", totals.ignored);
    println!("  Measured: {:>6}", totals.measured);
    println!("  Filtered: {:>6}", totals.filtered);
    println!("--------------------------------------------------------");
    if status.success() && totals.failed == 0 {
        println!("RESULT: SUCCESS");
    } else {
        println!("RESULT: FAILURE (cargo exit code: {exit_code})");
    }
    println!("========================================================");

    std::process::exit(exit_code);
}
