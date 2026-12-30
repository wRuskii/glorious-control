//! The one background thread. It owns the mouse, so the window never waits for USB, and it
//! sleeps until there is a request or a battery check is due.

use crate::{
    config::settings::Applied,
    device::{
        connection::{ExchangeError, exchange},
        detection::Link,
        hid::Backend,
        protocol::{Command, Firmware},
    },
    features::battery::{Charge, Reading},
};
use std::{
    fmt,
    sync::{Arc, Mutex, MutexGuard, PoisonError, mpsc},
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

#[derive(Clone, Copy, Debug)]
pub struct Timing {
    /// Plugging the mouse in announces seven HID collections. They are waited for, so that
    /// one search is enough.
    pub settle: Duration,
    /// Pause before each read of a reply.
    pub reply_pause: Duration,
    /// Next battery check while there is no reading yet.
    pub first_reading_retry: Duration,
}

impl Default for Timing {
    fn default() -> Self {
        Self {
            settle: Duration::from_millis(700),
            reply_pause: super::connection::REPLY_PAUSE,
            first_reading_retry: Duration::from_secs(60),
        }
    }
}

pub struct ApplyJob {
    /// What is being applied, in words for the user.
    pub what: String,
    pub commands: Vec<Command>,
    /// To be remembered once the mouse has it.
    pub applied: Applied,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum ApplyResult {
    Confirmed(Applied),
    /// Everything was sent, but some replies did not name their command.
    Unconfirmed {
        applied: Applied,
        missing: usize,
        total: usize,
    },
    Failed {
        why: String,
        done: usize,
        total: usize,
    },
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ApplyOutcome {
    pub what: String,
    pub result: ApplyResult,
}

impl fmt::Display for ApplyOutcome {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let what = &self.what;
        match &self.result {
            ApplyResult::Confirmed(_) => write!(f, "{what}: applied"),
            ApplyResult::Unconfirmed { missing, total, .. } => {
                write!(f, "{what}: sent, but the mouse did not confirm {missing} of {total} commands")
            }
            ApplyResult::Failed { why, done, total } => {
                write!(f, "{what}: stopped after {done} of {total} commands, {why}")
            }
        }
    }
}

#[derive(Clone, Default, Debug)]
pub struct DeviceState {
    pub link: Option<Link>,
    /// The last good reading since the mouse was connected.
    pub battery: Option<Reading>,
    pub asleep: bool,
    pub firmware: Option<Firmware>,
    pub busy: bool,
    /// Why the last search or battery check failed.
    pub problem: Option<String>,
    /// Taken by whoever shows it.
    pub outcome: Option<ApplyOutcome>,
}

enum Request {
    Rescan,
    CheckBattery,
    SetInterval(Duration),
    Apply(ApplyJob),
}

pub struct DeviceHandle {
    requests: Option<mpsc::Sender<Request>>,
    state: Arc<Mutex<DeviceState>>,
    thread: Option<JoinHandle<()>>,
}

impl DeviceHandle {
    /// `backend` is created on the new thread. `notify` runs there after each change.
    pub fn start(
        backend: impl FnOnce() -> Box<dyn Backend> + Send + 'static,
        notify: impl Fn() + Send + 'static,
        battery_interval: Duration,
        timing: Timing,
    ) -> std::io::Result<Self> {
        let (requests, inbox) = mpsc::channel();
        let state = Arc::new(Mutex::new(DeviceState::default()));
        let shared = state.clone();
        let thread = thread::Builder::new().name("device".into()).stack_size(256 * 1024).spawn(move || {
            let worker = Worker {
                backend: backend(),
                state: shared,
                notify,
                timing,
                battery_interval,
                rescan_at: Some(Instant::now()),
                battery_at: None,
            };
            worker.run(&inbox);
        })?;
        Ok(Self { requests: Some(requests), state, thread: Some(thread) })
    }

    pub fn state(&self) -> DeviceState {
        lock(&self.state).clone()
    }

    pub fn take_outcome(&self) -> Option<ApplyOutcome> {
        lock(&self.state).outcome.take()
    }

    pub fn rescan(&self) {
        self.request(Request::Rescan);
    }

    pub fn check_battery(&self) {
        self.request(Request::CheckBattery);
    }

    pub fn set_battery_interval(&self, interval: Duration) {
        self.request(Request::SetInterval(interval));
    }

    pub fn apply(&self, job: ApplyJob) {
        lock(&self.state).busy = true;
        self.request(Request::Apply(job));
    }

    fn request(&self, request: Request) {
        if let Some(requests) = &self.requests {
            // Fails only if the thread is gone, and then there is nobody to ask.
            let _ = requests.send(request);
        }
    }
}

/// Lets the thread finish what it is sending.
impl Drop for DeviceHandle {
    fn drop(&mut self) {
        self.requests = None;
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn lock(state: &Mutex<DeviceState>) -> MutexGuard<'_, DeviceState> {
    // The state is plain data, valid at every step.
    state.lock().unwrap_or_else(PoisonError::into_inner)
}

struct Worker<N> {
    backend: Box<dyn Backend>,
    state: Arc<Mutex<DeviceState>>,
    notify: N,
    timing: Timing,
    battery_interval: Duration,
    rescan_at: Option<Instant>,
    /// `None` while there is no mouse: then the thread has no timer at all.
    battery_at: Option<Instant>,
}

impl<N: Fn()> Worker<N> {
    fn run(mut self, inbox: &mpsc::Receiver<Request>) {
        loop {
            let deadline = [self.rescan_at, self.battery_at].into_iter().flatten().min();
            let request = match deadline {
                None => inbox.recv().map_err(|_| mpsc::RecvTimeoutError::Disconnected),
                Some(at) => inbox.recv_timeout(at.saturating_duration_since(Instant::now())),
            };
            match request {
                Ok(request) => self.handle(request),
                Err(mpsc::RecvTimeoutError::Timeout) => self.run_due(),
                Err(mpsc::RecvTimeoutError::Disconnected) => return,
            }
        }
    }

    fn handle(&mut self, request: Request) {
        match request {
            // Each new announcement starts the wait again.
            Request::Rescan => self.rescan_at = Some(Instant::now() + self.timing.settle),
            Request::CheckBattery => self.check_battery(),
            Request::SetInterval(interval) => {
                self.battery_interval = interval;
                if self.battery_at.is_some() {
                    self.battery_at = Some(Instant::now() + interval);
                }
            }
            Request::Apply(job) => self.apply(job),
        }
    }

    fn run_due(&mut self) {
        let now = Instant::now();
        if self.rescan_at.is_some_and(|at| at <= now) {
            self.rescan_at = None;
            self.rescan();
        } else if self.battery_at.is_some_and(|at| at <= now) {
            self.check_battery();
        }
    }

    fn update(&self, change: impl FnOnce(&mut DeviceState)) {
        change(&mut lock(&self.state));
        (self.notify)();
    }

    fn rescan(&mut self) {
        let (link, problem) = match self.backend.scan() {
            Ok(link) => (link, None),
            Err(error) => {
                log::warn!("event=scan_failed error={error:?}");
                (None, Some(format!("the USB devices could not be listed: {error}")))
            }
        };
        if lock(&self.state).link != link {
            log::info!("event=link_changed link={link:?}");
            self.update(|state| {
                *state = DeviceState {
                    link,
                    problem,
                    busy: state.busy,
                    outcome: state.outcome.take(),
                    ..DeviceState::default()
                };
            });
        } else if problem.is_some() {
            self.update(|state| state.problem = problem);
        }
        match link {
            Some(_) => self.check_battery(),
            None => self.battery_at = None,
        }
    }

    fn check_battery(&mut self) {
        let Some(link) = lock(&self.state).link else { return };
        let result = self.query(link);
        match &result {
            Ok((reading, _)) => log::debug!("event=battery percent={} charge={:?}", reading.percent, reading.charge),
            Err(ExchangeError::Asleep) => log::debug!("event=battery asleep=true"),
            Err(error) => log::warn!("event=battery_failed error={error:?}"),
        }
        self.update(|state| match result {
            Ok((reading, firmware)) => {
                state.battery = Some(reading);
                state.firmware = firmware.or(state.firmware);
                state.asleep = false;
                state.problem = None;
            }
            Err(ExchangeError::Asleep) => {
                state.asleep = true;
                state.problem = None;
            }
            Err(error) => state.problem = Some(error.to_string()),
        });
        let has_reading = lock(&self.state).battery.is_some();
        let wait = match has_reading {
            true => self.battery_interval,
            false => self.battery_interval.min(self.timing.first_reading_retry),
        };
        self.battery_at = Some(Instant::now() + wait);
    }

    /// The firmware version is asked for only until it is known.
    fn query(&mut self, link: Link) -> Result<(Reading, Option<Firmware>), ExchangeError> {
        let pause = self.timing.reply_pause;
        let mut mouse = self.backend.open()?;
        let answer = exchange(&mut *mouse, &Command::battery_query(), pause)?;
        let percent = answer.battery_percent().ok_or(ExchangeError::Unconfirmed)?;
        let reading = Reading { percent, charge: Charge::infer(link, percent), taken: Instant::now() };
        let firmware = match lock(&self.state).firmware {
            Some(_) => None,
            None => exchange(&mut *mouse, &Command::firmware_query(link), pause).ok().map(|answer| answer.firmware()),
        };
        Ok((reading, firmware))
    }

    fn apply(&mut self, job: ApplyJob) {
        let result = self.send_all(&job.commands, job.applied);
        let outcome = ApplyOutcome { what: job.what, result };
        match &outcome.result {
            ApplyResult::Confirmed(_) => log::info!("event=applied commands={}", job.commands.len()),
            other => log::warn!("event=apply_problem result={other:?}"),
        }
        self.update(|state| {
            state.busy = false;
            state.outcome = Some(outcome);
        });
    }

    fn send_all(&mut self, commands: &[Command], applied: Applied) -> ApplyResult {
        let total = commands.len();
        let mut mouse = match self.backend.open() {
            Ok(mouse) => mouse,
            Err(error) => return ApplyResult::Failed { why: error.to_string(), done: 0, total },
        };
        let mut missing = 0;
        for (done, command) in commands.iter().enumerate() {
            match exchange(&mut *mouse, command, self.timing.reply_pause) {
                Ok(_) => {}
                Err(ExchangeError::Unconfirmed) => missing += 1,
                Err(error) => return ApplyResult::Failed { why: error.to_string(), done, total },
            }
        }
        match missing {
            0 => ApplyResult::Confirmed(applied),
            _ => ApplyResult::Unconfirmed { applied, missing, total },
        }
    }
}
