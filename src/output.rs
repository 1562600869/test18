use comfy_table::{Cell, Table};
use csv::Writer;
use serde_json::Value;
use std::io::{self, Write as IoWrite};

use crate::cli::OutputFormat;

pub fn output_records(records: &[Value], format: OutputFormat) -> io::Result<()> {
    match format {
        OutputFormat::Json => output_json(records),
        OutputFormat::Csv => output_csv(records),
        OutputFormat::Table => output_table(records),
    }
}

fn output_json(records: &[Value]) -> io::Result<()> {
    let stdout = io::stdout();
    let mut writer = stdout.lock();
    for record in records {
        serde_json::to_writer(&mut writer, record)?;
        writeln!(writer)?;
    }
    Ok(())
}

fn output_csv(records: &[Value]) -> io::Result<()> {
    if records.is_empty() {
        return Ok(());
    }

    let mut wtr = Writer::from_writer(io::stdout());

    let headers: Vec<String> = records[0]
        .as_object()
        .map(|obj| obj.keys().cloned().collect())
        .unwrap_or_default();

    wtr.write_record(&headers)?;

    for record in records {
        let row: Vec<String> = headers
            .iter()
            .map(|h| {
                record
                    .get(h)
                    .map(|v| value_to_string(v))
                    .unwrap_or_default()
            })
            .collect();
        wtr.write_record(&row)?;
    }

    wtr.flush()?;
    Ok(())
}

fn output_table(records: &[Value]) -> io::Result<()> {
    if records.is_empty() {
        println!("No records");
        return Ok(());
    }

    let mut table = Table::new();

    let headers: Vec<String> = records[0]
        .as_object()
        .map(|obj| obj.keys().cloned().collect())
        .unwrap_or_default();

    table.set_header(
        headers
            .iter()
            .map(|h| Cell::new(h))
            .collect::<Vec<_>>(),
    );

    for record in records {
        let row: Vec<Cell> = headers
            .iter()
            .map(|h| {
                Cell::new(
                    record
                        .get(h)
                        .map(|v| value_to_string(v))
                        .unwrap_or_default(),
                )
            })
            .collect();
        table.add_row(row);
    }

    println!("{}", table);
    Ok(())
}

pub fn value_to_string(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        Value::Bool(b) => b.to_string(),
        Value::Null => "null".to_string(),
        Value::Array(_) => serde_json::to_string(v).unwrap_or_default(),
        Value::Object(_) => serde_json::to_string(v).unwrap_or_default(),
    }
}

pub fn output_stats(stats: &[(String, usize)], format: OutputFormat) -> io::Result<()> {
    match format {
        OutputFormat::Json => output_stats_json(stats),
        OutputFormat::Csv => output_stats_csv(stats),
        OutputFormat::Table => output_stats_table(stats),
    }
}

fn output_stats_json(stats: &[(String, usize)]) -> io::Result<()> {
    let stdout = io::stdout();
    let mut writer = stdout.lock();
    for (value, count) in stats {
        let obj = serde_json::json!({
            "value": value,
            "count": count
        });
        serde_json::to_writer(&mut writer, &obj)?;
        writeln!(writer)?;
    }
    Ok(())
}

fn output_stats_csv(stats: &[(String, usize)]) -> io::Result<()> {
    let mut wtr = Writer::from_writer(io::stdout());
    wtr.write_record(&["value", "count"])?;
    for (value, count) in stats {
        wtr.write_record(&[value, &count.to_string()])?;
    }
    wtr.flush()?;
    Ok(())
}

fn output_stats_table(stats: &[(String, usize)]) -> io::Result<()> {
    let mut table = Table::new();
    table.set_header(vec![Cell::new("Value"), Cell::new("Count")]);
    for (value, count) in stats {
        table.add_row(vec![Cell::new(value), Cell::new(count)]);
    }
    println!("{}", table);
    Ok(())
}
