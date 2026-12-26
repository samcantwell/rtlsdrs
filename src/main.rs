use clap::{Parser, ValueEnum};
use rtlsdrs::{Config, Device, Frequency};
use serde_json::json;
use std::fs::File;
use std::io::{self, Read, Write};
use std::path::PathBuf;
use std::process::ExitCode;

const SAMPLE_RATE: u32 = 2_048_000;

#[derive(Clone, ValueEnum)]
enum Format {
    Raw,
    Sigmf,
}

enum Output {
    Stdout,
    Raw(File),
    Sigmf(File),
}

impl Output {
    fn create_new(
        output_file: Option<PathBuf>,
        format: &Format,
        config: &Config,
    ) -> io::Result<Self> {
        match output_file {
            None => Ok(Self::Stdout),
            Some(filename) => match format {
                Format::Raw => Ok(Self::Raw(File::create_new(filename)?)),
                Format::Sigmf => {
                    if filename.extension().is_some_and(|x| x == "sigmf-data") {
                        let mut filename_meta = filename.clone();
                        filename_meta.set_extension("sigmf-meta");
                        std::fs::write(filename_meta, Self::sigmf_meta(config))?;
                        Ok(Self::Sigmf(File::create_new(filename)?))
                    } else {
                        Err(io::ErrorKind::InvalidFilename.into())
                    }
                }
            },
        }
    }

    fn sigmf_meta(config: &Config) -> String {
        let metadata = json!({
            "global": {
                "core:datatype": "u8",
                "core:sample_rate": SAMPLE_RATE,
                "core:hw": "RTL-SDR",
                "core:version": "1.2.6"
            },
            "captures": [
                {
                    "core:sample_start": 0,
                    "core:frequency": config.center.hz(),
                }
            ],
            "annotations": []
        });
        serde_json::to_string_pretty(&metadata).unwrap()
    }
}

impl Write for Output {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        match self {
            Self::Stdout => io::stdout().write(buf),
            Self::Raw(file) | Self::Sigmf(file) => file.write(buf),
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        match self {
            Self::Stdout => io::stdout().flush(),
            Self::Raw(file) | Self::Sigmf(file) => file.flush(),
        }
    }
}

#[derive(Parser)]
struct Args {
    #[arg(long, short, value_name = "CENTER_FREQUENCY_HZ")]
    frequency: Frequency,

    output_file: Option<PathBuf>,

    #[arg(value_enum, long, default_value_t = Format::Raw, requires = "output_file")]
    format: Format,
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

    let mut output = match Output::create_new(args.output_file, &args.format, &config) {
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
