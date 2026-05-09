use std::fs::File;
use std::io::Write;
use std::path::Path;
use std::process::Command;
use tempfile::NamedTempFile;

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
            "message": format!("Request processed successfully"),
            "status": status,
            "duration_ms": duration,
            "trace_id": format!("trace-{:010}", counter),
            "user": {
                "id": counter % 1000,
                "name": format!("user-{}", counter % 100)
            }
        });
        
        let line = serde_json::to_string(&record).unwrap();
        let line_size = line.len() + 1;
        writeln!(writer, "{}", line).expect("Failed to write line");
        current_size += line_size;
        counter += 1;
    }
    
    writer.flush().expect("Failed to flush");
}

#[test]
fn test_filter_basic_functionality() {
    let temp_file = NamedTempFile::new().expect("Failed to create temp file");
    generate_test_jsonl(temp_file.path(), 1);
    
    let output = Command::new("target/release/jsonl-cli")
        .arg("-f")
        .arg(temp_file.path())
        .arg("--output")
        .arg("json")
        .arg("filter")
        .arg("--where")
        .arg("level=ERROR")
        .output()
        .expect("Failed to execute command");
    
    assert!(output.status.success(), "Command failed: {}", String::from_utf8_lossy(&output.stderr));
    
    let stdout = String::from_utf8_lossy(&output.stdout);
    let lines: Vec<&str> = stdout.lines().collect();
    assert!(!lines.is_empty(), "Should have found ERROR records");
    
    for line in &lines {
        let value: serde_json::Value = serde_json::from_str(line).expect("Should be valid JSON");
        assert_eq!(value["level"], "ERROR");
    }
}

#[test]
fn test_stats_basic_functionality() {
    let temp_file = NamedTempFile::new().expect("Failed to create temp file");
    generate_test_jsonl(temp_file.path(), 1);
    
    let output = Command::new("target/release/jsonl-cli")
        .arg("-f")
        .arg(temp_file.path())
        .arg("--output")
        .arg("json")
        .arg("stats")
        .arg("--field")
        .arg("level")
        .arg("--top")
        .arg("5")
        .output()
        .expect("Failed to execute command");
    
    assert!(output.status.success(), "Command failed: {}", String::from_utf8_lossy(&output.stderr));
    
    let stdout = String::from_utf8_lossy(&output.stdout);
    let lines: Vec<&str> = stdout.lines().collect();
    assert!(lines.len() <= 5, "Should have at most 5 stats");
}

#[test]
fn test_filter_complex_query() {
    let temp_file = NamedTempFile::new().expect("Failed to create temp file");
    generate_test_jsonl(temp_file.path(), 1);
    
    let output = Command::new("target/release/jsonl-cli")
        .arg("-f")
        .arg(temp_file.path())
        .arg("--output")
        .arg("table")
        .arg("filter")
        .arg("--where")
        .arg("(level=ERROR OR level=WARN) AND service=auth")
        .output()
        .expect("Failed to execute command");
    
    assert!(output.status.success(), "Command failed: {}", String::from_utf8_lossy(&output.stderr));
}

#[test]
fn test_filter_csv_output() {
    let temp_file = NamedTempFile::new().expect("Failed to create temp file");
    generate_test_jsonl(temp_file.path(), 1);
    
    let output = Command::new("target/release/jsonl-cli")
        .arg("-f")
        .arg(temp_file.path())
        .arg("--output")
        .arg("csv")
        .arg("filter")
        .arg("--where")
        .arg("level=INFO")
        .output()
        .expect("Failed to execute command");
    
    assert!(output.status.success(), "Command failed: {}", String::from_utf8_lossy(&output.stderr));
    
    let stdout = String::from_utf8_lossy(&output.stdout);
    let mut reader = csv::Reader::from_reader(stdout.as_bytes());
    let records: Vec<_> = reader.records().collect();
    assert!(records.len() > 0, "Should have CSV records");
}
