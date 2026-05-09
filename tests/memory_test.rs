use std::fs::File;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};
use std::thread;
use std::time::Duration;
use tempfile::NamedTempFile;

const MAX_MEMORY_MB: usize = 256;
const TEST_FILE_SIZE_MB: usize = 100;

fn generate_test_jsonl(file_path: &Path, size_mb: usize) {
    let file = File::create(file_path).expect("Failed to create test file");
    let mut writer = std::io::BufWriter::new(file);
    
    let levels = ["INFO", "WARN", "ERROR", "DEBUG"];
    let services = ["auth", "api", "web", "worker"];
    let mut current_size = 0;
    let mut counter = 0usize;
    
    while current_size < size_mb * 1024 * 1024 {
        let level = levels[counter % levels.len()];
        let service = services[counter % services.len()];
        let status = if level == "ERROR" { 500 } else { 200 };
        let duration = (counter % 1000) as f64 / 10.0;
        
        let record = serde_json::json!({
            "timestamp": "2024-01-01T00:00:00Z",
            "level": level,
            "service": service,
            "message": "This is a test log message that has some length to make each record reasonably sized. It contains enough text to simulate real-world log entries.",
            "status": status,
            "duration_ms": duration,
            "trace_id": format!("trace-{:010}", counter),
            "user": {
                "id": counter % 1000,
                "name": format!("user-{}", counter % 100),
                "email": format!("user{}@example.com", counter % 1000)
            },
            "request": {
                "method": if counter % 2 == 0 { "GET" } else { "POST" },
                "path": format!("/api/v{}/resource/{}", counter % 3, counter % 1000),
                "user_agent": "Mozilla/5.0 (Test) AppleWebKit/537.36"
            },
            "response": {
                "size_bytes": counter % 10000,
                "cache_hit": counter % 3 == 0
            }
        });
        
        let line = serde_json::to_string(&record).unwrap();
        let line_size = line.len() + 1;
        writeln!(writer, "{}", line).expect("Failed to write line");
        current_size += line_size;
        counter += 1;
    }
    
    writer.flush().expect("Failed to flush");
    println!("Generated test file with {} records, size: {} MB", counter, size_mb);
}

fn get_process_memory(pid: u32) -> Option<usize> {
    let output = Command::new("ps")
        .arg("-o")
        .arg("rss=")
        .arg("-p")
        .arg(pid.to_string())
        .output()
        .ok()?;
    
    if output.status.success() {
        let rss_cow = String::from_utf8_lossy(&output.stdout);
        let rss_str = rss_cow.trim();
        let rss_kb: usize = rss_str.parse().ok()?;
        Some(rss_kb / 1024)
    } else {
        None
    }
}

#[test]
fn test_filter_memory_usage() {
    println!("\n=== Filter Memory Usage Test ===");
    println!("Generating {} MB test file...", TEST_FILE_SIZE_MB);
    
    let temp_file = NamedTempFile::new().expect("Failed to create temp file");
    generate_test_jsonl(temp_file.path(), TEST_FILE_SIZE_MB);
    
    println!("Running filter command on {} MB file...", TEST_FILE_SIZE_MB);
    println!("Max allowed memory: {} MB", MAX_MEMORY_MB);
    
    let mut child = Command::new("target/release/jsonl-cli")
        .arg("-f")
        .arg(temp_file.path())
        .arg("--output")
        .arg("json")
        .arg("filter")
        .arg("--where")
        .arg("level=INFO")
        .stdout(Stdio::piped())
        .spawn()
        .expect("Failed to spawn command");
    
    let pid = child.id();
    let mut peak_memory = 0usize;
    let mut samples = 0usize;
    
    while let Ok(Some(status)) = child.try_wait() {
        if status.success() {
            break;
        }
    }
    
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                if !status.success() {
                    panic!("Command failed with status: {}", status);
                }
                break;
            }
            Ok(None) => {
                if let Some(memory_mb) = get_process_memory(pid) {
                    if memory_mb > peak_memory {
                        peak_memory = memory_mb;
                    }
                    samples += 1;
                    if samples % 10 == 0 {
                        println!("  Current memory: {} MB, Peak: {} MB", memory_mb, peak_memory);
                    }
                }
                thread::sleep(Duration::from_millis(100));
            }
            Err(e) => {
                panic!("Error waiting for process: {}", e);
            }
        }
    }
    
    println!("\n=== Memory Test Results ===");
    println!("Test file size: {} MB", TEST_FILE_SIZE_MB);
    println!("Memory samples: {}", samples);
    println!("Peak memory usage: {} MB", peak_memory);
    println!("Max allowed: {} MB", MAX_MEMORY_MB);
    
    assert!(
        peak_memory <= MAX_MEMORY_MB,
        "Memory usage exceeded limit! Peak: {} MB, Max allowed: {} MB",
        peak_memory,
        MAX_MEMORY_MB
    );
    
    println!("✓ Memory test passed! Peak usage: {} MB <= {} MB", peak_memory, MAX_MEMORY_MB);
}

#[test]
fn test_stats_memory_usage() {
    println!("\n=== Stats Memory Usage Test ===");
    println!("Generating {} MB test file...", TEST_FILE_SIZE_MB);
    
    let temp_file = NamedTempFile::new().expect("Failed to create temp file");
    generate_test_jsonl(temp_file.path(), TEST_FILE_SIZE_MB);
    
    println!("Running stats command on {} MB file...", TEST_FILE_SIZE_MB);
    println!("Max allowed memory: {} MB", MAX_MEMORY_MB);
    
    let mut child = Command::new("target/release/jsonl-cli")
        .arg("-f")
        .arg(temp_file.path())
        .arg("--output")
        .arg("json")
        .arg("stats")
        .arg("--field")
        .arg("level")
        .arg("--top")
        .arg("10")
        .stdout(Stdio::piped())
        .spawn()
        .expect("Failed to spawn command");
    
    let pid = child.id();
    let mut peak_memory = 0usize;
    let mut samples = 0usize;
    
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                if !status.success() {
                    panic!("Command failed with status: {}", status);
                }
                break;
            }
            Ok(None) => {
                if let Some(memory_mb) = get_process_memory(pid) {
                    if memory_mb > peak_memory {
                        peak_memory = memory_mb;
                    }
                    samples += 1;
                    if samples % 10 == 0 {
                        println!("  Current memory: {} MB, Peak: {} MB", memory_mb, peak_memory);
                    }
                }
                thread::sleep(Duration::from_millis(100));
            }
            Err(e) => {
                panic!("Error waiting for process: {}", e);
            }
        }
    }
    
    println!("\n=== Memory Test Results ===");
    println!("Test file size: {} MB", TEST_FILE_SIZE_MB);
    println!("Memory samples: {}", samples);
    println!("Peak memory usage: {} MB", peak_memory);
    println!("Max allowed: {} MB", MAX_MEMORY_MB);
    
    assert!(
        peak_memory <= MAX_MEMORY_MB,
        "Memory usage exceeded limit! Peak: {} MB, Max allowed: {} MB",
        peak_memory,
        MAX_MEMORY_MB
    );
    
    println!("✓ Memory test passed! Peak usage: {} MB <= {} MB", peak_memory, MAX_MEMORY_MB);
}
