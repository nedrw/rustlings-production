//! What `etl/1.1-extract` has to be true about.

use etl::{Input, batch, read_page};

fn input(offset: u64, event_time: u64, key: &str, value: i64) -> Input {
    Input {
        offset,
        event_time,
        key: key.to_owned(),
        value,
    }
}

fn source() -> Vec<Input> {
    (1..=5)
        .map(|offset| input(offset, offset * 10, "a", offset as i64))
        .collect()
}

#[test]
fn an_empty_source_reads_nothing_and_keeps_the_cursor() {
    let (page, next) = read_page(&[], 0, 2);
    assert!(page.is_empty());
    assert_eq!(next, 0);
    assert!(batch(&[], 0).is_empty());
}

#[test]
fn a_page_takes_the_next_records_after_the_cursor() {
    let records = source();
    let (page, next) = read_page(&records, 0, 2);
    let offsets: Vec<u64> = page.iter().map(|record| record.offset).collect();
    assert_eq!(offsets, [1, 2]);
    assert_eq!(next, 2);

    let (page, next) = read_page(&records, next, 2);
    let offsets: Vec<u64> = page.iter().map(|record| record.offset).collect();
    assert_eq!(offsets, [3, 4]);
    assert_eq!(next, 4);

    let (page, next) = read_page(&records, next, 2);
    let offsets: Vec<u64> = page.iter().map(|record| record.offset).collect();
    assert_eq!(offsets, [5]);
    assert_eq!(next, 5);

    let (page, next) = read_page(&records, next, 2);
    assert!(page.is_empty());
    assert_eq!(next, 5);
}

#[test]
fn a_zero_limit_does_not_advance_the_cursor() {
    let records = source();
    let (page, next) = read_page(&records, 0, 0);
    assert!(page.is_empty());
    assert_eq!(next, 0);
    let (page, next) = read_page(&records, 3, 0);
    assert!(page.is_empty());
    assert_eq!(next, 3);
}

#[test]
fn batch_returns_every_record_after_the_offset() {
    let records = source();
    let all: Vec<u64> = batch(&records, 0)
        .iter()
        .map(|record| record.offset)
        .collect();
    assert_eq!(all, [1, 2, 3, 4, 5]);
    let tail: Vec<u64> = batch(&records, 2)
        .iter()
        .map(|record| record.offset)
        .collect();
    assert_eq!(tail, [3, 4, 5]);
    assert!(batch(&records, 5).is_empty());
}

#[test]
fn a_cursor_beyond_the_end_stays_put() {
    let records = source();
    let (page, next) = read_page(&records, 99, 2);
    assert!(page.is_empty());
    assert_eq!(next, 99);
    assert!(batch(&records, 99).is_empty());
}

#[test]
fn records_on_the_cursor_are_not_returned_again() {
    let records = source();
    let (page, next) = read_page(&records, 1, 3);
    let offsets: Vec<u64> = page.iter().map(|record| record.offset).collect();
    assert_eq!(offsets, [2, 3, 4]);
    assert_eq!(next, 4);
    let (page, _) = read_page(&records, 2, 1);
    assert_eq!(page.len(), 1);
    assert_eq!(page[0].offset, 3);
}
