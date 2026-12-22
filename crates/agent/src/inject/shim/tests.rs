use std::{
    io,
    mem::transmute,
    path::Path,
    process::{Child, Command, Stdio},
    thread::sleep,
    time::Duration,
};

use windows_sys::Win32::{
    Foundation::{CRYPT_E_NOT_FOUND, ERROR_MORE_DATA, WAIT_OBJECT_0},
    Security::Cryptography::{
        CERT_CONTEXT, CERT_SHA1_HASH_PROP_ID, CERT_SHA256_HASH_PROP_ID, CertCreateCertificateContext, CertGetCertificateContextProperty,
        CryptHashCertificate2, X509_ASN_ENCODING,
    },
    System::{
        Memory::{MEM_COMMIT, MEM_RESERVE, PAGE_READWRITE, VirtualAlloc, VirtualProtect},
        Threading::WaitForSingleObject,
    },
};

use super::*;
use crate::unhook::ThreadStart;

type Property = unsafe extern "system" fn(*const CERT_CONTEXT, u32, *mut c_void, *mut u32) -> i32;

/// x86 thread routine over a block of dwords (function, certificate, data, size, property, result): calls the
/// function stdcall and stores its answer.
#[rustfmt::skip]
const CALLER_X86: [u8; 26] = [
    0x56,                   // push esi
    0x8B, 0x74, 0x24, 0x08, // mov esi, [esp+8]: the block
    0xFF, 0x76, 0x0C,       // push [esi+12]: size
    0xFF, 0x76, 0x08,       // push [esi+8]: data
    0xFF, 0x76, 0x10,       // push [esi+16]: property
    0xFF, 0x76, 0x04,       // push [esi+4]: certificate
    0xFF, 0x16,             // call [esi]
    0x89, 0x46, 0x14,       // mov [esi+20], eax
    0x5E,                   // pop esi
    0xC2, 0x04, 0x00,       // ret 4
];

/// The probe certificate as a context. Never freed: tests only.
fn certificate() -> *const CERT_CONTEXT {
    // SAFETY: the buffer is static and the length passed; a null context is asserted.
    let context = unsafe { CertCreateCertificateContext(X509_ASN_ENCODING, probe::CERTIFICATE.as_ptr(), probe::CERTIFICATE.len() as u32) };
    assert!(!context.is_null());
    context
}

/// Never freed: tests only.
fn executable(code: &[u8]) -> *mut c_void {
    // SAFETY: one private page, written and then made executable before anything calls it.
    unsafe {
        let page = VirtualAlloc(ptr::null(), PAGE, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
        assert!(!page.is_null());
        ptr::copy_nonoverlapping(code.as_ptr(), page.cast(), code.len());
        let mut old = 0;
        assert_ne!(VirtualProtect(page, PAGE, PAGE_EXECUTE_READ, &mut old), 0);
        page
    }
}

/// `(answered, bytes, size, last error)` of one call; no `capacity` asks the size alone.
fn ask(function: Property, cert: *const CERT_CONTEXT, property: u32, capacity: Option<usize>) -> (bool, Vec<u8>, u32, Option<i32>) {
    let mut bytes = vec![0u8; capacity.unwrap_or(0)];
    let mut size = bytes.len() as u32;
    let data = if capacity.is_some() { bytes.as_mut_ptr().cast() } else { ptr::null_mut() };
    // SAFETY: `cert` is a live context and `data` holds `size` bytes or is null.
    let answered = unsafe { function(cert, property, data, &mut size) } != 0;
    (answered, bytes, size, io::Error::last_os_error().raw_os_error())
}

#[test]
fn the_probe_certificate_parses_and_windows_has_property_107() {
    assert!(!probe::missing().unwrap());
    assert!(!probe::lacks_sha256_property().unwrap());
}

/// What a stub's `original` is in the tests that follow which path a call took: it answers this.
const MARKED: u32 = 0x1234;
const MARKER_X64: [u8; 6] = [0xB8, 0x34, 0x12, 0x00, 0x00, 0xC3]; // mov eax, MARKED; ret
const MARKER_X86: [u8; 8] = [0xB8, 0x34, 0x12, 0x00, 0x00, 0xC2, 0x10, 0x00]; // mov eax, MARKED; ret 16

fn x64_stub(original: usize) -> Property {
    let code = stub::build(false, original, CryptHashCertificate2 as *const () as usize);
    // SAFETY: the code has `CertGetCertificateContextProperty`'s signature.
    unsafe { transmute::<*mut c_void, Property>(executable(&code)) }
}

#[test]
fn the_x64_stub_hashes_for_107_and_sends_other_calls_on() {
    let stub = x64_stub(CertGetCertificateContextProperty as *const () as usize);
    let cert = certificate();

    for (property, capacity) in [(CERT_SHA256_HASH_PROP_ID, 32), (CERT_SHA1_HASH_PROP_ID, 20)] {
        let ours = ask(stub, cert, property, Some(capacity));
        let native = ask(CertGetCertificateContextProperty, cert, property, Some(capacity));
        assert!(ours.0 && native.0);
        assert_eq!((ours.1, ours.2), (native.1, native.2), "property {property}");
    }
    let size = ask(stub, cert, CERT_SHA256_HASH_PROP_ID, None);
    assert!(size.0 && size.2 == 32);
    let short = ask(stub, cert, CERT_SHA256_HASH_PROP_ID, Some(4));
    assert!(!short.0 && short.2 == 32 && short.3 == Some(ERROR_MORE_DATA as i32));
    let absent = ask(stub, cert, 9999, None);
    assert!(!absent.0 && absent.3 == Some(CRYPT_E_NOT_FOUND));
}

#[test]
fn the_x64_stub_leaves_a_missing_certificate_or_size_to_the_original() {
    let delegating = x64_stub(executable(&MARKER_X64) as usize);
    let cert = certificate();
    let mut size = 0;
    // SAFETY: the original is the marker, which reads nothing.
    let call = |cert, property, size| unsafe { delegating(cert, property, ptr::null_mut(), size) } as u32;
    assert_eq!(call(cert, 9999, &mut size), MARKED);
    assert_eq!(call(ptr::null(), CERT_SHA256_HASH_PROP_ID, &mut size), MARKED);
    assert_eq!(call(cert, CERT_SHA256_HASH_PROP_ID, ptr::null_mut()), MARKED);
}

pub(in crate::inject) struct Sandbox(Child);

impl Drop for Sandbox {
    fn drop(&mut self) {
        self.0.kill().ok();
        self.0.wait().ok();
    }
}

/// A `cmd.exe` of that system folder, waited for until its loader has run.
pub(in crate::inject) fn sandbox(system: &str, wow64: bool) -> (Sandbox, Handle, u32) {
    let mut shell = Command::new(Path::new(system).join("cmd.exe"));
    shell.arg("/D").stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null());
    let child = Sandbox(shell.spawn().unwrap());
    let pid = child.0.id();
    let handle = inject::open(pid).unwrap();
    assert_eq!(process::wow64(&handle, pid).unwrap(), wow64);
    let filter = if wow64 { LIST_MODULES_32BIT } else { LIST_MODULES_64BIT };
    for _ in 0..200 {
        if inject::module_named(&handle, pid, filter, "kernel32.dll").is_ok_and(|found| found.is_some()) {
            return (child, handle, pid);
        }
        sleep(Duration::from_millis(25));
    }
    panic!("the loader of process {pid} never finished");
}

fn installs_once_and_leaves_a_foreign_export(system: &str, wow64: bool) {
    let (_sandbox, handle, pid) = sandbox(system, wow64);
    let path = inject::system_file(wow64, "crypt32.dll").unwrap();
    let disk = pe::header(&path).unwrap();
    let (slot, original) = pe::export_slot(&path, CERT_GET_PROPERTY).unwrap();

    install(&handle, pid, wow64).unwrap();
    let base = crypt32_base(&handle, pid, wow64, &disk).unwrap().unwrap();
    let slot = address(base, slot, wow64);
    let read_slot = || u32::from_le_bytes(inject::read(&handle, slot, 4).unwrap().try_into().unwrap());
    let ours = read_slot();
    assert_ne!(ours, original);

    install(&handle, pid, wow64).unwrap();
    assert_eq!(read_slot(), ours, "a second install keeps the first stub");

    let foreign = original.wrapping_add(0x10);
    overwrite(&handle, slot, &foreign.to_le_bytes()).unwrap();
    let err = install(&handle, pid, wow64).unwrap_err();
    assert!(err.to_string().contains("not ours"), "{err}");
    assert_eq!(read_slot(), foreign);

    let other = pe::Header { timestamp: disk.timestamp.wrapping_add(1), ..disk };
    let err = crypt32_base(&handle, pid, wow64, &other).unwrap_err();
    assert!(err.to_string().contains("other than the system folder's"), "{err}");
}

#[test]
fn an_x64_process_gets_the_stub_once() {
    installs_once_and_leaves_a_foreign_export(r"C:\Windows\System32", false);
}

#[test]
fn a_wow64_process_gets_the_stub_once() {
    installs_once_and_leaves_a_foreign_export(r"C:\Windows\SysWOW64", true);
}

enum Missing {
    Nothing,
    Certificate,
    Size,
}

/// `function(certificate, property, out, size)` run in the 32-bit process, a `missing` argument passed as NULL:
/// its answer and `out`.
fn call_x86(handle: &Handle, function: usize, property: u32, missing: Missing) -> (u32, Vec<u8>) {
    let words = |words: &[u32]| words.iter().flat_map(|word| word.to_le_bytes()).collect::<Vec<u8>>();
    let der = inject::write(handle, probe::CERTIFICATE).unwrap();
    let context = inject::write(handle, &words(&[0, der.ptr as u32, probe::CERTIFICATE.len() as u32])).unwrap();
    let out = inject::write(handle, &[0; 32]).unwrap();
    let size = inject::write(handle, &words(&[32])).unwrap();
    let (context_at, size_at) = match missing {
        Missing::Nothing => (context.ptr as u32, size.ptr as u32),
        Missing::Certificate => (0, size.ptr as u32),
        Missing::Size => (context.ptr as u32, 0),
    };
    let block = inject::write(handle, &words(&[function as u32, context_at, out.ptr as u32, size_at, property, 0])).unwrap();
    let routine = inject::alloc(handle, ptr::null(), CALLER_X86.len()).unwrap();
    fill(&routine, &CALLER_X86).unwrap();
    // SAFETY: the caller is a stdcall thread routine taking the block.
    let start = unsafe { transmute::<*mut c_void, ThreadStart>(routine.ptr) };
    let thread = unhook::create_thread(handle.0, start, block.ptr).unwrap();
    // SAFETY: a live thread handle.
    assert_eq!(unsafe { WaitForSingleObject(thread.0, 10_000) }, WAIT_OBJECT_0);
    let answer = u32::from_le_bytes(inject::read(handle, block.ptr as usize + 20, 4).unwrap().try_into().unwrap());
    (answer, inject::read(handle, out.ptr as usize, 32).unwrap())
}

#[test]
fn the_x86_stub_answers_in_a_wow64_process() {
    let (_sandbox, handle, pid) = sandbox(r"C:\Windows\SysWOW64", true);
    install(&handle, pid, true).unwrap();
    let path = inject::system_file(true, "crypt32.dll").unwrap();
    let base = crypt32_base(&handle, pid, true, &pe::header(&path).unwrap()).unwrap().unwrap();
    let (slot, _) = pe::export_slot(&path, CERT_GET_PROPERTY).unwrap();
    let installed = u32::from_le_bytes(inject::read(&handle, address(base, slot, true), 4).unwrap().try_into().unwrap());
    let hash = address(base, inject::export(&path, HASH_CERTIFICATE).unwrap(), true);

    // The installed stub, as the export now names it.
    let (answer, bytes) = call_x86(&handle, address(base, installed, true), CERT_SHA256_HASH_PROP_ID, Missing::Nothing);
    let native = ask(CertGetCertificateContextProperty, certificate(), CERT_SHA256_HASH_PROP_ID, Some(32));
    assert!(answer != 0 && bytes == native.1);

    // The same code over a marker as the original: the other calls go on to it, the stack intact.
    let marker = inject::alloc(&handle, ptr::null(), MARKER_X86.len()).unwrap();
    fill(&marker, &MARKER_X86).unwrap();
    let code = stub::build(true, marker.ptr as usize, hash);
    let delegating = inject::alloc(&handle, ptr::null(), code.len()).unwrap();
    fill(&delegating, &code).unwrap();
    for (property, missing) in [
        (9999, Missing::Nothing),
        (CERT_SHA1_HASH_PROP_ID, Missing::Nothing),
        (CERT_SHA256_HASH_PROP_ID, Missing::Certificate),
        (CERT_SHA256_HASH_PROP_ID, Missing::Size),
    ] {
        assert_eq!(call_x86(&handle, delegating.ptr as usize, property, missing).0, MARKED, "property {property}");
    }
}
