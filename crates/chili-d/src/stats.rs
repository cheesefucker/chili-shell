//! Load of the computer, for the dashboard. Nothing is measured unless the shell asks.

use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
    sync::{Mutex, PoisonError},
    time::Instant,
};

use chili_ipc::{Disk, Network, Processor, Stats, Usage};

const PCI_IDS: [&str; 2] = ["/usr/share/hwdata/pci.ids", "/usr/share/misc/pci.ids"];

pub struct Monitor {
    cpu_name: String,
    cpu_temperature: Option<PathBuf>,
    gpu: Option<Gpu>,
    last: Mutex<Option<Sample>>,
}

struct Gpu {
    name: String,
    device: PathBuf,
    temperature: Option<PathBuf>,
}

/// Counters that only grow. The load is the difference between two samples.
#[derive(Clone, Copy)]
struct Sample {
    at: Instant,
    cpu: Ticks,
    received: u64,
    sent: u64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Ticks {
    busy: u64,
    total: u64,
}

impl Monitor {
    pub fn find() -> Self {
        Self {
            cpu_name: cpu_name(&read("/proc/cpuinfo")),
            cpu_temperature: cpu_temperature(Path::new("/sys/class/hwmon")),
            gpu: Gpu::find(Path::new("/sys/class/drm")),
            last: Mutex::new(None),
        }
    }

    pub fn stats(&self) -> Stats {
        let (received, sent) = traffic(&read("/proc/net/dev"), |name| {
            Path::new("/sys/class/net")
                .join(name)
                .join("device")
                .exists()
        });
        let sample = Sample {
            at: Instant::now(),
            cpu: ticks(&read("/proc/stat")),
            received,
            sent,
        };
        let last = self
            .last
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .replace(sample)
            .unwrap_or(sample);
        let seconds = (sample.at - last.at).as_secs_f64();
        let rate = |new: u64, old: u64| {
            if seconds > 0.0 {
                (new.saturating_sub(old) as f64 / seconds) as u64
            } else {
                0
            }
        };

        Stats {
            cpu: Processor {
                name: self.cpu_name.clone(),
                percent: load(last.cpu, sample.cpu),
                temperature: self.cpu_temperature.as_deref().and_then(degrees),
                memory: None,
            },
            gpu: self.gpu.as_ref().map(Gpu::read),
            memory: memory(&read("/proc/meminfo")),
            disks: disks(&read("/proc/self/mounts")),
            network: Network {
                received: rate(sample.received, last.received),
                sent: rate(sample.sent, last.sent),
            },
        }
    }
}

impl Gpu {
    /// The card with the most memory, out of those that report their load.
    fn find(cards: &Path) -> Option<Self> {
        let device = fs::read_dir(cards)
            .ok()?
            .filter_map(|entry| Some(entry.ok()?.path().join("device")))
            .filter(|device| device.join("gpu_busy_percent").exists())
            .max_by_key(|device| number(&device.join("mem_info_vram_total")))?;
        let temperature = fs::read_dir(device.join("hwmon"))
            .ok()
            .and_then(|mut dirs| dirs.next()?.ok())
            .map(|dir| dir.path().join("temp1_input"));
        Some(Self {
            name: gpu_name(&device).unwrap_or_default(),
            device,
            temperature,
        })
    }

    fn read(&self) -> Processor {
        let total = number(&self.device.join("mem_info_vram_total"));
        Processor {
            name: self.name.clone(),
            percent: number(&self.device.join("gpu_busy_percent"))
                .unwrap_or(0)
                .min(100) as u8,
            temperature: self.temperature.as_deref().and_then(degrees),
            memory: total.map(|total| Usage {
                used: number(&self.device.join("mem_info_vram_used")).unwrap_or(0),
                total,
            }),
        }
    }
}

fn read(path: &str) -> String {
    fs::read_to_string(path).unwrap_or_default()
}

fn number(path: &Path) -> Option<u64> {
    fs::read_to_string(path).ok()?.trim().parse().ok()
}

fn degrees(path: &Path) -> Option<u8> {
    number(path).map(|millidegrees| (millidegrees / 1000).min(255) as u8)
}

/// Turns "AMD Ryzen 5 7600 6-Core Processor" into "AMD Ryzen 5 7600".
fn cpu_name(cpuinfo: &str) -> String {
    let name = cpuinfo
        .lines()
        .find_map(|line| line.strip_prefix("model name")?.split_once(':'))
        .map_or("", |(_, name)| name);
    let name = name.replace("(R)", "").replace("(TM)", "");
    let name = name.split(" @ ").next().unwrap_or_default();
    name.split_whitespace()
        .filter(|word| !["CPU", "Processor"].contains(word) && !word.ends_with("-Core"))
        .collect::<Vec<_>>()
        .join(" ")
}

fn cpu_temperature(sensors: &Path) -> Option<PathBuf> {
    fs::read_dir(sensors).ok()?.find_map(|entry| {
        let dir = entry.ok()?.path();
        let name = fs::read_to_string(dir.join("name")).ok()?;
        ["k10temp", "zenpower", "coretemp", "cpu_thermal"]
            .contains(&name.trim())
            .then(|| dir.join("temp1_input"))
    })
}

fn gpu_name(device: &Path) -> Option<String> {
    let id = |file| {
        let text = fs::read_to_string(device.join(file)).ok()?;
        Some(text.trim().trim_start_matches("0x").to_owned())
    };
    let ids = PCI_IDS
        .iter()
        .find_map(|path| fs::read(path).ok())
        .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())?;
    pci_name(&ids, &id("vendor")?, &id("device")?)
}

/// Prefers the name in brackets, which is the one on the box.
fn pci_name(ids: &str, vendor: &str, device: &str) -> Option<String> {
    let name = ids
        .lines()
        .skip_while(|line| !line.starts_with(vendor))
        .skip(1)
        .take_while(|line| line.starts_with(['\t', '#']))
        .find_map(|line| line.strip_prefix('\t')?.strip_prefix(device))?
        .trim();
    let sold_as = name
        .rsplit_once('[')
        .and_then(|(_, rest)| rest.strip_suffix(']'));
    Some(sold_as.unwrap_or(name).to_owned())
}

fn ticks(stat: &str) -> Ticks {
    // user, nice, system, idle, iowait, irq, softirq, steal
    let times: Vec<u64> = stat
        .lines()
        .next()
        .unwrap_or_default()
        .split_whitespace()
        .skip(1)
        .take(8)
        .filter_map(|time| time.parse().ok())
        .collect();
    let total = times.iter().sum();
    let idle: u64 = times.iter().skip(3).take(2).sum();
    Ticks {
        busy: total - idle,
        total,
    }
}

fn load(old: Ticks, new: Ticks) -> u8 {
    let total = new.total.saturating_sub(old.total);
    if total == 0 {
        return 0;
    }
    (new.busy.saturating_sub(old.busy) * 100 / total).min(100) as u8
}

fn memory(meminfo: &str) -> Usage {
    let field = |name: &str| {
        meminfo
            .lines()
            .find_map(|line| line.strip_prefix(name)?.strip_prefix(':'))
            .and_then(|rest| rest.split_whitespace().next()?.parse::<u64>().ok())
            .unwrap_or(0)
            * 1024
    };
    let total = field("MemTotal");
    Usage {
        used: total.saturating_sub(field("MemAvailable")),
        total,
    }
}

/// Bytes received and sent by the interfaces that pass the filter.
fn traffic(net_dev: &str, counts: impl Fn(&str) -> bool) -> (u64, u64) {
    net_dev
        .lines()
        .filter_map(|line| line.split_once(':'))
        .filter(|(name, _)| counts(name.trim()))
        .map(|(_, fields)| {
            let field = |index| {
                fields
                    .split_whitespace()
                    .nth(index)
                    .and_then(|field| field.parse::<u64>().ok())
                    .unwrap_or(0)
            };
            (field(0), field(8))
        })
        .fold((0, 0), |sum, next| (sum.0 + next.0, sum.1 + next.1))
}

/// Where the disks are mounted. Other mounts of the same disk, such as subvolumes, are left out.
fn mount_points(mounts: &str) -> Vec<String> {
    let mut seen = HashSet::new();
    mounts
        .lines()
        .filter_map(|line| {
            let mut fields = line.split(' ');
            Some((fields.next()?, fields.next()?, fields.next()?))
        })
        .filter(|(device, point, kind)| {
            device.starts_with("/dev/")
                && !device.starts_with("/dev/loop")
                && *kind != "squashfs"
                && !["/boot", "/efi"].iter().any(|boot| point.starts_with(boot))
        })
        .filter(|(device, ..)| seen.insert(device.to_owned()))
        .map(|(_, point, _)| point.replace("\\040", " "))
        .collect()
}

fn disks(mounts: &str) -> Vec<Disk> {
    mount_points(mounts)
        .into_iter()
        .filter_map(|path| {
            let space = rustix::fs::statvfs(path.as_str()).ok()?;
            let used = (space.f_blocks - space.f_bfree) * space.f_frsize;
            Some(Disk {
                usage: Usage {
                    used,
                    // As in df, without what is kept for root.
                    total: used + space.f_bavail * space.f_frsize,
                },
                path,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cpu_names_are_short() {
        let name = |text: &str| cpu_name(&format!("model name\t: {text}\n"));
        assert_eq!(
            name("AMD Ryzen 5 7600 6-Core Processor"),
            "AMD Ryzen 5 7600"
        );
        assert_eq!(
            name("Intel(R) Core(TM) i5-8350U CPU @ 1.70GHz"),
            "Intel Core i5-8350U"
        );
    }

    #[test]
    fn load_is_the_share_of_busy_time() {
        let old = ticks("cpu  100 0 100 700 100 0 0 0 0 0\ncpu0 1 1 1 1");
        assert_eq!(
            old,
            Ticks {
                busy: 200,
                total: 1000
            }
        );
        let new = ticks("cpu  125 0 100 775 100 0 0 0 0 0");
        assert_eq!(load(old, new), 25);
        assert_eq!(load(new, new), 0);
    }

    #[test]
    fn only_chosen_interfaces_count() {
        let text = "Inter-|   Receive |  Transmit\n face |bytes packets\n\
            lo: 5 0 0 0 0 0 0 0 5 0 0 0 0 0 0 0\n wlan0: 70 1 0 0 0 0 0 0 30 1 0 0 0 0 0 0\n";
        assert_eq!(traffic(text, |name| name == "wlan0"), (70, 30));
    }

    #[test]
    fn every_disk_is_listed_once() {
        let mounts = "/dev/sda2 / btrfs rw 0 0\n/dev/sda2 /home btrfs rw 0 0\n\
            tmpfs /tmp tmpfs rw 0 0\n/dev/sda1 /boot vfat rw 0 0\n/dev/sdb1 /mnt/my\\040data ext4 rw 0 0\n";
        assert_eq!(mount_points(mounts), ["/", "/mnt/my data"]);
    }

    #[test]
    fn graphics_cards_have_the_name_they_are_sold_under() {
        let ids = "1002  AMD\n\t7550  Navi 48 [Radeon RX 9070]\n\t\t1 2  Sub\n\t7551  Navi\n8086  Intel\n\t7550  Other\n";
        assert_eq!(pci_name(ids, "1002", "7550").unwrap(), "Radeon RX 9070");
        assert_eq!(pci_name(ids, "1002", "7551").unwrap(), "Navi");
        assert_eq!(pci_name(ids, "1002", "9999"), None);
    }

    #[test]
    fn memory_in_use_leaves_the_cache_out() {
        let usage = memory("MemTotal: 100 kB\nMemFree: 10 kB\nMemAvailable: 60 kB\n");
        assert_eq!(
            usage,
            Usage {
                used: 40 * 1024,
                total: 100 * 1024
            }
        );
    }
}
