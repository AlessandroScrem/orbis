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
        let Some(summary) = line.split("test result: ").nth(1) else {
            return;
        };

        let mut values = [0_u64; 5];
        for (index, label) in ["passed;", "failed;", "ignored;", "measured;", "filtered out;"]
            .iter()
            .enumerate()
        {
            let Some(position) = summary.find(label) else {
                return;
            };
            let number = summary[..position]
                .split_whitespace()
                .last()
                .and_then(|value| value.parse::<u64>().ok());
            let Some(number) = number else {
                return;
            };
            values[index] = number;
        }

        self.suites += 1;
        self.passed += values[0];
        self.failed += values[1];
        self.ignored += values[2];
        self.measured += values[3];
        self.filtered += values[4];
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
