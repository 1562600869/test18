mod cli;
mod output;
mod parser;
mod reader;

use clap::Parser;
use std::collections::HashMap;
use std::io::{self, BufRead, BufReader};
use std::sync::Arc;

use crate::cli::{Cli, Commands, OutputFormat};
use crate::output::{output_records, output_stats};
use crate::parser::parse;
use crate::reader::parallel_process_with_accumulator;

fn main() {
    let cli = Cli::parse();
    let result = match &cli.command {
        Commands::Filter { r#where } => execute_filter(&cli, r#where),
        Commands::Stats { field, top } => execute_stats(&cli, field, *top),
    };

    if let Err(e) = result {
        eprintln!("Error: {}", e);
        std::process::exit(1);
    }
}

fn execute_filter(cli: &Cli, filter_expr: &str) -> io::Result<()> {
    let expr = parse(filter_expr).map_err(|e| io::Error::new(io::ErrorKind::InvalidInput, e))?;
    let expr_arc = Arc::new(expr);
    let format = cli.output;

    match &cli.file {
        Some(path) => execute_filter_file(path, expr_arc, format),
        None => execute_filter_stdin(expr_arc, format),
    }
}

fn execute_filter_file(
    path: &std::path::Path,
    expr: Arc<crate::parser::Expr>,
    format: OutputFormat,
) -> io::Result<()> {
    let matched_values: Vec<serde_json::Value> = {
        let expr_clone = expr.clone();
        parallel_process_with_accumulator(
            path,
            move |line| {
                let mut results = Vec::new();
                if let Ok(value) = serde_json::from_str::<serde_json::Value>(line) {
                    if expr_clone.evaluate(&value) {
                        results.push(value);
                    }
                }
                results
            },
            |mut a, b| {
                a.extend(b);
                a
            },
            Vec::new,
        )?
    };

    output_records(&matched_values, format)
}

fn execute_filter_stdin(
    expr: Arc<crate::parser::Expr>,
    format: OutputFormat,
) -> io::Result<()> {
    let stdin = io::stdin();
    let reader = BufReader::new(stdin.lock());
    
    let mut matched_values = Vec::new();
    
    for line in reader.lines() {
        let line = line?;
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        if let Ok(value) = serde_json::from_str::<serde_json::Value>(line) {
            if expr.evaluate(&value) {
                matched_values.push(value);
            }
        }
    }
    
    output_records(&matched_values, format)
}

fn execute_stats(cli: &Cli, field: &str, top: usize) -> io::Result<()> {
    let field_arc = Arc::new(field.to_string());

    let counts: HashMap<String, usize> = match &cli.file {
        Some(path) => {
            parallel_process_with_accumulator(
                path,
                move |line| {
                    let field = field_arc.clone();
                    let mut map = HashMap::new();
                    if let Ok(value) = serde_json::from_str::<serde_json::Value>(line) {
                        if let Some(v) = get_field_value(&value, &field) {
                            map.insert(v, 1);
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
            )?
        }
        None => {
            let stdin = io::stdin();
            let reader = BufReader::new(stdin.lock());
            let mut map = HashMap::new();
            
            for line in reader.lines() {
                let line = line?;
                let line = line.trim();
                if line.is_empty() {
                    continue;
                }
                if let Ok(value) = serde_json::from_str::<serde_json::Value>(line) {
                    if let Some(v) = get_field_value(&value, field) {
                        *map.entry(v).or_insert(0) += 1;
                    }
                }
            }
            map
        }
    };

    let mut sorted: Vec<(String, usize)> = counts.into_iter().collect();
    sorted.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));

    let top_n: Vec<(String, usize)> = sorted.into_iter().take(top).collect();
    output_stats(&top_n, cli.output)
}

fn get_field_value(value: &serde_json::Value, path: &str) -> Option<String> {
    let parts: Vec<&str> = path.split('.').collect();
    let mut current = value;
    for part in parts {
        match current {
            serde_json::Value::Object(obj) => current = obj.get(part)?,
            _ => return None,
        }
    }
    Some(match current {
        serde_json::Value::String(s) => s.clone(),
        serde_json::Value::Number(n) => n.to_string(),
        serde_json::Value::Bool(b) => b.to_string(),
        serde_json::Value::Null => "null".to_string(),
        _ => serde_json::to_string(current).unwrap_or_default(),
    })
}
