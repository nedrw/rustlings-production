//! A small SQL engine: heap pages, one B-tree index, statistics, and a cost-based planner.
//!
//! Every step of this track adds to the library; the binary stays a shell.
//!
//! Nothing here reads a clock: cost is counted in pages read and rows touched, so a plan's estimate
//! and a measurement can be compared without a stopwatch.

/// The version of the service.
#[must_use]
pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

// The region later scaffolds are allowed to write into (authoring.md §5). A scaffold may only
// *insert* lines inside it, and only *remove* nothing.
// kiln:scaffold:begin
// kiln:scaffold:end

/// One row in the table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    /// The row's identity — the column the index is built on.
    pub id: u64,
    /// A label; `None` when the row has no name.
    pub name: Option<String>,
    /// The age column; `None` when it is missing.
    pub age: Option<u32>,
}

/// How many rows one heap page holds.
pub const ROWS_PER_PAGE: usize = 4;

/// What one sequential scan read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Scan {
    /// The rows, in insertion order.
    pub rows: Vec<Row>,
    /// How many pages the scan touched.
    pub pages_read: usize,
}

/// A table stored in fixed-size heap pages.
#[derive(Debug, Default)]
pub struct Heap {
    pages: Vec<Vec<Row>>,
}

impl Heap {
    /// An empty heap.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// How many rows are stored.
    #[must_use]
    pub fn len(&self) -> usize {
        self.pages.iter().map(Vec::len).sum()
    }

    /// `true` when the heap holds nothing.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// How many pages the heap has allocated.
    #[must_use]
    pub fn pages(&self) -> usize {
        self.pages.len()
    }

    /// Insert `row` into the first page with room, allocating one when needed; answer its page.
    pub fn insert(&mut self, row: Row) -> usize {
        let _ = row;
        todo!("put the row in the first page with room, or a new page")
    }

    /// Read every page once and answer the rows and how many pages were read.
    #[must_use]
    pub fn scan(&self) -> Scan {
        todo!("read every page once, in page order")
    }
}
