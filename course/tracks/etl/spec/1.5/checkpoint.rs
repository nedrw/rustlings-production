//! What `etl/1.5-checkpoint` has to be true about.

use etl::checkpoint::Checkpoint;
use etl::load::Sink;
use etl::watermark::Window;

fn window(key: &str, start: u64, total: i64) -> Window {
    Window {
        key: key.to_owned(),
        start,
        total,
    }
}

#[test]
fn a_new_checkpoint_is_empty_at_offset_zero() {
    let checkpoint = Checkpoint::new();
    assert_eq!(checkpoint.offset, 0);
    assert!(checkpoint.sink.is_empty());
}

#[test]
fn save_copies_the_sink_at_that_offset() {
    let mut sink = Sink::new();
    sink.load(&[window("a", 0, 5)]);
    let checkpoint = Checkpoint::save(2, &sink);
    assert_eq!(checkpoint.offset, 2);
    assert_eq!(checkpoint.sink.get("a", 0), Some(5));
    sink.load(&[window("b", 0, 7)]);
    assert_eq!(checkpoint.sink.len(), 1);
    assert_eq!(checkpoint.sink.get("b", 0), None);
    assert_eq!(sink.len(), 2);
}

#[test]
fn resume_restores_the_sink_and_returns_the_offset() {
    let mut saved = Sink::new();
    saved.load(&[window("a", 0, 5)]);
    let checkpoint = Checkpoint::save(4, &saved);
    let mut sink = Sink::new();
    sink.load(&[window("stale", 0, 99)]);
    let offset = checkpoint.resume(&mut sink);
    assert_eq!(offset, 4);
    assert_eq!(sink, saved);
    assert_eq!(sink.get("stale", 0), None);
}

#[test]
fn a_crash_between_pages_resumes_without_duplicates() {
    let page_one = [window("a", 0, 5)];
    let page_two = [window("b", 0, 7)];
    let mut final_sink = Sink::new();
    final_sink.load(&page_one);
    final_sink.load(&page_two);

    let mut sink = Sink::new();
    sink.load(&page_one);
    let checkpoint = Checkpoint::save(2, &sink);
    sink.load(&page_two);

    let mut resumed = Sink::new();
    let offset = checkpoint.resume(&mut resumed);
    assert_eq!(offset, 2);
    assert_eq!(resumed.get("b", 0), None);
    let report = resumed.load(&page_two);
    assert_eq!(
        report,
        etl::load::LoadReport {
            inserted: 1,
            updated: 0,
        }
    );
    assert_eq!(resumed, final_sink);
}

#[test]
fn a_checkpoint_saved_before_the_load_would_lose_the_rows() {
    let mut sink = Sink::new();
    let early = Checkpoint::save(2, &sink);
    sink.load(&[window("a", 0, 5)]);
    let late = Checkpoint::save(2, &sink);
    assert_eq!(early.sink.len(), 0);
    assert_eq!(late.sink.len(), 1);
    let mut restored = Sink::new();
    early.resume(&mut restored);
    assert!(restored.is_empty());
}
