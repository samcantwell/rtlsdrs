//! This crate is a driver for the RTL-SDR BLOG V3 with demodulator RTL2832U
//! and tuner R820T.
//!
//! It handles initialisation of the SDR and bulk data reading if IQ samples.

use nusb::io::EndpointRead;
use nusb::transfer::{Bulk, ControlOut, ControlType, Recipient};
use nusb::{Interface, MaybeFuture};
use std::io;
use std::time::Duration;

const TIMEOUT_DURATION: Duration = Duration::from_millis(300);

pub enum Block {
    Usb = 1,
    Sys = 2,
    I2c = 6,
}

// Vendor ID and product ID of the RTL2832U
const RTL_VID: u16 = 0x0bda;
const RTL_PID: u16 = 0x2838;

const R820T_DEV_ADDR: u16 = 0x0034;

const USB_TRANSFER_SIZE: usize = 32768;
const NUM_USB_TRANSFERS: usize = 32;

pub struct Config {
    pub center_hz: u32,
    pub sample_rate_hz: u32,
    // gain: Gain,
}

pub struct Device {
    reader: EndpointRead<Bulk>,
}

impl Device {
    /// Returns an initialised RTL-SDR Device.
    ///
    /// The returned Device is immediately ready to begin streaming IQ data.
    ///
    /// # Errors
    ///
    /// Returns an `io::Error` when claiming the USB interface or initialising
    /// the RTL-SDR fails.
    pub fn open(_config: Config) -> Result<Self, io::Error> {
        // Claim interface
        let device_info = nusb::list_devices()
            .wait()?
            .find(|dev| dev.vendor_id() == RTL_VID && dev.product_id() == RTL_PID)
            .ok_or(io::ErrorKind::NotFound)?;

        let device = device_info.open().wait()?;
        let interface = device.claim_interface(0).wait()?;

        // Turn on PLL and ADC
        write_reg(&interface, Block::Sys, 0x3000, &[0xe8])?;
        // Enable full packet mode
        write_reg(&interface, Block::Usb, 0x2000, &[0x09])?;
        // Connect ADC to USB FIFO
        write_demod_reg(&interface, 0, 0x06, &[0x80])?;
        // Enable raw IQ output
        write_demod_reg(&interface, 0, 0x19, &[0x05])?;
        // Set AGC target level
        write_demod_reg(&interface, 1, 0x03, &[0x80, 0xcc])?;
        // Enable spectral inversion and disable adjacent-channel rejection
        write_demod_reg(&interface, 1, 0x15, &[0x01])?;
        // Demod FSM (prevents data drop)
        write_demod_reg(&interface, 1, 0x93, &[0xf0])?;
        // Set resampler rate
        write_demod_reg(&interface, 1, 0x9f, &[0x03, 0x84, 0x00, 0x00])?;
        // Crear DDC frequency shift
        write_demod_reg(&interface, 1, 0x16, &[0x00, 0x00, 0x00])?;
        // Set DDC IF
        write_demod_reg(&interface, 1, 0x19, &[0x3c, 0x99, 0x9a])?;
        // Soft reset and open I2C repeater
        write_demod_reg(&interface, 1, 0x01, &[0x14])?;
        write_demod_reg(&interface, 1, 0x01, &[0x18])?;

        // Initialise tuner
        write_i2c_reg(
            &interface,
            0x05,
            &[0x80, 0x13, 0x70, 0xc0, 0x40, 0xdb, 0x6b],
        )?;
        write_i2c_reg(&interface, 0x0c, &[0xf0, 0x00, 0x00, 0x00])?;
        write_i2c_reg(
            &interface,
            0x13,
            &[0x31, 0x0f, 0x00, 0xc0, 0x30, 0x48, 0xec],
        )?;
        write_i2c_reg(&interface, 0x1a, &[0x60, 0x00, 0x54, 0xae, 0x4e, 0xc0])?;

        // Set tuner mixor devider
        write_i2c_reg(&interface, 0x10, &[0x84])?;
        // Set PLL integer part
        write_i2c_reg(&interface, 0x14, &[0x0b])?;
        // Set PLL fractional part
        write_i2c_reg(&interface, 0x15, &[0x0b, 0x76])?;

        let reader = interface
            .endpoint::<nusb::transfer::Bulk, nusb::transfer::In>(0x81)?
            .reader(USB_TRANSFER_SIZE)
            .with_num_transfers(NUM_USB_TRANSFERS);

        Ok(Self { reader })
    }
}

impl io::Read for Device {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.reader.read(buf)
    }
}

fn write_reg(interface: &Interface, block: Block, addr: u16, data: &[u8]) -> Result<(), io::Error> {
    interface
        .control_out(
            ControlOut {
                control_type: ControlType::Vendor,
                recipient: Recipient::Device,
                request: 0,
                value: addr,
                index: (block as u16) << 8 | 0x10,
                data,
            },
            TIMEOUT_DURATION,
        )
        .wait()
        .map_err(io::Error::other)
}

fn write_demod_reg(
    interface: &Interface,
    page: u8,
    addr: u8,
    data: &[u8],
) -> Result<(), io::Error> {
    interface
        .control_out(
            ControlOut {
                control_type: ControlType::Vendor,
                recipient: Recipient::Device,
                request: 0,
                value: u16::from(addr) << 8 | 0x20,
                index: u16::from(page) | 0x10,
                data,
            },
            TIMEOUT_DURATION,
        )
        .wait()
        .map_err(io::Error::other)
}

fn write_i2c_reg(interface: &Interface, reg_addr: u8, data: &[u8]) -> Result<(), io::Error> {
    let mut formatted_data = vec![reg_addr];
    formatted_data.append(&mut data.to_vec());
    write_reg(interface, Block::I2c, R820T_DEV_ADDR, &formatted_data)
}
