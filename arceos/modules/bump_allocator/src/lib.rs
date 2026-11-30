#![no_std]

use allocator::{AllocError, AllocResult, BaseAllocator, ByteAllocator, PageAllocator};
use core::{alloc::Layout, ptr::NonNull};

#[derive(Clone, Copy)]
struct Region {
    start: usize,
    end: usize,
    byte_pos: usize,
    page_pos: usize,
}

impl Region {
    const EMPTY: Self = Self {
        start: 0, end: 0, byte_pos: 0, page_pos: 0,
    };
}

/// Bytes grow upward; pages grow downward.
/// Byte storage is reused after all byte allocations are released.
/// Page allocations are retained.
pub struct EarlyAllocator<const SIZE: usize> {
    regions: [Region; 32],
    region_count: usize,
    allocations: usize,
}

fn align_up(value: usize, align: usize) -> Option<usize> {
    value.checked_add(align - 1).map(|v| v & !(align - 1))
}

impl<const SIZE: usize> EarlyAllocator<SIZE> {
    pub const fn new() -> Self {
        Self {
            regions: [Region::EMPTY; 32],
            region_count: 0,
            allocations: 0,
        }
    }
}

impl<const SIZE: usize> BaseAllocator for EarlyAllocator<SIZE> {
    fn init(&mut self, start: usize, size: usize) {
        *self = Self::new();
        self.add_memory(start, size).expect("invalid allocator memory");
    }

    fn add_memory(&mut self, start: usize, size: usize) -> AllocResult {
        if !SIZE.is_power_of_two() || size == 0 {
            return Err(AllocError::InvalidParam);
        }
        let end = start.checked_add(size).ok_or(AllocError::InvalidParam)?;
        if self.regions[..self.region_count].iter()
            .any(|r| start < r.end && r.start < end)
        {
            return Err(AllocError::MemoryOverlap);
        }
        let start = align_up(start, SIZE).ok_or(AllocError::InvalidParam)?;
        let end = end & !(SIZE - 1);
        if start >= end {
            return Err(AllocError::InvalidParam);
        }
        if self.region_count == self.regions.len() {
            return Err(AllocError::NoMemory);
        }
        self.regions[self.region_count] = Region {
            start, end, byte_pos: start, page_pos: end,
        };
        self.region_count += 1;
        Ok(())
    }
}

impl<const SIZE: usize> ByteAllocator for EarlyAllocator<SIZE> {
    fn alloc(&mut self, layout: Layout) -> AllocResult<NonNull<u8>> {
        let count = self.allocations.checked_add(1).ok_or(AllocError::NoMemory)?;
        for r in &mut self.regions[..self.region_count] {
            let Some(start) = align_up(r.byte_pos, layout.align()) else {
                continue;
            };
            let Some(end) = start.checked_add(layout.size().max(1)) else {
                continue;
            };
            if end <= r.page_pos {
                let ptr = NonNull::new(start as *mut u8)
                    .ok_or(AllocError::InvalidParam)?;
                r.byte_pos = end;
                self.allocations = count;
                return Ok(ptr);
            }
        }
        Err(AllocError::NoMemory)
    }

    fn dealloc(&mut self, _pos: NonNull<u8>, _layout: Layout) {
        assert!(self.allocations > 0, "unbalanced deallocation");
        self.allocations -= 1;
        if self.allocations == 0 {
            for r in &mut self.regions[..self.region_count] {
                r.byte_pos = r.start;
            }
        }
    }

    fn total_bytes(&self) -> usize {
        self.regions[..self.region_count].iter()
            .map(|r| r.page_pos - r.start).sum()
    }

    fn used_bytes(&self) -> usize {
        self.regions[..self.region_count].iter()
            .map(|r| r.byte_pos - r.start).sum()
    }

    fn available_bytes(&self) -> usize {
        self.regions[..self.region_count].iter()
            .map(|r| r.page_pos - r.byte_pos).sum()
    }
}

impl<const SIZE: usize> PageAllocator for EarlyAllocator<SIZE> {
    const PAGE_SIZE: usize = SIZE;

    fn alloc_pages(&mut self, num_pages: usize, align_pow2: usize)
        -> AllocResult<usize>
    {
        if num_pages == 0 || align_pow2 >= usize::BITS as usize {
            return Err(AllocError::InvalidParam);
        }
        let bytes = num_pages.checked_mul(SIZE).ok_or(AllocError::NoMemory)?;
        let align = (1usize << align_pow2).max(SIZE);
        for r in &mut self.regions[..self.region_count] {
            let Some(start) = r.page_pos.checked_sub(bytes) else {
                continue;
            };
            let start = start & !(align - 1);
            if start >= r.byte_pos {
                r.page_pos = start;
                return Ok(start);
            }
        }
        Err(AllocError::NoMemory)
    }

    fn dealloc_pages(&mut self, _pos: usize, _num_pages: usize) {
        // This early allocator retains allocated pages.
    }

    fn total_pages(&self) -> usize {
        self.regions[..self.region_count].iter()
            .map(|r| (r.end - r.start) / SIZE).sum()
    }

    fn used_pages(&self) -> usize {
        self.regions[..self.region_count].iter()
            .map(|r| (r.end - r.page_pos) / SIZE).sum()
    }

    fn available_pages(&self) -> usize {
        self.regions[..self.region_count].iter()
            .map(|r| {
                align_up(r.byte_pos, SIZE)
                    .filter(|start| *start <= r.page_pos)
                    .map_or(0, |start| (r.page_pos - start) / SIZE)
            }).sum()
    }
}
