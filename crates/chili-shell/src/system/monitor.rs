//! The load of the computer while a part of the dashboard looks at it: what the services count,
//! the cores, the memory, the traffic and the programs read here from /proc.

use std::{collections::HashMap, fs, time::Instant};

use chili_ipc::Stats;

pub const HISTORY: usize = 48;

/// A program, all its processes together.
#[derive(Debug, Clone, Default)]
pub struct Task {
    pub name: String,
    pub count: u32,
    /// Part of the whole processor.
    pub cpu: f32,
    /// Bytes of its own.
    pub memory: f64,
}

#[derive(Default)]
pub struct Load {
    pub stats: Option<Stats>,
    pub loads: Vec<f32>,
    pub received: Vec<f32>,
    pub sent: Vec<f32>,
    pub cores: Vec<f32>,
    ticks: Vec<(u64, u64)>,
    /// MHz of the fastest core.
    pub frequency: f32,
    pub average: [String; 3],
    pub swap: (f64, f64),
    pub cached: f64,
    pub link: String,
    pub address: String,
    pub totals: (f64, f64),
    pub tasks: Vec<Task>,
    task_ticks: HashMap<u32, u64>,
    task_at: Option<Instant>,
    fresh: bool,
    /// How many look at the load, and how many at the programs.
    pub watchers: u32,
    pub task_watchers: u32,
}

fn remember(list: &mut Vec<f32>, amount: f32) {
    list.push(amount);
    if list.len() > HISTORY {
        list.remove(0);
    }
}

pub fn part(used: f64, total: f64) -> f32 {
    if total > 0.0 { (used / total) as f32 } else { 0.0 }
}

pub fn gigabytes(bytes: f64) -> String {
    let amount = bytes / 1073741824.0;
    if amount < 100.0 { format!("{amount:.1}") } else { format!("{amount:.0}") }
}

pub fn size(mut bytes: f64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut unit = 0;
    while bytes >= 1000.0 && unit < UNITS.len() - 1 {
        bytes /= 1024.0;
        unit += 1;
    }
    if unit > 0 && bytes < 100.0 {
        format!("{bytes:.1} {}", UNITS[unit])
    } else {
        format!("{bytes:.0} {}", UNITS[unit])
    }
}

/// The IPv4 address of an interface.
fn address(link: &str) -> String {
    let mut found = String::new();
    unsafe {
        let mut list: *mut libc::ifaddrs = std::ptr::null_mut();
        if libc::getifaddrs(&mut list) != 0 {
            return found;
        }
        let mut at = list;
        while !at.is_null() {
            let entry = &*at;
            let addr = entry.ifa_addr;
            if !addr.is_null()
                && (*addr).sa_family as i32 == libc::AF_INET
                && std::ffi::CStr::from_ptr(entry.ifa_name).to_str() == Ok(link)
            {
                let inet = &*(addr as *const libc::sockaddr_in);
                found = std::net::Ipv4Addr::from(u32::from_be(inet.sin_addr.s_addr)).to_string();
                break;
            }
            at = entry.ifa_next;
        }
        libc::freeifaddrs(list);
    }
    found
}

impl Load {
    /// Stops looking: the next sample is from too long ago to be drawn in the history.
    pub fn rest(&mut self) {
        self.fresh = false;
        self.task_ticks.clear();
        self.task_at = None;
    }

    pub fn take(&mut self, stats: Stats) {
        if self.fresh {
            remember(&mut self.loads, stats.cpu.percent as f32 / 100.0);
            remember(&mut self.received, stats.network.received as f32);
            remember(&mut self.sent, stats.network.sent as f32);
        }
        if self.stats.is_none() || self.fresh {
            self.stats = Some(stats);
        }
        self.fresh = self.watchers > 0;
    }

    pub fn measure(&mut self) {
        let read = |path: &str| fs::read_to_string(path).unwrap_or_default();
        // The cores.
        let next: Vec<(u64, u64)> = read("/proc/stat")
            .lines()
            .filter(|l| l.starts_with("cpu") && l.as_bytes().get(3).is_some_and(u8::is_ascii_digit))
            .map(|l| {
                let times: Vec<u64> = l.split_whitespace().skip(1).take(8).filter_map(|n| n.parse().ok()).collect();
                let total: u64 = times.iter().sum();
                (total - times.get(3).copied().unwrap_or(0) - times.get(4).copied().unwrap_or(0), total)
            })
            .collect();
        self.cores = next
            .iter()
            .enumerate()
            .map(|(i, now)| {
                let before = self.ticks.get(i).copied().unwrap_or(*now);
                if now.1 > before.1 {
                    ((now.0 - before.0) as f32 / (now.1 - before.1) as f32).clamp(0.0, 1.0)
                } else {
                    0.0
                }
            })
            .collect();
        self.ticks = next;
        // The memory.
        let meminfo = read("/proc/meminfo");
        let field = |name: &str| {
            meminfo
                .lines()
                .find(|l| l.starts_with(name) && l.as_bytes().get(name.len()) == Some(&b':'))
                .and_then(|l| l.split_whitespace().nth(1)?.parse::<f64>().ok())
                .unwrap_or(0.0)
                * 1024.0
        };
        self.swap = (field("SwapTotal") - field("SwapFree"), field("SwapTotal"));
        self.cached = field("Cached") + field("Buffers") + field("SReclaimable") - field("Shmem");
        self.frequency = read("/proc/cpuinfo")
            .lines()
            .filter(|l| l.starts_with("cpu MHz"))
            .filter_map(|l| l.split(':').nth(1)?.trim().parse::<f32>().ok())
            .fold(0.0, f32::max);
        let average = read("/proc/loadavg");
        let mut parts = average.split(' ');
        self.average = std::array::from_fn(|_| parts.next().unwrap_or("").to_owned());
        // The traffic through the way out.
        let link = read("/proc/net/route")
            .lines()
            .map(|l| l.split('\t').collect::<Vec<_>>())
            .find(|f| f.get(1) == Some(&"00000000"))
            .map(|f| f[0].to_owned())
            .unwrap_or_default();
        if link != self.link {
            self.address = address(&link);
            self.link = link;
        }
        let dev = read("/proc/net/dev");
        let fields: Vec<f64> = dev
            .lines()
            .find(|l| !self.link.is_empty() && l.trim().starts_with(&format!("{}:", self.link)))
            .and_then(|l| l.split(':').nth(1))
            .map(|r| r.split_whitespace().filter_map(|n| n.parse().ok()).collect())
            .unwrap_or_default();
        self.totals = (fields.first().copied().unwrap_or(0.0), fields.get(8).copied().unwrap_or(0.0));
        if self.task_watchers > 0 {
            self.programs();
        }
    }

    fn programs(&mut self) {
        let now = Instant::now();
        let elapsed = self.task_at.map(|at| now.duration_since(at).as_secs_f32());
        self.task_at = Some(now);
        let tick = unsafe { libc::sysconf(libc::_SC_CLK_TCK) }.max(1) as f32;
        let page = unsafe { libc::sysconf(libc::_SC_PAGESIZE) }.max(1) as f64;
        let cores = self.cores.len().max(1) as f32;
        let mut next = HashMap::new();
        let mut tasks: HashMap<String, Task> = HashMap::new();
        let Ok(dir) = fs::read_dir("/proc") else {
            return;
        };
        for entry in dir.flatten() {
            let Some(pid) = entry.file_name().to_str().and_then(|n| n.parse::<u32>().ok()) else {
                continue;
            };
            let Ok(stat) = fs::read_to_string(format!("/proc/{pid}/stat")) else {
                continue;
            };
            let (Some(open), Some(close)) = (stat.find('('), stat.rfind(')')) else {
                continue;
            };
            let name = stat[open + 1..close].to_owned();
            let rest: Vec<&str> = stat[close + 2..].split(' ').collect();
            // utime and stime are the 14th and 15th fields, after the state at the 3rd.
            let used: u64 = rest.get(11).and_then(|n| n.parse().ok()).unwrap_or(0)
                + rest.get(12).and_then(|n| n.parse::<u64>().ok()).unwrap_or(0);
            next.insert(pid, used);
            let statm = fs::read_to_string(format!("/proc/{pid}/statm")).unwrap_or_default();
            let pages: Vec<f64> = statm.split_whitespace().filter_map(|n| n.parse().ok()).collect();
            let own = (pages.get(1).copied().unwrap_or(0.0) - pages.get(2).copied().unwrap_or(0.0)).max(0.0) * page;
            if own <= 0.0 && used == 0 {
                continue;
            }
            let task = tasks.entry(name.clone()).or_insert_with(|| Task { name, ..Default::default() });
            task.count += 1;
            task.memory += own;
            if let (Some(elapsed), Some(before)) = (elapsed, self.task_ticks.get(&pid)) {
                task.cpu += used.saturating_sub(*before) as f32 / tick / elapsed.max(0.001) / cores;
            }
        }
        self.task_ticks = next;
        if elapsed.is_some() {
            self.tasks = tasks.into_values().collect();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_sizes() {
        assert_eq!(size(512.0), "512 B");
        assert_eq!(size(1536.0), "1.5 KB");
        assert_eq!(size(1_000_000.0), "977 KB");
        assert_eq!(gigabytes(16.0 * 1073741824.0), "16.0");
    }

    #[test]
    fn measures() {
        let mut load = Load { task_watchers: 1, ..Default::default() };
        load.measure();
        std::thread::sleep(std::time::Duration::from_millis(200));
        load.measure();
        assert!(!load.cores.is_empty());
        assert!(!load.tasks.is_empty());
    }
}
