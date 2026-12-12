use flexi_logger::{style, DeferredNow, LogSpecification, Logger};
use log::{LevelFilter};
use std::io::Write;


pub fn init(verbosity: usize) {
    let log_specification = LogSpecification::builder()
        .default(level_for(verbosity))
        .build();
    Logger::with(log_specification)
        .format(format_log_entry)
        .start()
        .unwrap();
}

/// Returns the log level for the number of `-v` flags given.
pub(crate) fn level_for(verbosity: usize) -> LevelFilter {
    match verbosity {
        0 => LevelFilter::Info,
        1 => LevelFilter::Debug,
        _ => LevelFilter::Trace,
    }
}

/// Formats a log entry with color
pub(crate) fn format_log_entry(
    w: &mut dyn Write,
    now: &mut DeferredNow,
    record: &log::Record,
) -> std::io::Result<()> {
    let msg = record.args().to_string();
    let level = record.level();
    let (h, m, s) = now.now().time().as_hms();
    write!(
        w,
        "[ {} ] {}:{}:{} {}",
        style(level).paint(level.to_string()),
        h,
        m,
        s,
        msg
    )
}