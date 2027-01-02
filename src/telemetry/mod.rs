use std::{collections::HashSet, ffi::c_void, path::PathBuf};

use serde::Serialize;

#[cfg(test)]
mod tests;

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "availability", content = "value", rename_all = "snake_case")]
pub enum Measurement<T> {
    Available(T),
    Unavailable,
}

#[derive(Clone, Debug, Serialize)]
pub struct HostSnapshot {
    pub sampled_at_unix_ms: u128,
    pub cpu_percent: Measurement<f32>,
    pub memory_used_bytes: Measurement<u64>,
    pub gpu_percent: Measurement<f32>,
    pub vram_used_bytes: Measurement<u64>,
    pub gpu_memory_utilization_percent: Measurement<u32>,
    pub vram_total_bytes: Measurement<u64>,
    pub vram_free_bytes: Measurement<u64>,
    pub gpu_temperature_celsius: Measurement<u32>,
    pub gpu_power_watts: Measurement<f32>,
    pub gpu_clock_sm_mhz: Measurement<u32>,
    pub gpu_clock_memory_mhz: Measurement<u32>,
    pub gpu_fan_speed_percent: Measurement<u32>,
    pub gpu_throttle_reasons: Measurement<u64>,
    pub gpu_process_memory_used_bytes: Measurement<u64>,
    pub gpu_compute_process_count: Measurement<u64>,
    pub disk_read_bytes_per_second: Measurement<u64>,
    pub disk_write_bytes_per_second: Measurement<u64>,
}

/// GPU metric names in log column order, appended after the scrape health
/// metrics in `metrics::SELECTED_METRICS`.
pub const GPU_METRICS: &[&str] = &[
    "gpu_utilization_percent",
    "gpu_memory_utilization_percent",
    "gpu_memory_used_bytes",
    "gpu_memory_total_bytes",
    "gpu_memory_free_bytes",
    "gpu_temperature_celsius",
    "gpu_power_watts",
    "gpu_clock_sm_mhz",
    "gpu_clock_memory_mhz",
    "gpu_fan_speed_percent",
    "gpu_throttle_reasons",
    "gpu_process_memory_used_bytes",
    "gpu_compute_process_count",
];

/// One sample from the first NVIDIA device. Every field is `None` until
/// NVML reports it, so unsupported measurements never read as zero.
#[derive(Clone, Debug, Default)]
pub struct GpuSample {
    pub utilization_percent: Option<f64>,
    pub memory_utilization_percent: Option<f64>,
    pub memory_used_bytes: Option<f64>,
    pub memory_total_bytes: Option<f64>,
    pub memory_free_bytes: Option<f64>,
    pub temperature_celsius: Option<f64>,
    pub power_watts: Option<f64>,
    pub clock_sm_mhz: Option<f64>,
    pub clock_memory_mhz: Option<f64>,
    pub fan_speed_percent: Option<f64>,
    pub throttle_reasons: Option<f64>,
    pub process_memory_used_bytes: Option<f64>,
    pub compute_process_count: Option<f64>,
}

impl GpuSample {
    /// Values in `GPU_METRICS` order.
    pub fn values(&self) -> Vec<Option<f64>> {
        vec![
            self.utilization_percent,
            self.memory_utilization_percent,
            self.memory_used_bytes,
            self.memory_total_bytes,
            self.memory_free_bytes,
            self.temperature_celsius,
            self.power_watts,
            self.clock_sm_mhz,
            self.clock_memory_mhz,
            self.fan_speed_percent,
            self.throttle_reasons,
            self.process_memory_used_bytes,
            self.compute_process_count,
        ]
    }
}

/// Sums the GPU memory of `tracked` processes. `None` when no tracked set
/// was supplied, so an unknown process memory says so instead of zero.
fn sum_tracked_process_memory(
    processes: &[(u32, u64)],
    tracked: Option<&HashSet<u32>>,
) -> Option<f64> {
    let tracked = tracked.filter(|pids| !pids.is_empty())?;
    let total = processes
        .iter()
        .filter(|(pid, _)| tracked.contains(pid))
        .fold(0u64, |total, (_, used)| total.saturating_add(*used));
    Some(total as f64)
}

/// Windows `nvml.dll` locations for a given system root and program
/// files directory. Kept separate from `library_candidates` so the
/// search logic is exercised by tests on non-Windows hosts too.
#[cfg(any(windows, test))]
fn windows_library_candidates(
    system_root: Option<&std::ffi::OsStr>,
    program_files: Option<&std::ffi::OsStr>,
) -> Vec<PathBuf> {
    let mut candidates = vec![PathBuf::from("nvml.dll")];
    if let Some(system_root) = system_root {
        let system32 = PathBuf::from(system_root).join("System32");
        candidates.push(system32.join("nvml.dll"));
        let repository = system32.join("DriverStore").join("FileRepository");
        if let Ok(entries) = std::fs::read_dir(&repository) {
            let mut driver_dlls: Vec<PathBuf> = entries
                .flatten()
                .map(|entry| entry.path().join("nvml.dll"))
                .filter(|path| path.exists())
                .collect();
            driver_dlls.sort();
            candidates.extend(driver_dlls);
        }
    }
    if let Some(program_files) = program_files {
        candidates.push(
            PathBuf::from(program_files)
                .join("NVIDIA Corporation")
                .join("NVSMI")
                .join("nvml.dll"),
        );
    }
    candidates
}

/// Library locations tried in order. Windows does not add `nvml.dll` to
/// `PATH`, so the standard System32 and driver-store locations from the
/// DCH packaging are searched explicitly.
#[cfg(windows)]
fn library_candidates() -> Vec<PathBuf> {
    windows_library_candidates(
        std::env::var_os("SystemRoot").as_deref(),
        std::env::var_os("ProgramFiles").as_deref(),
    )
}

#[cfg(unix)]
fn library_candidates() -> Vec<PathBuf> {
    vec![
        PathBuf::from("libnvidia-ml.so.1"),
        PathBuf::from("libnvidia-ml.so"),
    ]
}

#[cfg(not(any(windows, unix)))]
fn library_candidates() -> Vec<PathBuf> {
    Vec::new()
}

type NvmlReturn = u32;

/// Opaque NVML device handle. Raw pointers are not `Send`, but the
/// sampler moves between tasks with the collector while NVML calls
/// themselves are serialized there, so the handle travels with it.
#[derive(Clone, Copy)]
#[repr(transparent)]
struct DeviceHandle(*mut c_void);

unsafe impl Send for DeviceHandle {}
unsafe impl Sync for DeviceHandle {}

type InitFn = unsafe extern "C" fn() -> NvmlReturn;
type ShutdownFn = unsafe extern "C" fn() -> NvmlReturn;
type DeviceCountFn = unsafe extern "C" fn(*mut u32) -> NvmlReturn;
type DeviceHandleFn = unsafe extern "C" fn(u32, *mut DeviceHandle) -> NvmlReturn;
type UtilizationFn = unsafe extern "C" fn(DeviceHandle, *mut NvmlUtilization) -> NvmlReturn;
type MemoryInfoFn = unsafe extern "C" fn(DeviceHandle, *mut NvmlMemory) -> NvmlReturn;
type TemperatureFn = unsafe extern "C" fn(DeviceHandle, u32, *mut u32) -> NvmlReturn;
type PowerFn = unsafe extern "C" fn(DeviceHandle, *mut u32) -> NvmlReturn;
type ClockFn = unsafe extern "C" fn(DeviceHandle, u32, *mut u32) -> NvmlReturn;
type FanSpeedFn = unsafe extern "C" fn(DeviceHandle, *mut u32) -> NvmlReturn;
type ThrottleReasonsFn = unsafe extern "C" fn(DeviceHandle, *mut u64) -> NvmlReturn;
type ComputeProcessesFn =
    unsafe extern "C" fn(DeviceHandle, *mut u32, *mut NvmlProcessInfo) -> NvmlReturn;

const NVML_SUCCESS: NvmlReturn = 0;
const NVML_CLOCK_SM: u32 = 1;
const NVML_CLOCK_MEM: u32 = 2;
const NVML_TEMPERATURE_GPU: u32 = 0;
const MAX_COMPUTE_PROCESSES: usize = 1024;

#[repr(C)]
struct NvmlUtilization {
    gpu: u32,
    memory: u32,
}

#[repr(C)]
struct NvmlMemory {
    total: u64,
    free: u64,
    used: u64,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct NvmlProcessInfo {
    pid: u32,
    used_gpu_memory: u64,
}

#[derive(Clone, Copy)]
struct NvmlApi {
    shutdown: Option<ShutdownFn>,
    utilization: UtilizationFn,
    memory_info: MemoryInfoFn,
    temperature: TemperatureFn,
    power: PowerFn,
    clock: ClockFn,
    fan_speed: FanSpeedFn,
    throttle_reasons: ThrottleReasonsFn,
    compute_processes: ComputeProcessesFn,
}

struct ReadyGpu {
    // Kept so the function pointers in `api` stay valid.
    _library: libloading::Library,
    api: NvmlApi,
    device: DeviceHandle,
}

/// NVML sampler for the first NVIDIA device. The library is loaded at
/// runtime, so the app builds and runs on machines without a GPU or
/// driver; every reading is simply unavailable there.
pub struct GpuSampler {
    ready: Option<ReadyGpu>,
}

impl GpuSampler {
    pub fn new() -> Self {
        Self { ready: None }
    }

    /// Samples the first NVIDIA device. `tracked_pids` are the model
    /// process tree pids; when supplied, `process_memory_used_bytes`
    /// sums their GPU memory from NVML's compute-process list.
    pub fn sample(&mut self, tracked_pids: Option<&HashSet<u32>>) -> GpuSample {
        let mut sample = GpuSample::default();
        if !self.ensure_ready() {
            return sample;
        }
        let ready = self.ready.as_ref().expect("ready after ensure");
        let api = ready.api;
        let device = ready.device;
        // SAFETY: the library stays loaded in `ready` for every call, the
        // handle came from this API instance, and each out-pointer points
        // at a live local of the matching C layout.
        unsafe {
            let mut utilization = NvmlUtilization { gpu: 0, memory: 0 };
            if (api.utilization)(device, &mut utilization) == NVML_SUCCESS {
                sample.utilization_percent = Some(f64::from(utilization.gpu));
                sample.memory_utilization_percent = Some(f64::from(utilization.memory));
            }
            let mut memory = NvmlMemory {
                total: 0,
                free: 0,
                used: 0,
            };
            if (api.memory_info)(device, &mut memory) == NVML_SUCCESS {
                sample.memory_used_bytes = Some(memory.used as f64);
                sample.memory_total_bytes = Some(memory.total as f64);
                sample.memory_free_bytes = Some(memory.free as f64);
            }
            let mut temperature = 0u32;
            if (api.temperature)(device, NVML_TEMPERATURE_GPU, &mut temperature) == NVML_SUCCESS {
                sample.temperature_celsius = Some(f64::from(temperature));
            }
            let mut power_milliwatts = 0u32;
            if (api.power)(device, &mut power_milliwatts) == NVML_SUCCESS {
                sample.power_watts = Some(f64::from(power_milliwatts) / 1000.0);
            }
            let mut clock = 0u32;
            if (api.clock)(device, NVML_CLOCK_SM, &mut clock) == NVML_SUCCESS {
                sample.clock_sm_mhz = Some(f64::from(clock));
            }
            let mut clock = 0u32;
            if (api.clock)(device, NVML_CLOCK_MEM, &mut clock) == NVML_SUCCESS {
                sample.clock_memory_mhz = Some(f64::from(clock));
            }
            let mut fan_speed = 0u32;
            if (api.fan_speed)(device, &mut fan_speed) == NVML_SUCCESS {
                sample.fan_speed_percent = Some(f64::from(fan_speed));
            }
            let mut throttle_reasons = 0u64;
            if (api.throttle_reasons)(device, &mut throttle_reasons) == NVML_SUCCESS {
                sample.throttle_reasons = Some(throttle_reasons as f64);
            }
            if let Some(processes) = compute_processes(api, device) {
                sample.compute_process_count = Some(processes.len() as f64);
                sample.process_memory_used_bytes =
                    sum_tracked_process_memory(&processes, tracked_pids);
            }
        }
        sample
    }

    /// Loads NVML and grabs the first device. Failure leaves the sampler
    /// unready so the next sample retries; a driver installed or started
    /// after launch is picked up without a restart.
    fn ensure_ready(&mut self) -> bool {
        if self.ready.is_some() {
            return true;
        }
        for candidate in library_candidates() {
            if let Ok(ready) = load_first_device(&candidate) {
                self.ready = Some(ready);
                return true;
            }
        }
        false
    }
}

impl Default for GpuSampler {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for GpuSampler {
    fn drop(&mut self) {
        if let Some(ready) = &self.ready
            && let Some(shutdown) = ready.api.shutdown
        {
            // SAFETY: the library is still loaded; it drops after this.
            unsafe {
                shutdown();
            }
        }
    }
}

/// Reads the compute processes of one device. The count is queried with
/// a null buffer first, then capped at `MAX_COMPUTE_PROCESSES` entries.
unsafe fn compute_processes(api: NvmlApi, device: DeviceHandle) -> Option<Vec<(u32, u64)>> {
    let mut count = 0u32;
    // SAFETY: `count` points at a live local; the null buffer with a zero
    // count only asks how many entries the device currently has.
    let queried = unsafe { (api.compute_processes)(device, &mut count, std::ptr::null_mut()) };
    if queried != NVML_SUCCESS && count == 0 {
        return None;
    }
    let capacity = (count as usize).min(MAX_COMPUTE_PROCESSES);
    if capacity == 0 {
        return Some(Vec::new());
    }
    let mut buffer = vec![
        NvmlProcessInfo {
            pid: 0,
            used_gpu_memory: 0,
        };
        capacity
    ];
    let mut filled = capacity as u32;
    // SAFETY: the buffer holds `capacity` entries and `filled` starts at
    // that capacity, matching what the call may write.
    let result = unsafe { (api.compute_processes)(device, &mut filled, buffer.as_mut_ptr()) };
    if result != NVML_SUCCESS {
        return None;
    }
    let filled = (filled as usize).min(capacity);
    Some(
        buffer[..filled]
            .iter()
            .map(|info| (info.pid, info.used_gpu_memory))
            .collect(),
    )
}

/// First exported symbol among `names`, as a raw pointer of the same
/// width as a function pointer on every supported target.
fn resolve_symbol(library: &libloading::Library, names: &[&[u8]]) -> Result<*mut c_void, ()> {
    for name in names {
        // SAFETY: the requested type only carries the symbol address
        // back to a transmute into the matching function pointer type.
        if let Ok(symbol) = unsafe { library.get::<*mut c_void>(name) } {
            return Ok(*symbol);
        }
    }
    Err(())
}

fn load_first_device(path: &PathBuf) -> Result<ReadyGpu, ()> {
    // SAFETY: candidates come from system locations below, never from
    // preset or request data, so loading one cannot be steered by input.
    let library = unsafe { libloading::Library::new(path) }.map_err(|_| ())?;
    // Each symbol is copied out as a plain function pointer while
    // `library` lives on in the returned `ReadyGpu`, so the pointers
    // stay valid for as long as they can be called.
    let init: InitFn = unsafe {
        std::mem::transmute(resolve_symbol(
            &library,
            &[b"nvmlInit_v2\0", b"nvmlInit\0"],
        )?)
    };
    // SAFETY: just resolved from the loaded library.
    if unsafe { init() } != NVML_SUCCESS {
        return Err(());
    }
    let shutdown = resolve_symbol(&library, &[b"nvmlShutdown\0"])
        .ok()
        .map(|ptr| unsafe { std::mem::transmute::<*mut c_void, ShutdownFn>(ptr) });
    let fail = |shutdown: Option<ShutdownFn>| -> Result<ReadyGpu, ()> {
        if let Some(shutdown) = shutdown {
            // SAFETY: the library is still loaded at every call site.
            unsafe {
                shutdown();
            }
        }
        Err(())
    };
    let device_count_ptr = match resolve_symbol(
        &library,
        &[b"nvmlDeviceGetCount_v2\0", b"nvmlDeviceGetCount\0"],
    ) {
        Ok(ptr) => ptr,
        Err(()) => return fail(shutdown),
    };
    let device_count: DeviceCountFn = unsafe { std::mem::transmute(device_count_ptr) };
    let device_handle_ptr = match resolve_symbol(
        &library,
        &[
            b"nvmlDeviceGetHandleByIndex_v2\0",
            b"nvmlDeviceGetHandleByIndex\0",
        ],
    ) {
        Ok(ptr) => ptr,
        Err(()) => return fail(shutdown),
    };
    let device_handle: DeviceHandleFn = unsafe { std::mem::transmute(device_handle_ptr) };
    let mut count = 0u32;
    // SAFETY: `count` points at a live local.
    if unsafe { device_count(&mut count) } != NVML_SUCCESS || count == 0 {
        return fail(shutdown);
    }
    let mut device = DeviceHandle(std::ptr::null_mut());
    // SAFETY: `device` points at a live local the call fills on success.
    if unsafe { device_handle(0, &mut device) } != NVML_SUCCESS || device.0.is_null() {
        return fail(shutdown);
    }
    macro_rules! required {
        ($name:literal, $type:ty) => {{
            let ptr = match resolve_symbol(&library, &[$name]) {
                Ok(ptr) => ptr,
                Err(()) => return fail(shutdown),
            };
            unsafe { std::mem::transmute::<*mut c_void, $type>(ptr) }
        }};
    }
    let api = NvmlApi {
        shutdown,
        utilization: required!(b"nvmlDeviceGetUtilizationRates\0", UtilizationFn),
        memory_info: required!(b"nvmlDeviceGetMemoryInfo\0", MemoryInfoFn),
        temperature: required!(b"nvmlDeviceGetTemperature\0", TemperatureFn),
        power: required!(b"nvmlDeviceGetPowerUsage\0", PowerFn),
        clock: required!(b"nvmlDeviceGetClockInfo\0", ClockFn),
        fan_speed: required!(b"nvmlDeviceGetFanSpeed\0", FanSpeedFn),
        throttle_reasons: required!(
            b"nvmlDeviceGetCurrentClocksThrottleReasons\0",
            ThrottleReasonsFn
        ),
        compute_processes: required!(
            b"nvmlDeviceGetComputeRunningProcesses\0",
            ComputeProcessesFn
        ),
    };
    Ok(ReadyGpu {
        _library: library,
        api,
        device,
    })
}
