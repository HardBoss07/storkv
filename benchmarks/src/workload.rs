//! Workload operation mixes from the YCSB core suite.

use crate::cli::WorkloadKind;

/// One operation executed by a worker.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Operation {
    /// Read one key.
    Read,
    /// Insert one key.
    Insert,
    /// Overwrite one key.
    Update,
    /// Scan one contiguous key range.
    Scan,
    /// Read one key and write it back.
    ReadModifyWrite,
}

/// One standardized workload profile.
#[derive(Debug, Clone, Copy)]
pub struct Workload {
    kind: WorkloadKind,
}

impl Workload {
    /// Build a workload from the command line value.
    pub const fn new(kind: WorkloadKind) -> Self {
        Self { kind }
    }

    /// Return the operation for the given sequence number.
    pub const fn operation(self, sequence: u64) -> Operation {
        match self.kind {
            WorkloadKind::WLoad => Operation::Insert,
            WorkloadKind::WA => mix(sequence, 50, Operation::Read, Operation::Update),
            WorkloadKind::WB => mix(sequence, 95, Operation::Read, Operation::Update),
            WorkloadKind::WD => mix(sequence, 95, Operation::Read, Operation::Insert),
            WorkloadKind::WE => mix(sequence, 95, Operation::Scan, Operation::Insert),
            WorkloadKind::WF => mix(sequence, 50, Operation::Read, Operation::ReadModifyWrite),
        }
    }
}

const fn mix(sequence: u64, read_percent: u64, read: Operation, write: Operation) -> Operation {
    if sequence % 100 < read_percent {
        read
    } else {
        write
    }
}
