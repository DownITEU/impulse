//! An injected service may walk the import table of every module in the game. A packed game leaves other data there
//! once it unpacks: the walk faults inside the game and hangs it for good. A module that lists no table is skipped,
//! so a garbled one is unlisted in the module's header, in memory only, and stays so: the loader is done with it.

use windows_sys::Win32::System::ProcessStatus::LIST_MODULES_ALL;

use super::{self as inject, PAGE};
use crate::handle::Handle;

const DESCRIPTOR: usize = 20;
/// The RVA of the module's name in a descriptor; zero ends the table.
const NAME: usize = 12;
const LONGEST_NAME: usize = 64;

/// A failure leaves the table as it is: the load then goes as it would have without this.
pub(crate) fn hide_garbled(process: &Handle, pid: u32) {
    let modules = match inject::modules(process, pid, LIST_MODULES_ALL) {
        Ok(modules) => modules,
        Err(e) => return log::warn!("the import tables are not checked: {e:#}"),
    };
    for base in modules.into_iter().map(|module| module as usize) {
        let Some(entry) = garbled(process, base) else { continue };
        match inject::overwrite(process, entry, &[0; 8]) {
            Ok(()) => log::info!("process {pid}: the garbled import table of the module at {base:#x} is hidden"),
            Err(e) => log::warn!("process {pid}: the garbled import table of the module at {base:#x} stays: {e:#}"),
        }
    }
}

/// Where the header of the module at `base` lists its import table, when a name in it is not text.
fn garbled(process: &Handle, base: usize) -> Option<usize> {
    let (entry, table) = pe::import_directory_of(&inject::read(process, base, PAGE).ok()?)?;
    let mut descriptor = base + table as usize;
    loop {
        let name = inject::read(process, descriptor + NAME, 4).ok().and_then(|rva| Some(u32::from_le_bytes(rva.try_into().ok()?)));
        match name {
            Some(0) => return None,
            Some(name) if is_text(process, base + name as usize) => descriptor += DESCRIPTOR,
            _ => return Some(base + entry),
        }
    }
}

fn is_text(process: &Handle, at: usize) -> bool {
    // The next page may not be there.
    let len = LONGEST_NAME.min(PAGE - at % PAGE);
    let Ok(bytes) = inject::read(process, at, len) else { return false };
    let name = bytes.split(|byte| *byte == 0).next().unwrap_or_default();
    !name.is_empty() && name.iter().all(|byte| matches!(byte, b' '..=b'~'))
}

#[cfg(test)]
mod tests {
    use super::{super::shim::tests::sandbox, *};

    fn a_garbled_table_is_hidden_and_a_sound_one_stays(system: &str, wow64: bool) {
        let (_sandbox, process, pid) = sandbox(system, wow64);
        let base = inject::module_named(&process, pid, LIST_MODULES_ALL, "cmd.exe").unwrap().unwrap();
        let (entry, table) = pe::import_directory_of(&inject::read(&process, base, PAGE).unwrap()).unwrap();
        let listed = || inject::read(&process, base + entry, 8).unwrap();
        let sound = listed();

        hide_garbled(&process, pid);
        assert_eq!(listed(), sound);

        // The DOS header's third byte, no text, and an address with nothing mapped.
        for junk in [2u32, 0x7FFF_FFF0] {
            inject::overwrite(&process, base + table as usize + DESCRIPTOR + NAME, &junk.to_le_bytes()).unwrap();
            hide_garbled(&process, pid);
            assert_eq!(listed(), [0; 8], "{junk:#x}");
            inject::overwrite(&process, base + entry, &sound).unwrap();
        }
    }

    #[test]
    fn in_a_64_bit_process() {
        a_garbled_table_is_hidden_and_a_sound_one_stays(r"C:\Windows\System32", false);
    }

    #[test]
    fn in_a_32_bit_process() {
        a_garbled_table_is_hidden_and_a_sound_one_stays(r"C:\Windows\SysWOW64", true);
    }
}
