//! Terminal reporter for printing colored migration safety analysis.

use crate::analyzer::rules::MigrationReport;
use crate::analyzer::severity::DangerLevel;
use colored::*;

pub struct TerminalReporter;

impl TerminalReporter {
    pub fn report(report: &MigrationReport) {
        println!("{}", "=".repeat(80).cyan());
        println!(
            "{} {} - DDL Migration Lock Guard Report",
            "🛡️".bold(),
            "pg-lock-guard".bold().white()
        );
        println!("{}", "=".repeat(80).cyan());
        println!("Source:        {}", report.source_name.bold().yellow());
        println!("Target Engine: {} (Version {})", report.database.bold(), report.pg_version);
        println!("Statements:    {}", report.total_statements);
        println!();

        // Summary Statistics Box
        println!("{}", "--- Summary Lock Risk Profile ---".bold());
        let crit_str = format!("CRITICAL: {}", report.critical_count);
        let high_str = format!("HIGH:     {}", report.high_count);
        let med_str = format!("MEDIUM:   {}", report.medium_count);
        let low_str = format!("LOW:      {}", report.low_count);
        let safe_str = format!("SAFE:     {}", report.safe_count);

        println!(
            "  {} | {} | {} | {} | {}",
            if report.critical_count > 0 { crit_str.bold().red() } else { crit_str.normal() },
            if report.high_count > 0 { high_str.bold().bright_red() } else { high_str.normal() },
            if report.medium_count > 0 { med_str.bold().yellow() } else { med_str.normal() },
            low_str.blue(),
            safe_str.green()
        );
        println!();

        // Detailed Findings
        if !report.findings.is_empty() {
            println!("{}", "--- Statement Findings ---".bold());
            for (idx, finding) in report.findings.iter().enumerate() {
                let badge = match finding.danger_level {
                    DangerLevel::Critical => "[CRITICAL]".bold().white().on_red(),
                    DangerLevel::High => "[HIGH]".bold().white().on_bright_red(),
                    DangerLevel::Medium => "[MEDIUM]".bold().black().on_yellow(),
                    DangerLevel::Low => "[LOW]".bold().white().on_blue(),
                    DangerLevel::Safe => "[SAFE]".bold().white().on_green(),
                };

                println!(
                    "\n{}. Line {:<3} {} {} [{}]",
                    idx + 1,
                    finding.line,
                    badge,
                    finding.title.bold(),
                    finding.rule_id.cyan()
                );
                println!("   SQL:         {}", finding.statement.bright_white());
                if let Some(tbl) = &finding.table {
                    println!("   Table:       {}", tbl.yellow());
                }
                println!("   Lock Mode:   {}", finding.lock_mode.bold());
                println!(
                    "   Impact:      Blocks Reads: {} | Blocks Writes: {} | Table Rewrite: {}",
                    if finding.blocks_reads { "YES".red().bold() } else { "NO".green() },
                    if finding.blocks_writes { "YES".red().bold() } else { "NO".green() },
                    if finding.table_rewrite { "YES".red().bold() } else { "NO".green() },
                );
                println!("   Explanation: {}", finding.description);

                if let Some(adv) = &finding.advice {
                    println!("   Advice:      {}", adv.italic());
                }

                if let Some(rewrite) = &finding.safe_rewrite_sql {
                    println!("\n   {}", "Safe Zero-Downtime Rewrite Alternative:".bold().green());
                    for line in rewrite.lines() {
                        println!("     {}", line.bright_green());
                    }
                }
            }
        }

        println!();
        println!("{}", "-".repeat(80));
        if report.is_safe_for_production {
            println!(
                "{} {}",
                "✓ PASSED:".bold().green(),
                "Migration is verified ZERO-DOWNTIME safe for production!".bold().green()
            );
        } else {
            println!(
                "{} {} ({} critical, {} high risk operations)",
                "✗ FAILED:".bold().red(),
                "Migration contains blocking DDL operations that can stall production traffic!".bold().red(),
                report.critical_count,
                report.high_count
            );
        }
        println!("{}", "=".repeat(80).cyan());
    }
}
