use clap::Parser;
use rtlsdrs::{Config, Device, Frequency};
use std::io::{Read, Write};
use std::path::PathBuf;
use std::process::ExitCode;

mod output;

const SAMPLE_RATE: u32 = 2_048_000;

#[derive(Parser)]
struct Args {
    #[arg(long, short, value_name = "CENTER_FREQUENCY_HZ")]
    frequency: Frequency,

    output_file: Option<PathBuf>,

    #[arg(value_enum, long, default_value_t = output::Format::Raw, requires = "output_file")]
    format: output::Format,
}

fn main() -> ExitCode {
    let args = Args::parse();

    let config = Config {
        center: args.frequency,
    };

    let mut device = match Device::open(&config) {
        Ok(device) => device,
        Err(e) => {
            eprintln!("Failed to open device: {e}");
            return ExitCode::FAILURE;
        }
    };

    let mut output = match output::Output::create_new(args.output_file, &args.format, &config) {
        Ok(output) => output,
        Err(e) => {
            eprintln!("Failed to create output file: {e}");
            return ExitCode::FAILURE;
        }
    };

    loop {
        let mut buf = [0u8; 16384];
        let n = device.read(&mut buf).expect("Failed to read from device");
        output.write_all(&buf[..n]).expect("Failed to write output");
    }
}
