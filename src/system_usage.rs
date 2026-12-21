//! Optional system load indicators, sampled through Windows' built-in counters.
use std::{
    mem::size_of,
    ptr::null,
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::FILETIME,
    System::{
        Performance::{
            PdhAddEnglishCounterW, PdhCloseQuery, PdhCollectQueryData,
            PdhGetFormattedCounterArrayW, PdhOpenQueryW, PDH_FMT_COUNTERVALUE_ITEM_W,
            PDH_FMT_DOUBLE, PDH_MORE_DATA,
        },
        SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX},
        Threading::GetSystemTimes,
    },
};

const INTERVAL: Duration = Duration::from_secs(2);

#[derive(Default)]
pub struct Sampler {
    last_sample: Option<Instant>,
    previous_cpu: Option<(u64, u64)>,
    gpu: Option<GpuCounter>,
    values: [Option<u8>; 3],
}

impl Sampler {
    pub fn sample(&mut self, now: Instant) -> [Option<u8>; 3] {
        if self
            .last_sample
            .is_none_or(|last| now.duration_since(last) >= INTERVAL)
        {
            let cpu = cpu_times().and_then(|(total, idle)| {
                let previous = self.previous_cpu.replace((total, idle))?;
                let total = total.checked_sub(previous.0)?;
                let idle = idle.checked_sub(previous.1)?;
                (total > 0).then(|| {
                    ((total.saturating_sub(idle) as f64 / total as f64) * 100.0).round() as u8
                })
            });
            let gpu = self.gpu.as_ref().and_then(GpuCounter::sample);
            // Reopen to refresh Windows' list of per-process GPU engines.
            self.gpu = GpuCounter::open();
            self.values = [cpu, gpu, memory()];
            self.last_sample = Some(now);
        }
        self.values
    }
}

fn cpu_times() -> Option<(u64, u64)> {
    let mut idle = FILETIME {
        dwLowDateTime: 0,
        dwHighDateTime: 0,
    };
    let mut kernel = idle;
    let mut user = idle;
    let ticks = |t: FILETIME| (u64::from(t.dwHighDateTime) << 32) | u64::from(t.dwLowDateTime);
    (unsafe { GetSystemTimes(&mut idle, &mut kernel, &mut user) } != 0)
        .then(|| (ticks(kernel) + ticks(user), ticks(idle)))
}

fn memory() -> Option<u8> {
    let mut status: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
    status.dwLength = size_of::<MEMORYSTATUSEX>() as u32;
    (unsafe { GlobalMemoryStatusEx(&mut status) } != 0).then(|| status.dwMemoryLoad.min(100) as u8)
}

struct GpuCounter {
    query: isize,
    counter: isize,
}

impl GpuCounter {
    fn open() -> Option<Self> {
        let mut value = Self {
            query: 0,
            counter: 0,
        };
        let path = windows_sys::w!("\\GPU Engine(*)\\Utilization Percentage");
        unsafe {
            if PdhOpenQueryW(null(), 0, &mut value.query) != 0
                || PdhAddEnglishCounterW(value.query, path, 0, &mut value.counter) != 0
                || PdhCollectQueryData(value.query) != 0
            {
                return None;
            }
        }
        Some(value)
    }

    fn sample(&self) -> Option<u8> {
        let mut bytes = 0;
        let mut entries = 0;
        unsafe {
            if PdhCollectQueryData(self.query) != 0
                || PdhGetFormattedCounterArrayW(
                    self.counter,
                    PDH_FMT_DOUBLE,
                    &mut bytes,
                    &mut entries,
                    std::ptr::null_mut(),
                ) != PDH_MORE_DATA
                || bytes > 4 * 1024 * 1024
            {
                return None;
            }
            let mut storage = vec![0u64; (bytes as usize).div_ceil(size_of::<u64>())];
            let items = storage.as_mut_ptr().cast::<PDH_FMT_COUNTERVALUE_ITEM_W>();
            if PdhGetFormattedCounterArrayW(
                self.counter,
                PDH_FMT_DOUBLE,
                &mut bytes,
                &mut entries,
                items,
            ) != 0
                || entries as usize > bytes as usize / size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>()
            {
                return None;
            }
            // Group processes using the same physical GPU engine. Independent
            // engines can be busy simultaneously, so use the busiest engine.
            let mut engines = std::collections::BTreeMap::<String, f64>::new();
            let start = storage.as_ptr() as usize;
            let end = start.checked_add(storage.len() * size_of::<u64>())?;
            for item in std::slice::from_raw_parts(items, entries as usize) {
                let value = item.FmtValue.Anonymous.doubleValue;
                let address = item.szName as usize;
                if !matches!(item.FmtValue.CStatus, 0 | 1)
                    || !value.is_finite()
                    || value < 0.0
                    || !(start..end).contains(&address)
                    || !address.is_multiple_of(size_of::<u16>())
                {
                    continue;
                }
                let units = std::slice::from_raw_parts(item.szName, (end - address) / 2);
                let Some(nul) = units.iter().position(|&unit| unit == 0) else {
                    continue;
                };
                let name = String::from_utf16_lossy(&units[..nul]);
                if let Some((_, engine)) = name.split_once("_luid_") {
                    *engines.entry(engine.to_owned()).or_default() += value;
                }
            }
            engines
                .into_values()
                .reduce(f64::max)
                .map(|value| value.round().clamp(0.0, 100.0) as u8)
        }
    }
}

impl Drop for GpuCounter {
    fn drop(&mut self) {
        if self.query != 0 {
            unsafe { PdhCloseQuery(self.query) };
        }
    }
}
