use memmap2::Mmap;
use rayon::prelude::*;
use std::fs::File;
use std::io;
use std::path::Path;

pub fn parallel_process_with_accumulator<F, R, C, A>(
    path: &Path,
    process_line: F,
    combine: C,
    accumulator: A,
) -> io::Result<R>
where
    F: Fn(&str) -> R + Send + Sync,
    C: Fn(R, R) -> R + Send + Sync + Clone,
    A: Fn() -> R + Send + Sync + Clone,
    R: Send,
{
    let file = File::open(path)?;
    let mmap = unsafe { Mmap::map(&file)? };
    let data: &[u8] = &mmap;

    let chunk_boundaries = find_chunk_boundaries(data);
    let combine_clone = combine.clone();
    let accumulator_clone = accumulator.clone();

    let result: R = chunk_boundaries
        .par_windows(2)
        .map(move |window| {
            let start = window[0];
            let end = window[1];
            let chunk = &data[start..end];
            process_chunk_with_accumulator(chunk, &process_line, &accumulator_clone, &combine_clone)
        })
        .reduce_with(combine)
        .unwrap_or_else(accumulator);

    Ok(result)
}

fn find_chunk_boundaries(data: &[u8]) -> Vec<usize> {
    let num_threads = rayon::current_num_threads();
    let total_len = data.len();

    if total_len == 0 {
        return vec![0, 0];
    }

    let chunk_size = total_len / num_threads;
    let mut boundaries = vec![0];

    for i in 1..num_threads {
        let pos = i * chunk_size;
        let boundary = find_next_newline(data, pos);
        boundaries.push(boundary);
    }

    boundaries.push(total_len);
    boundaries
}

fn find_next_newline(data: &[u8], start: usize) -> usize {
    let mut pos = start;
    while pos < data.len() {
        if data[pos] == b'\n' {
            return pos + 1;
        }
        pos += 1;
    }
    data.len()
}

fn process_chunk_with_accumulator<F, R, A, C>(
    chunk: &[u8],
    process_line: &F,
    accumulator: &A,
    combine: &C,
) -> R
where
    F: Fn(&str) -> R,
    A: Fn() -> R,
    C: Fn(R, R) -> R,
{
    let mut result = accumulator();
    let mut start = 0;

    for (i, &byte) in chunk.iter().enumerate() {
        if byte == b'\n' {
            if let Ok(line) = std::str::from_utf8(&chunk[start..i]) {
                let line = line.trim();
                if !line.is_empty() {
                    result = combine(result, process_line(line));
                }
            }
            start = i + 1;
        }
    }

    if start < chunk.len() {
        if let Ok(line) = std::str::from_utf8(&chunk[start..]) {
            let line = line.trim();
            if !line.is_empty() {
                result = combine(result, process_line(line));
            }
        }
    }

    result
}

pub fn parallel_for_each_line<F>(path: &Path, process_line: F) -> io::Result<()>
where
    F: Fn(&str) + Send + Sync,
{
    let file = File::open(path)?;
    let mmap = unsafe { Mmap::map(&file)? };
    let data: &[u8] = &mmap;

    let chunk_boundaries = find_chunk_boundaries(data);

    chunk_boundaries
        .par_windows(2)
        .for_each(|window| {
            let start = window[0];
            let end = window[1];
            let chunk = &data[start..end];
            process_chunk_for_each(chunk, &process_line);
        });

    Ok(())
}

fn process_chunk_for_each<F>(chunk: &[u8], process_line: &F)
where
    F: Fn(&str),
{
    let mut start = 0;

    for (i, &byte) in chunk.iter().enumerate() {
        if byte == b'\n' {
            if let Ok(line) = std::str::from_utf8(&chunk[start..i]) {
                let line = line.trim();
                if !line.is_empty() {
                    process_line(line);
                }
            }
            start = i + 1;
        }
    }

    if start < chunk.len() {
        if let Ok(line) = std::str::from_utf8(&chunk[start..]) {
            let line = line.trim();
            if !line.is_empty() {
                process_line(line);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use tempfile::NamedTempFile;
    use std::io::Write;

    fn create_test_file(lines: &[&str]) -> NamedTempFile {
        let mut file = NamedTempFile::new().unwrap();
        for line in lines {
            writeln!(file, "{}", line).unwrap();
        }
        file
    }

    #[test]
    fn test_parallel_for_each_line() {
        let lines = vec![
            r#"{"level":"INFO","message":"test1"}"#,
            r#"{"level":"ERROR","message":"test2"}"#,
            r#"{"level":"WARN","message":"test3"}"#,
        ];
        let file = create_test_file(&lines);
        
        let count = std::sync::atomic::AtomicUsize::new(0);
        parallel_for_each_line(file.path(), |_line| {
            count.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        }).unwrap();
        
        assert_eq!(count.load(std::sync::atomic::Ordering::SeqCst), 3);
    }

    #[test]
    fn test_parallel_process_with_accumulator() {
        let lines = vec![
            r#"{"level":"INFO"}"#,
            r#"{"level":"ERROR"}"#,
            r#"{"level":"INFO"}"#,
        ];
        let file = create_test_file(&lines);
        
        let result: HashMap<String, usize> = parallel_process_with_accumulator(
            file.path(),
            |line| {
                let mut map = HashMap::new();
                if let Ok(v) = serde_json::from_str::<serde_json::Value>(line) {
                    if let Some(level) = v.get("level").and_then(|l| l.as_str()) {
                        map.insert(level.to_string(), 1);
                    }
                }
                map
            },
            |mut a, b| {
                for (k, v) in b {
                    *a.entry(k).or_insert(0) += v;
                }
                a
            },
            HashMap::new,
        ).unwrap();
        
        assert_eq!(result.get("INFO"), Some(&2));
        assert_eq!(result.get("ERROR"), Some(&1));
    }
}
