//! Performance counters (PDH). English counter paths work on every display language.
use windows_sys::Win32::System::Performance::{
    PdhAddEnglishCounterW, PdhCloseQuery, PdhCollectQueryData, PdhGetFormattedCounterArrayW,
    PdhOpenQueryW, PDH_FMT_COUNTERVALUE_ITEM_W, PDH_FMT_DOUBLE, PDH_HCOUNTER, PDH_HQUERY,
    PDH_MORE_DATA,
};

pub struct Query(PDH_HQUERY);

// SAFETY: a PDH query handle may be used from any thread; access is exclusive through `&mut self`.
unsafe impl Send for Query {}

/// A counter of a query; `None` when this computer does not offer it.
#[derive(Clone, Copy)]
pub struct Counter(Option<PDH_HCOUNTER>);

// SAFETY: the handle is only used together with its owning query.
unsafe impl Send for Counter {}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

impl Query {
    pub fn new() -> Option<Self> {
        let mut handle: PDH_HQUERY = std::ptr::null_mut();
        // SAFETY: valid output pointer; a null data source means live data.
        (unsafe { PdhOpenQueryW(std::ptr::null(), 0, &mut handle) } == 0).then_some(Self(handle))
    }

    pub fn add(&mut self, path: &str) -> Counter {
        let mut counter: PDH_HCOUNTER = std::ptr::null_mut();
        // SAFETY: open query, NUL-terminated path, valid output pointer.
        let status = unsafe { PdhAddEnglishCounterW(self.0, wide(path).as_ptr(), 0, &mut counter) };
        Counter((status == 0).then_some(counter))
    }

    /// Takes a sample. Rates need two samples, so the first reading of those is empty.
    pub fn collect(&mut self) {
        // SAFETY: open query. A failure leaves the counters without data, which readers handle.
        unsafe { PdhCollectQueryData(self.0) };
    }

    /// Current `(instance, value)` pairs of a counter.
    pub fn values(&self, counter: Counter) -> Vec<(String, f64)> {
        let Some(handle) = counter.0 else {
            return Vec::new();
        };
        let (mut bytes, mut count) = (0u32, 0u32);
        // SAFETY: a null buffer asks for the required size.
        let status = unsafe {
            PdhGetFormattedCounterArrayW(
                handle,
                PDH_FMT_DOUBLE,
                &mut bytes,
                &mut count,
                std::ptr::null_mut(),
            )
        };
        if status != PDH_MORE_DATA || bytes == 0 {
            return Vec::new();
        }
        // u64 storage keeps the items correctly aligned.
        let mut buffer = vec![0u64; (bytes as usize).div_ceil(8)];
        let items = buffer.as_mut_ptr().cast::<PDH_FMT_COUNTERVALUE_ITEM_W>();
        // SAFETY: the buffer has at least the size PDH asked for.
        let status = unsafe {
            PdhGetFormattedCounterArrayW(handle, PDH_FMT_DOUBLE, &mut bytes, &mut count, items)
        };
        if status != 0 {
            return Vec::new();
        }
        (0..count as usize)
            .filter_map(|index| {
                // SAFETY: PDH wrote `count` items; names point into the same buffer.
                let item = unsafe { &*items.add(index) };
                // 0 and 1 are PDH's "valid data" and "new data" statuses.
                if item.FmtValue.CStatus > 1 {
                    return None;
                }
                // SAFETY: the requested format was double.
                let value = unsafe { item.FmtValue.Anonymous.doubleValue };
                let mut length = 0;
                // SAFETY: the name is NUL-terminated.
                while unsafe { *item.szName.add(length) } != 0 {
                    length += 1;
                }
                // SAFETY: `length` characters precede the terminator.
                let name = unsafe { std::slice::from_raw_parts(item.szName, length) };
                Some((String::from_utf16_lossy(name), value))
            })
            .collect()
    }

    pub fn value(&self, counter: Counter) -> Option<f64> {
        self.values(counter).first().map(|(_, v)| *v)
    }
}

impl Drop for Query {
    fn drop(&mut self) {
        // SAFETY: the query was opened by `new` and is closed once.
        unsafe { PdhCloseQuery(self.0) };
    }
}
