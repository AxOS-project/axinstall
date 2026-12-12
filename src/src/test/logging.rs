use crate::logging::{format_log_entry, level_for};
use flexi_logger::DeferredNow;
use log::{Level, LevelFilter, Record};

#[test]
fn level_for_maps_verbosity() {
    assert_eq!(level_for(0), LevelFilter::Info);
    assert_eq!(level_for(1), LevelFilter::Debug);
    assert_eq!(level_for(2), LevelFilter::Trace);
    assert_eq!(level_for(99), LevelFilter::Trace);
}

#[test]
fn format_log_entry_writes_level_and_message() {
    let mut buf = Vec::new();
    let mut now = DeferredNow::new();
    let record = Record::builder()
        .args(format_args!("hello log"))
        .level(Level::Info)
        .build();

    format_log_entry(&mut buf, &mut now, &record).unwrap();

    let output = String::from_utf8(buf).unwrap();
    assert!(output.contains("INFO"));
    assert!(output.contains("hello log"));
}
