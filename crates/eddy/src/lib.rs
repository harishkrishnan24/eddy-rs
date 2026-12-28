//! eddy: the API that a user program imports to describe a job.

mod data_stream;
mod environment;

pub use data_stream::DataStream;
pub use environment::{BuildError, Environment};
