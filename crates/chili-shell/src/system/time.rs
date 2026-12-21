/// The local time, as the clock on the bar shows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Local {
    pub year: i32,
    pub month: u32,
    pub day: u32,
    /// Monday is 0.
    pub weekday: u32,
    pub hour: u32,
    pub minute: u32,
    pub second: u32,
}

pub const WEEKDAYS: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
pub const MONTHS: [&str; 12] = [
    "January", "February", "March", "April", "May", "June", "July", "August", "September",
    "October", "November", "December",
];

pub fn now() -> Local {
    let mut t: libc::time_t = 0;
    unsafe {
        libc::time(&mut t);
    }
    at(t as i64)
}

/// The local time of a moment in seconds since 1970.
pub fn at(seconds: i64) -> Local {
    let t = seconds as libc::time_t;
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    unsafe {
        libc::tzset();
        libc::localtime_r(&t, &mut tm);
    }
    Local {
        year: tm.tm_year + 1900,
        month: tm.tm_mon as u32 + 1,
        day: tm.tm_mday as u32,
        weekday: ((tm.tm_wday + 6) % 7) as u32,
        hour: tm.tm_hour as u32,
        minute: tm.tm_min as u32,
        second: tm.tm_sec as u32,
    }
}

impl Local {
    pub fn hours(&self) -> String {
        format!("{:02}", self.hour)
    }

    pub fn minutes(&self) -> String {
        format!("{:02}", self.minute)
    }

    pub fn weekday_name(&self) -> &'static str {
        WEEKDAYS[self.weekday as usize % 7]
    }

    pub fn month_name(&self) -> &'static str {
        MONTHS[(self.month as usize + 11) % 12]
    }

    /// Seconds to the next minute.
    pub fn to_next_minute(&self) -> u64 {
        60 - self.second.min(59) as u64
    }
}
