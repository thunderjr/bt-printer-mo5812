//! Printer ownership: one thread owns the Bluetooth link, runs the job queue and answers status.
pub mod transport;
mod actor;

pub use actor::{JobRequest, Printer, PrinterWorker};
pub use transport::{Backend, Transport};
