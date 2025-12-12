//! tock-gen: Code generator for Tock OS peripheral drivers
//!
//! This tool generates Rust driver code from YAML configuration files.
//!
//! Usage:
//!   tock-gen <input.yaml> -o <output.rs>

mod codegen;
mod schema;

use anyhow::{Context, Result};
use clap::Parser;
use std::fs;
use std::path::PathBuf;

use codegen::CodeGenerator;
use schema::DriverConfig;

#[derive(Parser, Debug)]
#[command(name = "tock-gen")]
#[command(author = "Tock Contributors")]
#[command(version = "0.1.0")]
#[command(about = "Generate Tock OS peripheral drivers from YAML configuration")]
struct Args {
    /// Input YAML configuration file
    #[arg(value_name = "INPUT")]
    input: PathBuf,

    /// Output Rust file (defaults to stdout if not specified)
    #[arg(short, long, value_name = "OUTPUT")]
    output: Option<PathBuf>,

    /// Print parsed configuration (for debugging)
    #[arg(long)]
    debug: bool,
}

fn main() -> Result<()> {
    let args = Args::parse();

    // Read input file
    let yaml_content = fs::read_to_string(&args.input)
        .with_context(|| format!("Failed to read input file: {:?}", args.input))?;

    // Parse YAML
    let config = DriverConfig::from_yaml(&yaml_content)
        .with_context(|| format!("Failed to parse YAML configuration"))?;

    if args.debug {
        eprintln!("Parsed configuration:");
        eprintln!("{:#?}", config);
        eprintln!();
    }

    // Generate code
    let generator = CodeGenerator::new(&config);
    let generated_code = generator.generate();

    // Output
    match args.output {
        Some(output_path) => {
            fs::write(&output_path, &generated_code)
                .with_context(|| format!("Failed to write output file: {:?}", output_path))?;
            eprintln!("Generated: {:?}", output_path);
        }
        None => {
            println!("{}", generated_code);
        }
    }

    Ok(())
}
