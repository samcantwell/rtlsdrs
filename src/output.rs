use crate::Config;
use crate::SAMPLE_RATE;
use clap::ValueEnum;
use serde_json::json;
use std::fs::File;
use std::io;
use std::path::PathBuf;

#[derive(Clone, ValueEnum)]
pub enum Format {
    Raw,
    Sigmf,
}

pub enum Output {
    Stdout,
    Raw(File),
    Sigmf(File),
}

impl Output {
    pub fn create_new(
        output_file: Option<PathBuf>,
        format: &Format,
        config: &Config,
    ) -> io::Result<Self> {
        match output_file {
            None => Ok(Self::Stdout),
            Some(filename) => match format {
                Format::Raw => Ok(Self::Raw(File::create_new(filename)?)),
                Format::Sigmf => Self::create_sigmf(filename, config),
            },
        }
    }

    fn create_sigmf(filename: PathBuf, config: &Config) -> io::Result<Self> {
        if filename.extension().is_some_and(|x| x == "sigmf-data") {
            let mut filename_meta = filename.clone();
            filename_meta.set_extension("sigmf-meta");
            std::fs::write(filename_meta, Self::sigmf_meta(config))?;
            Ok(Self::Sigmf(File::create_new(filename)?))
        } else {
            Err(io::ErrorKind::InvalidFilename.into())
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

impl io::Write for Output {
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
