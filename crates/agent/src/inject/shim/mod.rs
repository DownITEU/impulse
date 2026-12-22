//! Wine's `crypt32` lacks certificate property 107 (SHA-256 of the encoded certificate), which Tophat's signature
//! check asks: a signed trainer would not load. In the target alone, the `CertGetCertificateContextProperty`
//! export is redirected to a stub that answers 107 and sends every other call on. Importers bind to an export when
//! they load, so this runs before the image maps, and loads `crypt32.dll` first where the target has not.

mod probe;
mod stub;
#[cfg(test)]
pub(super) mod tests;

use std::{ffi::c_void, io::Read, mem, ptr};

use anyhow::{Context, Result, ensure};
use windows_sys::Win32::System::{
    Diagnostics::Debug::FlushInstructionCache,
    Memory::{MEM_FREE, MEMORY_BASIC_INFORMATION, PAGE_EXECUTE_READ, VirtualProtectEx, VirtualQueryEx},
    ProcessStatus::{LIST_MODULES_32BIT, LIST_MODULES_64BIT},
};

use super::{self as inject, PAGE, Remote, overwrite};
use crate::{handle::Handle, image::locked, process, unhook};

const CERT_GET_PROPERTY: &str = "CertGetCertificateContextProperty";
const HASH_CERTIFICATE: &str = "CryptHashCertificate2";
/// `VirtualAllocEx` rounds an address down to this.
const GRANULARITY: usize = 0x1_0000;

/// Does nothing on Windows or where Wine answers 107. A probe that cannot say leaves the target alone and the
/// load goes on: it fails later only where it would have anyway.
pub(crate) fn cert_sha256(process: &Handle, pid: u32, wow64: bool) -> Result<()> {
    match probe::lacks_sha256_property() {
        Ok(true) => {
            log::debug!("crypt32 lacks certificate property 107: the stub goes into process {pid}");
            install(process, pid, wow64)
        }
        Ok(false) => {
            log::debug!("crypt32 answers certificate property 107: process {pid} is left as it is");
            Ok(())
        }
        Err(why) => {
            log::warn!("crypt32 is left as it is: {why}");
            Ok(())
        }
    }
}

fn install(process: &Handle, pid: u32, wow64: bool) -> Result<()> {
    // Read once and held against replacement until the target has loaded it: the header, the slot and the
    // functions all come from the file the target gets.
    let (mut file, path) = locked(&inject::system_file(wow64, "crypt32.dll")?)?;
    let mut image = Vec::new();
    file.read_to_end(&mut image)?;
    let mut lock = Some(file);
    let disk = pe::header_of(&image).with_context(|| format!("{} is not a PE image", path.display()))?;
    let export = |name| pe::export_slot_of(&image, name).with_context(|| format!("{} has no {name}", path.display()));
    let (slot, original) = export(CERT_GET_PROPERTY)?;
    let (_, hash) = export(HASH_CERTIFICATE)?;

    let base = if let Some(base) = crypt32_base(process, pid, wow64, &disk)? {
        base
    } else {
        // A loader that timed out may yet open the file: the lock stays until exit.
        inject::load_library_at(process, pid, wow64, &path, || mem::forget(lock.take()))?;
        crypt32_base(process, pid, wow64, &disk)?.with_context(|| format!("crypt32.dll did not load in process {pid}"))?
    };
    let at = |rva| address(base, rva, wow64);
    let code = stub::build(wow64, at(original), at(hash));

    let slot_bytes = inject::read(process, at(slot), 4)?;
    let current = u32::from_le_bytes(slot_bytes.as_slice().try_into()?);
    if current != original {
        // An earlier load's stub is fine; anything else is somebody's and stays.
        let ours = inject::read(process, at(current), code.len()).is_ok_and(|found| found == code);
        ensure!(ours, "process {pid} exports {CERT_GET_PROPERTY} from {current:#x}, which is not ours to replace");
        return Ok(());
    }
    let stub = place(process, base, wow64, &code)?;
    // The RVA wraps in a 32-bit process, as its addresses do.
    let rva = (stub.ptr as usize as u32).wrapping_sub(base as u32);
    overwrite(process, at(slot), &rva.to_le_bytes())?;
    stub.leak();
    Ok(())
}

/// The base of `crypt32.dll` in the target, `None` before it loads. It must be the build of the system folder's
/// file, whose export table the stub is made from.
fn crypt32_base(process: &Handle, pid: u32, wow64: bool, disk: &pe::Header) -> Result<Option<usize>> {
    let filter = if wow64 { LIST_MODULES_32BIT } else { LIST_MODULES_64BIT };
    let Some(base) = inject::module_named(process, pid, filter, "crypt32.dll")? else {
        return Ok(None);
    };
    let loaded = pe::header_of(&inject::read(process, base, PAGE)?);
    ensure!(loaded.as_ref() == Some(disk), "process {pid} has a crypt32.dll other than the system folder's");
    Ok(Some(base))
}

/// `base + rva`; a 32-bit process's addresses wrap at 4 GiB.
fn address(base: usize, rva: u32, wow64: bool) -> usize {
    if wow64 { (base as u32).wrapping_add(rva) as usize } else { base + rva as usize }
}

/// The stub where an export table can name it: by a 32-bit RVA, so in an x64 process within 4 GiB above the
/// image, and anywhere in a 32-bit one.
fn place<'a>(process: &'a Handle, base: usize, wow64: bool, code: &[u8]) -> Result<Remote<'a>> {
    let stub = if wow64 { inject::alloc(process, ptr::null(), code.len()) } else { alloc_above(process, base, code.len()) };
    let stub = stub.context("no room for the crypt32 stub within reach of its export table")?;
    fill(&stub, code)?;
    Ok(stub)
}

fn alloc_above<'a>(process: &'a Handle, base: usize, len: usize) -> Option<Remote<'a>> {
    let end = base.checked_add(u32::MAX as usize)?;
    let mut cursor = base;
    while cursor < end {
        let mut region = MEMORY_BASIC_INFORMATION::default();
        // SAFETY: `region` outlives the call and the size passed is its own.
        if unsafe { VirtualQueryEx(process.0, cursor as *const c_void, &mut region, size_of_val(&region)) } == 0 {
            return None;
        }
        let next = region.BaseAddress as usize + region.RegionSize;
        let at = (region.BaseAddress as usize).max(cursor).next_multiple_of(GRANULARITY);
        let fits = region.State == MEM_FREE && at + len <= next.min(end);
        if fits && let Some(stub) = inject::alloc(process, at as *const c_void, len) {
            return Some(stub);
        }
        // A candidate lost to the target's own allocation leaves the rest of its region free.
        cursor = if fits { at + GRANULARITY } else { next };
    }
    None
}

/// Writes `code` into `stub` and makes it executable.
fn fill(stub: &Remote, code: &[u8]) -> Result<()> {
    let process = stub.process.0;
    unhook::write_memory(process, stub.ptr, code)?;
    let mut old = 0;
    // SAFETY: `stub` is a live allocation of at least `code.len()` bytes of the target's.
    if unsafe { VirtualProtectEx(process, stub.ptr, code.len(), PAGE_EXECUTE_READ, &mut old) } == 0 {
        return Err(process::guarded_os_error("cannot make the crypt32 stub executable"));
    }
    // SAFETY: as above.
    unsafe { FlushInstructionCache(process, stub.ptr, code.len()) };
    Ok(())
}
