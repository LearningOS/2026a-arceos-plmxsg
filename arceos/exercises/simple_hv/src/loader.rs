use std::io::{self, Read};
use std::fs::File;
use alloc::vec::Vec;
use axhal::paging::MappingFlags;
use axhal::mem::PAGE_SIZE_4K;
use axmm::AddrSpace;
use crate::VM_ENTRY;

pub fn load_vm_image(fname: &str, uspace: &mut AddrSpace) -> io::Result<()> {
    ax_println!("app: {}", fname);
    let mut file = File::open(fname)?;
    let mut data = Vec::new();
    file.read_to_end(&mut data)?;
    assert!(!data.is_empty(), "empty guest image");

    let size = data.len().checked_add(PAGE_SIZE_4K - 1)
        .expect("guest image too large") & !(PAGE_SIZE_4K - 1);

    uspace.map_alloc(
        VM_ENTRY.into(),
        size,
        MappingFlags::READ | MappingFlags::WRITE
            | MappingFlags::EXECUTE | MappingFlags::USER,
        true,
    )?;
    uspace.write(VM_ENTRY.into(), &data)?;
    Ok(())
}
