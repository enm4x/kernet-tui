use crate::tui::logger::UiLogs;

const ITERATIONS: usize = 200_000;

#[repr(C)]
pub struct RingBuffer {
    pub buf: Vec<u64>,
    capacity: usize,
    index: usize,
    filled: bool,
}

#[repr(C)]
pub struct WorkingLoopData {
    pub running: std::sync::atomic::AtomicBool,
    pub rx_packets: std::sync::atomic::AtomicU64,
    pub tx_packets: std::sync::atomic::AtomicU64,
    pub last_publish_cycles: std::sync::atomic::AtomicU64,
    pub loss: std::sync::atomic::AtomicU32,
    pub rtt: std::sync::atomic::AtomicU32,

    pub tsc_hz: std::sync::atomic::AtomicU64,
    pub outgoing_cycles_stats: [u64; ITERATIONS],
    pub incoming_cycles_stats: [u64; ITERATIONS],
    pub incoming_ka_cycles_stats: [u64; ITERATIONS],
    pub incoming_v4_cycles_stats: [u64; ITERATIONS],
    pub loop_cycles_stats: [u64; ITERATIONS],
    
    // optional request/seq for on-demand mode
    pub request_snapshot: std::sync::atomic::AtomicBool,
}

pub fn print_analysis(data: &WorkingLoopData, logger: &mut UiLogs)
{
    logger.push(format!("print_analysis"));

    let time_from_hz = f64::from_bits(data.tsc_hz.load(std::sync::atomic::Ordering::Acquire));

    print_cpu_cycle_sample_analysis(&data.loop_cycles_stats, time_from_hz, "Loop cycles data", logger);
    print_cpu_cycle_sample_analysis(&data.outgoing_cycles_stats, time_from_hz, "Outgoing packets cycles data", logger);
    print_cpu_cycle_sample_analysis(&data.incoming_cycles_stats, time_from_hz, "Incoming packets cycles data", logger);
    print_cpu_cycle_sample_analysis(&data.incoming_v4_cycles_stats, time_from_hz, "Incoming keepalive packets cycles data", logger);
    print_cpu_cycle_sample_analysis(&data.incoming_ka_cycles_stats, time_from_hz, "Incoming ipv4 packets cycles data", logger);

}

pub fn print_cpu_cycle_sample_analysis(samples: &[u64; ITERATIONS], tsc_hz: f64, title: &str, logger: &mut UiLogs)
{
    if samples.is_empty(){
        logger.push(format!("no data for analysis"));

        return
    }

    let total: u64 = samples.iter().copied().sum();
    let avg = total as f64 / samples.len() as f64;
    let (ns, us, ms) = cycles_to_time(avg.round() as u64, tsc_hz);
    let (ns_max, us_max, ms_max) = cycles_to_time(samples.iter().copied().max().unwrap(), tsc_hz);
    
    logger.push(format!("[Samples {title}] Iterations: {}, avg cycles: {:.2}, min: {}, max: {}", samples.len(), avg, samples.iter().min().unwrap(), samples.iter().max().unwrap()));
    logger.push(format!("Average {title} execution time took {} cycles → {:.2} ns | {:.4} µs | {:.6} ms", avg, ns, us, ms ));
    logger.push(format!("Max {title} execution time took {} cycles → {:.2} ns | {:.4} µs | {:.6} ms", samples.iter().max().unwrap().clone(), ns_max, us_max, ms_max));
}

/// Convert cycles to (ns, µs, ms) using a known TSC frequency
fn cycles_to_time(cycles: u64, tsc_hz: f64) -> (f64, f64, f64) {
    let seconds = cycles as f64 / tsc_hz;
    let nanos = seconds * 1e9;
    let micros = seconds * 1e6;
    let millis = seconds * 1e3;
    (nanos, micros, millis)
}