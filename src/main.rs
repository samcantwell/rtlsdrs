use rtlsdrs::{Config, Device};
use std::io::{self, Read, Write};

fn main() {
    let config = Config {
        center_hz: 100_000_000,
        sample_rate_hz: 2_048_000,
    };

    let mut device = Device::open(config).expect("Device failed to open");

    loop {
        let mut buf = [0u8; 16384];
        let n = device.read(&mut buf).expect("Failed to read data");
        io::stdout().write_all(&buf[..n]).expect("Failed to write");
    }
}
