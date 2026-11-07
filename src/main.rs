//! pg-lock-guard CLI entrypoint

use clap::{Parser, ValueEnum};
use colored::*;
use pg_lock_guard::analyzer::{DangerLevel, MigrationAnalyzer, RewriteAdvisor};
use pg_lock_guard::ast::DdlParser;
use pg_lock_guard::locks::{all_pg_lock_modes, pg_lock_conflicts};
use pg_lock_guard::reporter::{JsonReporter, TerminalReporter};
use std::fs;
use std::io::{self, Read};
use std::path::PathBuf;
use std::process;

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
enum OutputFormat {
    Terminal,
    Json,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
enum CliDangerLevel {
    Safe,
    Low,
    Medium,
    High,
    Critical,
}

impl From<CliDangerLevel> for DangerLevel {
    fn from(val: CliDangerLevel) -> Self {
        match val {
            CliDangerLevel::Safe => DangerLevel::Safe,
            CliDangerLevel::Low => DangerLevel::Low,
            CliDangerLevel::Medium => DangerLevel::Medium,
            CliDangerLevel::High => DangerLevel::High,
            CliDangerLevel::Critical => DangerLevel::Critical,
        }
    }
}

#[derive(Parser, Debug)]
#[command(
    name = "pg-lock-guard",
    author = "SMK Telkom Developer <dev@smktelkom-mks.sch.id>",
    version = pg_lock_guard::VERSION,
    about = "Static DDL migration analyzer detecting dangerous ACCESS EXCLUSIVE locks with zero-downtime rewrite advice",
    long_about = "pg-lock-guard parses SQL migration files, calculates table lock modes against PostgreSQL/MySQL conflict matrices, warns of dangerous blocking locks and table rewrites, and produces safe multi-phase zero-downtime SQL rewrites."
)]
struct Cli {
    /// Path to SQL migration file (reads from STDIN if omitted or '-')
    #[arg(value_name = "FILE")]
    file: Option<PathBuf>,

    /// Target database engine (postgres or mysql)
    #[arg(short = 'd', long = "database", default_value = "postgres")]
    database: String,

    /// Target PostgreSQL major version (11, 12, 14, 15, 16)
    #[arg(long = "pg-version", default_value_t = 16)]
    pg_version: u32,

    /// Output report format
    #[arg(short = 'f', long = "format", value_enum, default_value_t = OutputFormat::Terminal)]
    format: OutputFormat,

    /// Maximum tolerable danger level before failing with exit code 1 (safe, low, medium, high, critical)
    #[arg(long = "max-danger", value_enum, default_value_t = CliDangerLevel::High)]
    max_danger: CliDangerLevel,

    /// Generate only the safe zero-downtime SQL rewrite script
    #[arg(short = 'r', long = "rewrite")]
    rewrite_only: bool,

    /// Display the complete PostgreSQL 8x8 lock conflict matrix and exit
    #[arg(long = "explain-locks")]
    explain_locks: bool,
}

fn main() {
    let cli = Cli::parse();

    if cli.explain_locks {
        print_lock_matrix();
        return;
    }

    // Read SQL input
    let (source_name, sql_content) = match &cli.file {
        Some(path) if path.to_string_lossy() != "-" => {
            let content = match fs::read_to_string(path) {
                Ok(c) => c,
                Err(err) => {
                    eprintln!("{}: Failed to read '{}': {}", "Error".bold().red(), path.display(), err);
                    process::exit(2);
                }
            };
            (path.display().to_string(), content)
        }
        _ => {
            let mut buffer = String::new();
            if let Err(err) = io::stdin().read_to_string(&mut buffer) {
                eprintln!("{}: Failed to read from STDIN: {}", "Error".bold().red(), err);
                process::exit(2);
            }
            ("<STDIN>".to_string(), buffer)
        }
    };

    if sql_content.trim().is_empty() {
        eprintln!("{}: Input SQL is empty.", "Warning".bold().yellow());
        return;
    }

    // Parse AST
    let statements = match DdlParser::parse_sql(&sql_content) {
        Ok(stmts) => stmts,
        Err(err) => {
            eprintln!("{}: Lexer/Parser failure: {}", "Error".bold().red(), err);
            process::exit(2);
        }
    };

    // If --rewrite requested, emit pure SQL rewrite recommendations
    if cli.rewrite_only {
        let mut rewritten = 0;
        for stmt in &statements {
            if let Some(sql) = RewriteAdvisor::advise(stmt) {
                println!("{}\n", sql);
                rewritten += 1;
            }
        }
        if rewritten == 0 {
            eprintln!("-- No statements required rewriting; all operations are already zero-downtime safe.");
        }
        return;
    }

    // Analyze Migration
    let analyzer = MigrationAnalyzer::new(cli.database, cli.pg_version);
    let report = analyzer.analyze_statements(&source_name, &statements);

    // Render output
    match cli.format {
        OutputFormat::Terminal => TerminalReporter::report(&report),
        OutputFormat::Json => {
            let json_out = JsonReporter::format(&report).unwrap_or_else(|e| {
                eprintln!("Failed to serialize JSON: {}", e);
                process::exit(2);
            });
            println!("{}", json_out);
        }
    }

    // CI/CD Threshold gating: fail if any finding exceeds max_danger
    let max_threshold: DangerLevel = cli.max_danger.into();
    let has_violations = report.findings.iter().any(|f| f.danger_level >= max_threshold);

    if has_violations {
        process::exit(1);
    }
}

fn print_lock_matrix() {
    println!("{}", "================================================================================".cyan());
    println!("{}", "           POSTGRESQL 8x8 TABLE LOCK MODE CONFLICT MATRIX".bold().white());
    println!("{}", "================================================================================".cyan());
    println!("Row = Requested Mode | Column = Currently Held Mode | [X] = Conflict, [.] = Allowed\n");

    let modes = all_pg_lock_modes();
    let short_names = ["AS ", "RS ", "RE ", "SUE", "S  ", "SRE", "EX ", "AE "];

    print!("REQ \\ HELD |");
    for s in &short_names {
        print!(" {} |", s);
    }
    println!();
    println!("{}", "-".repeat(50));

    for (r_idx, req) in modes.iter().enumerate() {
        print!("{:<10} |", short_names[r_idx]);
        for held in &modes {
            if pg_lock_conflicts(*held, *req) {
                print!("  {}  |", "X".bold().red());
            } else {
                print!("  {}  |", ".".green());
            }
        }
        println!(" ({})", req.name());
    }

    println!("{}", "================================================================================".cyan());
    println!("Key:");
    println!("  AS : ACCESS SHARE (SELECT)");
    println!("  RS : ROW SHARE (SELECT FOR UPDATE)");
    println!("  RE : ROW EXCLUSIVE (INSERT, UPDATE, DELETE)");
    println!("  SUE: SHARE UPDATE EXCLUSIVE (VACUUM, CREATE INDEX CONCURRENTLY, VALIDATE CONSTRAINT)");
    println!("  S  : SHARE (CREATE INDEX)");
    println!("  SRE: SHARE ROW EXCLUSIVE");
    println!("  EX : EXCLUSIVE");
    println!("  AE : ACCESS EXCLUSIVE (ALTER TABLE, TRUNCATE, VACUUM FULL, DROP TABLE)");
}
