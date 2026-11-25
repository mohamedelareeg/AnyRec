//! Recording performance telemetry: counters shared with the capture / write threads and a 1 Hz sampler
//! (system + app CPU, memory, capture rate, stalls). The samples are saved next to the video as `<name>.perf.json`.
use serde::Serialize;
use std::sync::{
    atomic::{AtomicBool, AtomicU64, Ordering},
    Arc, Mutex,
};
use std::time::{Duration, Instant};

#[derive(Default)]
pub struct Perf {
    pub grabbed: AtomicU64,    // unique frames captured
    pub written: AtomicU64,    // frames handed to the encoder (incl. repeats)
    pub grab_us: AtomicU64,    // time spent capturing
    pub write_us: AtomicU64,   // time the writer spent pushing frames into ffmpeg
    pub stalls: AtomicU64,     // times the encoder queue was full
    pub stall_us: AtomicU64,   // time lost waiting on the encoder
    pub repeats: AtomicU64,    // frames repeated to keep the clock (capture was too slow)
    pub samples: Mutex<Vec<Sample>>,
    pub backend: Mutex<String>,
    pub encoder: Mutex<String>,
    pub info: Mutex<serde_json::Value>,
}

#[derive(Serialize, Clone, Default, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Sample {
    pub t: f32,
    pub cpu: f32,        // whole-PC CPU %
    pub app_cpu: f32,    // AnyRec + FFmpeg, % of the whole PC
    pub mem: f32,        // whole-PC RAM %
    pub app_mem_mb: f32, // AnyRec + FFmpeg working set
    pub fps: f32,        // unique frames captured per second
    pub out_fps: f32,    // frames delivered to the encoder per second
    pub grab_ms: f32,    // average capture time per frame
    pub write_ms: f32,   // average write time per frame
    pub stall_ms: f32,   // time per second lost waiting for the encoder
    pub repeats: u32,    // repeated frames this second
}

#[cfg(windows)]
mod sys {
    use windows::Win32::{
        Foundation::{FILETIME, HANDLE},
        System::{
            ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS},
            SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX},
            Threading::{GetCurrentProcess, GetProcessTimes, GetSystemTimes},
        },
    };
    fn ft(f: FILETIME) -> u64 { ((f.dwHighDateTime as u64) << 32) | f.dwLowDateTime as u64 }
    /// (idle, busy+idle total) in 100 ns units.
    pub fn system_times() -> (u64, u64) {
        let (mut i, mut k, mut u) = (FILETIME::default(), FILETIME::default(), FILETIME::default());
        unsafe { let _ = GetSystemTimes(Some(&mut i), Some(&mut k), Some(&mut u)); }
        (ft(i), ft(k) + ft(u))
    }
    pub fn proc_times(h: HANDLE) -> u64 {
        let (mut c, mut e, mut k, mut u) = (FILETIME::default(), FILETIME::default(), FILETIME::default(), FILETIME::default());
        unsafe { if GetProcessTimes(h, &mut c, &mut e, &mut k, &mut u).is_ok() { ft(k) + ft(u) } else { 0 } }
    }
    pub fn me() -> HANDLE { unsafe { GetCurrentProcess() } }
    pub fn mem_percent() -> f32 {
        let mut m = MEMORYSTATUSEX { dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
        unsafe { if GlobalMemoryStatusEx(&mut m).is_ok() { m.dwMemoryLoad as f32 } else { 0.0 } }
    }
    pub fn working_set_mb(h: HANDLE) -> f32 {
        let mut c = PROCESS_MEMORY_COUNTERS { cb: std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32, ..Default::default() };
        unsafe { if GetProcessMemoryInfo(h, &mut c, c.cb).is_ok() { c.WorkingSetSize as f32 / 1_048_576.0 } else { 0.0 } }
    }
}

/// Start the sampler. `ff` is FFmpeg's process handle (raw), so its CPU and memory are counted as part of the recording cost.
pub fn spawn_sampler(perf: Arc<Perf>, stop: Arc<AtomicBool>, ff: Option<isize>) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || {
        #[cfg(windows)]
        {
            use windows::Win32::Foundation::HANDLE;
            let ffh = ff.map(|h| HANDLE(h as *mut std::ffi::c_void));
            let me = sys::me();
            let (mut pi, mut pt) = sys::system_times();
            let (mut pme, mut pff) = (sys::proc_times(me), ffh.map(sys::proc_times).unwrap_or(0));
            let mut last = (0u64, 0u64, 0u64, 0u64, 0u64, 0u64, 0u64);
            let t0 = Instant::now();
            while !stop.load(Ordering::Relaxed) {
                std::thread::sleep(Duration::from_millis(1000));
                let (i, t) = sys::system_times();
                let (dme, dff) = (sys::proc_times(me), ffh.map(sys::proc_times).unwrap_or(0));
                let dt = t.saturating_sub(pt).max(1) as f32;
                let cpu = (1.0 - i.saturating_sub(pi) as f32 / dt).clamp(0.0, 1.0) * 100.0;
                let app = ((dme.saturating_sub(pme) + dff.saturating_sub(pff)) as f32 / dt).clamp(0.0, 1.0) * 100.0;
                let cur = (
                    perf.grabbed.load(Ordering::Relaxed), perf.written.load(Ordering::Relaxed), perf.grab_us.load(Ordering::Relaxed), perf.write_us.load(Ordering::Relaxed),
                    perf.stall_us.load(Ordering::Relaxed), perf.repeats.load(Ordering::Relaxed), perf.stalls.load(Ordering::Relaxed),
                );
                let (dg, dw, dgu, dwu, dsu, drp) = (cur.0 - last.0, cur.1 - last.1, cur.2 - last.2, cur.3 - last.3, cur.4 - last.4, cur.5 - last.5);
                let s = Sample {
                    t: t0.elapsed().as_secs_f32(), cpu, app_cpu: app, mem: sys::mem_percent(),
                    app_mem_mb: sys::working_set_mb(me) + ffh.map(sys::working_set_mb).unwrap_or(0.0),
                    fps: dg as f32, out_fps: dw as f32,
                    grab_ms: if dg > 0 { dgu as f32 / dg as f32 / 1000.0 } else { 0.0 },
                    write_ms: if dw > 0 { dwu as f32 / dw as f32 / 1000.0 } else { 0.0 },
                    stall_ms: dsu as f32 / 1000.0, repeats: drp as u32,
                };
                perf.samples.lock().unwrap().push(s);
                last = cur; pi = i; pt = t; pme = dme; pff = dff;
            }
        }
        #[cfg(not(windows))]
        { let _ = (perf, stop, ff); }
    })
}

impl Perf {
    pub fn last(&self) -> Option<Sample> { self.samples.lock().unwrap().last().cloned() }
    pub fn to_json(&self, fps_target: u64, w: u32, h: u32, duration_s: f64) -> serde_json::Value {
        let s = self.samples.lock().unwrap().clone();
        let n = s.len().max(1) as f32;
        let avg = |f: &dyn Fn(&Sample) -> f32| s.iter().map(f).sum::<f32>() / n;
        serde_json::json!({
            "version": 1, "target": fps_target, "width": w, "height": h, "duration": duration_s,
            "backend": self.backend.lock().unwrap().clone(), "encoder": self.encoder.lock().unwrap().clone(),
            "summary": {
                "avgFps": avg(&|x| x.fps), "avgOutFps": avg(&|x| x.out_fps), "avgCpu": avg(&|x| x.cpu), "avgAppCpu": avg(&|x| x.app_cpu),
                "maxCpu": s.iter().map(|x| x.cpu).fold(0.0, f32::max), "avgMem": avg(&|x| x.mem), "appMemMb": s.iter().map(|x| x.app_mem_mb).fold(0.0, f32::max),
                "avgGrabMs": avg(&|x| x.grab_ms), "avgWriteMs": avg(&|x| x.write_ms),
                "repeats": self.repeats.load(Ordering::Relaxed), "stalls": self.stalls.load(Ordering::Relaxed), "stallMs": self.stall_us.load(Ordering::Relaxed) as f64 / 1000.0,
                "frames": self.written.load(Ordering::Relaxed),
            },
            "samples": s,
        })
    }
}
