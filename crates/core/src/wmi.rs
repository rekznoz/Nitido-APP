//! Read-only WMI queries. Every value comes back as text; lists are joined with "; ".
use std::collections::HashMap;

use windows::core::{w, BSTR, HSTRING, PCWSTR};
use windows::Win32::System::Com::{
    CoCreateInstance, CoSetProxyBlanket, CoTaskMemFree, CLSCTX_INPROC_SERVER, EOAC_NONE,
    RPC_C_AUTHN_LEVEL_CALL, RPC_C_IMP_LEVEL_IMPERSONATE,
};
use windows::Win32::System::Variant::{VariantClear, VariantToStringAlloc, VARIANT};
use windows::Win32::System::Wmi::{
    IWbemClassObject, IWbemLocator, WbemLocator, WBEM_FLAG_FORWARD_ONLY,
    WBEM_FLAG_RETURN_IMMEDIATELY, WBEM_INFINITE,
};

use crate::com::Com;

pub type Row = HashMap<&'static str, String>;

fn value(object: &IWbemClassObject, name: &str) -> String {
    let mut variant = VARIANT::default();
    // SAFETY: the variant is initialized, filled by Get and cleared below; the string allocated by
    // the conversion is freed once.
    unsafe {
        if object
            .Get(&HSTRING::from(name), 0, &mut variant, None, None)
            .is_err()
        {
            return String::new();
        }
        let text = match VariantToStringAlloc(&variant) {
            Ok(pointer) => {
                let text = pointer.to_string().unwrap_or_default();
                CoTaskMemFree(Some(pointer.0.cast()));
                text
            }
            Err(_) => String::new(),
        };
        let _ = VariantClear(&mut variant);
        text
    }
}

pub fn query(
    namespace: &str,
    wql: &str,
    fields: &[&'static str],
) -> windows::core::Result<Vec<Row>> {
    let _com = Com::start();
    // SAFETY: COM is initialized for this thread; all arguments are valid for each call.
    unsafe {
        let locator: IWbemLocator = CoCreateInstance(&WbemLocator, None, CLSCTX_INPROC_SERVER)?;
        let empty = BSTR::new();
        let services = locator.ConnectServer(
            &BSTR::from(namespace),
            &empty,
            &empty,
            &empty,
            0,
            &empty,
            None,
        )?;
        // 10 and 0: NTLM/Kerberos negotiation with no extra authorization service.
        CoSetProxyBlanket(
            &services,
            10,
            0,
            PCWSTR::null(),
            RPC_C_AUTHN_LEVEL_CALL,
            RPC_C_IMP_LEVEL_IMPERSONATE,
            None,
            EOAC_NONE,
        )?;
        let results = services.ExecQuery(
            &BSTR::from_wide(w!("WQL").as_wide()),
            &BSTR::from(wql),
            WBEM_FLAG_FORWARD_ONLY | WBEM_FLAG_RETURN_IMMEDIATELY,
            None,
        )?;
        let mut rows = Vec::new();
        loop {
            let mut objects = [None];
            let mut count = 0;
            results.Next(WBEM_INFINITE, &mut objects, &mut count).ok()?;
            let Some(object) = objects[0].take().filter(|_| count == 1) else {
                return Ok(rows);
            };
            rows.push(fields.iter().map(|f| (*f, value(&object, f))).collect());
        }
    }
}
