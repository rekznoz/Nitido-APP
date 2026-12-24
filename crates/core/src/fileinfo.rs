//! Version resources and Authenticode signatures of executables. Never touches the network.
use std::ffi::c_void;
use std::fs::File;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::io::AsRawHandle;
use std::path::Path;

use serde::Serialize;
use windows_sys::core::GUID;
use windows_sys::Win32::Security::Cryptography::Catalog::{
    CryptCATAdminAcquireContext2, CryptCATAdminCalcHashFromFileHandle2,
    CryptCATAdminEnumCatalogFromHash, CryptCATAdminReleaseCatalogContext,
    CryptCATAdminReleaseContext, CryptCATCatalogInfoFromContext, CATALOG_INFO,
};
use windows_sys::Win32::Security::Cryptography::{
    CertGetNameStringW, CERT_NAME_SIMPLE_DISPLAY_TYPE,
};
use windows_sys::Win32::Security::WinTrust::{
    WTHelperGetProvSignerFromChain, WTHelperProvDataFromStateData, WinVerifyTrust,
    WINTRUST_CATALOG_INFO, WINTRUST_DATA, WINTRUST_FILE_INFO, WTD_CACHE_ONLY_URL_RETRIEVAL,
    WTD_CHOICE_CATALOG, WTD_CHOICE_FILE, WTD_REVOKE_NONE, WTD_STATEACTION_CLOSE,
    WTD_STATEACTION_VERIFY, WTD_UI_NONE,
};
use windows_sys::Win32::Storage::FileSystem::{
    GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW,
};

#[derive(Debug, Clone, Default, Serialize)]
pub struct Version {
    pub company: Option<String>,
    pub description: Option<String>,
    pub version: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Signature {
    /// "valid", "unsigned", "invalid" (signature present but not trusted) or "unknown".
    pub status: &'static str,
    pub signer: Option<String>,
    /// The signature lives in a Windows catalog rather than inside the file.
    pub catalog: bool,
}

fn wide(text: impl AsRef<std::ffi::OsStr>) -> Vec<u16> {
    text.as_ref().encode_wide().chain([0]).collect()
}

pub fn version(path: &Path) -> Version {
    let name = wide(path);
    let mut ignored = 0;
    // SAFETY: NUL-terminated path and valid output pointer.
    let size = unsafe { GetFileVersionInfoSizeW(name.as_ptr(), &mut ignored) };
    if size == 0 {
        return Version::default();
    }
    let mut block = vec![0u8; size as usize];
    // SAFETY: the buffer has the size just reported.
    if unsafe { GetFileVersionInfoW(name.as_ptr(), 0, size, block.as_mut_ptr().cast()) } == 0 {
        return Version::default();
    }

    let query = |key: &str| -> Option<(*const u16, usize)> {
        let mut value: *mut c_void = std::ptr::null_mut();
        let mut length = 0u32;
        // SAFETY: `block` holds a version resource; outputs point into it.
        let found = unsafe {
            VerQueryValueW(
                block.as_ptr().cast(),
                wide(key).as_ptr(),
                &mut value,
                &mut length,
            )
        };
        (found != 0 && length > 0).then_some((value.cast_const().cast::<u16>(), length as usize))
    };

    // The first translation listed, or US English with Unicode as a fallback.
    let language = query(r"\VarFileInfo\Translation")
        .filter(|(_, bytes)| *bytes >= 4)
        // SAFETY: a translation entry is two consecutive u16 values.
        .map(|(data, _)| unsafe { format!("{:04x}{:04x}", *data, *data.add(1)) })
        .unwrap_or_else(|| "040904b0".into());
    let text = |field: &str| {
        let (data, length) = query(&format!(r"\StringFileInfo\{language}\{field}"))?;
        // SAFETY: the resource reports `length` characters at `data`.
        let characters = unsafe { std::slice::from_raw_parts(data, length) };
        let value = String::from_utf16_lossy(characters)
            // Some resources declare a length that runs past the end of the string.
            .split('\0')
            .next()
            .unwrap_or("")
            .trim()
            .to_string();
        (!value.is_empty()).then_some(value)
    };
    Version {
        company: text("CompanyName"),
        description: text("FileDescription"),
        version: text("ProductVersion"),
    }
}

/// WINTRUST_ACTION_GENERIC_VERIFY_V2
const VERIFY: GUID = GUID::from_u128(0x00aac56b_cd44_11d0_8cc2_00c04fc295ee);
/// DRIVER_ACTION_VERIFY, the catalog subsystem used for system files.
const CATALOG_SUBSYSTEM: GUID = GUID::from_u128(0xf750e6c3_38ee_11d1_85e5_00c04fc295ee);
const NO_SIGNATURE: i32 = 0x800B_0100_u32 as i32;

fn signer_name(data: &WINTRUST_DATA) -> Option<String> {
    // SAFETY: the state data belongs to a verification that has not been closed yet.
    let provider = unsafe { WTHelperProvDataFromStateData(data.hWVTStateData) };
    if provider.is_null() {
        return None;
    }
    // SAFETY: valid provider data; index 0 is the primary signer.
    let signer = unsafe { WTHelperGetProvSignerFromChain(provider, 0, 0, 0) };
    // SAFETY: the signer and its chain are owned by the state data.
    let certificate = unsafe {
        if signer.is_null() || (*signer).csCertChain == 0 || (*signer).pasCertChain.is_null() {
            return None;
        }
        (*(*signer).pasCertChain).pCert
    };
    let mut buffer = [0u16; 256];
    // SAFETY: the buffer length passed matches the array.
    let length = unsafe {
        CertGetNameStringW(
            certificate,
            CERT_NAME_SIMPLE_DISPLAY_TYPE,
            0,
            std::ptr::null(),
            buffer.as_mut_ptr(),
            buffer.len() as u32,
        )
    };
    (length > 1).then(|| String::from_utf16_lossy(&buffer[..length as usize - 1]))
}

/// Runs one verification and returns its result and signer. `fill` chooses what is verified.
fn verify(fill: impl FnOnce(&mut WINTRUST_DATA)) -> (i32, Option<String>) {
    // SAFETY: plain data structure; unused members stay zero.
    let mut data: WINTRUST_DATA = unsafe { std::mem::zeroed() };
    data.cbStruct = std::mem::size_of::<WINTRUST_DATA>() as u32;
    data.dwUIChoice = WTD_UI_NONE;
    // No revocation lookups and no downloads: verification stays on this computer.
    data.fdwRevocationChecks = WTD_REVOKE_NONE;
    data.dwProvFlags = WTD_CACHE_ONLY_URL_RETRIEVAL;
    data.dwStateAction = WTD_STATEACTION_VERIFY;
    fill(&mut data);

    let mut action = VERIFY;
    let window = -1isize as *mut c_void; // INVALID_HANDLE_VALUE: never show UI
                                         // SAFETY: the structure and everything it points to outlive both calls.
    let status =
        unsafe { WinVerifyTrust(window, &mut action, std::ptr::from_mut(&mut data).cast()) };
    let signer = signer_name(&data);
    data.dwStateAction = WTD_STATEACTION_CLOSE;
    // SAFETY: releases the state of the verification above.
    unsafe { WinVerifyTrust(window, &mut action, std::ptr::from_mut(&mut data).cast()) };
    (status, signer)
}

fn catalog_signature(path: &Path) -> Option<Signature> {
    let file = File::open(path).ok()?;
    let handle = file.as_raw_handle();
    let algorithm = wide("SHA256");

    let mut admin = 0isize;
    // SAFETY: valid output pointer and NUL-terminated algorithm name.
    if unsafe {
        CryptCATAdminAcquireContext2(
            &mut admin,
            &CATALOG_SUBSYSTEM,
            algorithm.as_ptr(),
            std::ptr::null(),
            0,
        )
    } == 0
    {
        return None;
    }

    let result = (|| {
        let mut length = 0u32;
        // SAFETY: a null buffer asks for the hash length.
        unsafe {
            CryptCATAdminCalcHashFromFileHandle2(
                admin,
                handle,
                &mut length,
                std::ptr::null_mut(),
                0,
            )
        };
        let mut hash = vec![0u8; length as usize];
        // SAFETY: the buffer has the requested length.
        if length == 0
            || unsafe {
                CryptCATAdminCalcHashFromFileHandle2(
                    admin,
                    handle,
                    &mut length,
                    hash.as_mut_ptr(),
                    0,
                )
            } == 0
        {
            return None;
        }
        // SAFETY: valid admin context and hash.
        let catalog = unsafe {
            CryptCATAdminEnumCatalogFromHash(admin, hash.as_ptr(), length, 0, std::ptr::null_mut())
        };
        if catalog == 0 {
            return None;
        }
        // SAFETY: plain data with its size set.
        let mut info: CATALOG_INFO = unsafe { std::mem::zeroed() };
        info.cbStruct = std::mem::size_of::<CATALOG_INFO>() as u32;
        // SAFETY: valid catalog context.
        let have_info = unsafe { CryptCATCatalogInfoFromContext(catalog, &mut info, 0) } != 0;

        let signature = have_info.then(|| {
            let tag = wide(hash.iter().map(|b| format!("{b:02X}")).collect::<String>());
            let member = wide(path);
            // SAFETY: plain data structure.
            let mut target: WINTRUST_CATALOG_INFO = unsafe { std::mem::zeroed() };
            target.cbStruct = std::mem::size_of::<WINTRUST_CATALOG_INFO>() as u32;
            target.pcwszCatalogFilePath = info.wszCatalogFile.as_ptr();
            target.pcwszMemberFilePath = member.as_ptr();
            target.pcwszMemberTag = tag.as_ptr();
            target.hMemberFile = handle;
            target.pbCalculatedFileHash = hash.as_mut_ptr();
            target.cbCalculatedFileHash = length;
            target.hCatAdmin = admin;
            let (status, signer) = verify(|data| {
                data.dwUnionChoice = WTD_CHOICE_CATALOG;
                data.Anonymous.pCatalog = &mut target;
            });
            Signature {
                status: if status == 0 { "valid" } else { "invalid" },
                signer,
                catalog: true,
            }
        });
        // SAFETY: releases the catalog context obtained above.
        unsafe { CryptCATAdminReleaseCatalogContext(admin, catalog, 0) };
        signature
    })();

    // SAFETY: releases the admin context obtained above.
    unsafe { CryptCATAdminReleaseContext(admin, 0) };
    result
}

pub fn signature(path: &Path) -> Signature {
    if !path.is_file() {
        return Signature {
            status: "unknown",
            signer: None,
            catalog: false,
        };
    }
    let name = wide(path);
    // SAFETY: plain data structure.
    let mut file: WINTRUST_FILE_INFO = unsafe { std::mem::zeroed() };
    file.cbStruct = std::mem::size_of::<WINTRUST_FILE_INFO>() as u32;
    file.pcwszFilePath = name.as_ptr();
    let (status, signer) = verify(|data| {
        data.dwUnionChoice = WTD_CHOICE_FILE;
        data.Anonymous.pFile = &mut file;
    });
    match status {
        0 => Signature {
            status: "valid",
            signer,
            catalog: false,
        },
        NO_SIGNATURE => catalog_signature(path).unwrap_or(Signature {
            status: "unsigned",
            signer: None,
            catalog: false,
        }),
        _ => Signature {
            status: "invalid",
            signer,
            catalog: false,
        },
    }
}
