//! tt-hear: capture, segment and transcribe on this machine, and speak `tt-capture-proto` v1 on stdio.
//! Every module except the capture and the engines is a pure struct with a `cargo test`.
pub mod backlog;
pub mod capture;
pub mod cli;
pub mod clock;
pub mod device;
pub mod engine;
pub mod lang;
pub mod pipeline;
pub mod resample;
pub mod ring;
pub mod segment;
pub mod sys;
pub mod text;
pub mod vad;
