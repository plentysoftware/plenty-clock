//! A phone for tests: a fixed clock in Brisbane, device storage in memory, and a record of what was asked.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;

use plenty_shell::alarm::{Due, Ring};
use plenty_shell::beeps::Beeps;

use crate::phone::{CalEvent, Note, Phone, Rows};

/// Monday 7 December 2026, 8:00 am in Brisbane (UTC+10), in ms.
pub const MONDAY_8AM: i64 = 1_796_594_400_000;

/// The fake phone.
pub struct Fake {
    /// Now.
    pub now: Cell<i64>,
    /// Device-protected files.
    pub files: RefCell<BTreeMap<String, Vec<u8>>>,
    /// Every plan handed to the shell, newest last.
    pub plans: RefCell<Vec<Vec<Ring>>>,
    /// Notifications shown.
    pub notes: RefCell<Vec<Note>>,
    /// Pages opened and permissions asked.
    pub opened: RefCell<Vec<String>>,
    /// Locked since the start.
    pub locked: Cell<bool>,
    /// The checks the warning card makes.
    pub notifications: Cell<bool>,
    /// The ringing channel blocked.
    pub ringing_blocked: Cell<bool>,
    /// Exact alarms allowed.
    pub exact: Cell<bool>,
    /// Full-screen allowed.
    pub full_screen: Cell<bool>,
    /// The alarm volume.
    pub volume: Cell<i32>,
    /// Battery saving holds it back.
    pub battery: Cell<bool>,
    /// Times the ringing was stopped.
    pub stopped: Cell<u32>,
    /// Volume steps asked for (+1 up, -1 down).
    pub volume_steps: Cell<i32>,
    /// The last quiet wake-ups handed over.
    pub dues: RefCell<Vec<Due>>,
    /// Rings started now.
    pub rung: RefCell<Vec<Ring>>,
    /// Notifications taken away.
    pub cancelled: RefCell<Vec<i32>>,
    /// Beeps started (None after a stop).
    pub beeps: RefCell<Option<Beeps>>,
    /// What was read aloud.
    pub spoken: RefCell<Vec<String>>,
    /// Calendar events, when allowed.
    pub calendar: RefCell<Option<Vec<CalEvent>>>,
    /// Shared lists by address.
    pub shared: RefCell<BTreeMap<String, Rows>>,
    /// Answers to fetches, by the start of the address.
    pub web: RefCell<BTreeMap<String, String>>,
    /// Addresses fetched.
    pub fetched: RefCell<Vec<String>>,
    /// Jobs asked for.
    pub jobs: RefCell<Vec<String>>,
    /// The tile's line, as last set.
    pub tile: RefCell<String>,
    /// The device-protected files folder on disk (the takeover's tests).
    pub device: Option<std::path::PathBuf>,
    /// Time since the phone started (ms).
    pub boot: i64,
}

impl Fake {
    /// A phone with everything allowed, at [`MONDAY_8AM`].
    pub fn new() -> Fake {
        Fake {
            now: Cell::new(MONDAY_8AM),
            files: RefCell::new(BTreeMap::new()),
            plans: RefCell::new(Vec::new()),
            notes: RefCell::new(Vec::new()),
            opened: RefCell::new(Vec::new()),
            locked: Cell::new(false),
            notifications: Cell::new(true),
            ringing_blocked: Cell::new(false),
            exact: Cell::new(true),
            full_screen: Cell::new(true),
            volume: Cell::new(5),
            battery: Cell::new(false),
            stopped: Cell::new(0),
            volume_steps: Cell::new(0),
            dues: RefCell::new(Vec::new()),
            rung: RefCell::new(Vec::new()),
            cancelled: RefCell::new(Vec::new()),
            beeps: RefCell::new(None),
            spoken: RefCell::new(Vec::new()),
            calendar: RefCell::new(None),
            shared: RefCell::new(BTreeMap::new()),
            web: RefCell::new(BTreeMap::new()),
            fetched: RefCell::new(Vec::new()),
            jobs: RefCell::new(Vec::new()),
            tile: RefCell::new(String::new()),
            device: None,
            boot: 0,
        }
    }

    /// The last plan handed to the shell.
    pub fn last_plan(&self) -> Vec<Ring> {
        self.plans.borrow().last().cloned().unwrap_or_default()
    }

    /// How many plans have been handed over.
    pub fn plan_count(&self) -> usize {
        self.plans.borrow().len()
    }

    /// A device file as text.
    pub fn file(&self, name: &str) -> String {
        self.files
            .borrow()
            .get(name)
            .map(|b| String::from_utf8_lossy(b).to_string())
            .unwrap_or_default()
    }
}

impl Default for Fake {
    fn default() -> Self {
        Fake::new()
    }
}

impl Phone for Fake {
    fn now(&self) -> i64 {
        self.now.get()
    }
    fn zone(&self) -> String {
        "Australia/Brisbane".into()
    }
    fn plan(&self, rings: &[Ring]) -> Result<(), String> {
        self.plans.borrow_mut().push(rings.to_vec());
        Ok(())
    }
    fn run_soon(&self, job: &str, seconds: i64) {
        self.jobs.borrow_mut().push(format!("{job} in {seconds}"));
    }
    fn device_dir(&self) -> Option<std::path::PathBuf> {
        self.device.clone()
    }
    fn since_boot_ms(&self) -> i64 {
        self.boot
    }
    fn device_read(&self, name: &str) -> Option<Vec<u8>> {
        self.files.borrow().get(name).cloned()
    }
    fn device_write(&self, name: &str, bytes: &[u8]) -> Result<(), String> {
        self.files
            .borrow_mut()
            .insert(name.to_string(), bytes.to_vec());
        Ok(())
    }
    fn unlocked(&self) -> bool {
        !self.locked.get()
    }
    fn notify(&self, note: &Note) {
        self.notes.borrow_mut().push(note.clone());
    }
    fn stop_ringing(&self) {
        self.stopped.set(self.stopped.get() + 1);
    }
    fn step_alarm_volume(&self, up: bool) {
        self.volume_steps
            .set(self.volume_steps.get() + if up { 1 } else { -1 });
    }
    fn notifications_allowed(&self) -> bool {
        self.notifications.get()
    }
    fn channel_blocked(&self, channel: &str) -> bool {
        channel == "ringing" && self.ringing_blocked.get()
    }
    fn exact_allowed(&self) -> bool {
        self.exact.get()
    }
    fn full_screen_allowed(&self) -> bool {
        self.full_screen.get()
    }
    fn alarm_volume(&self) -> (i32, i32) {
        (self.volume.get(), 7)
    }
    fn battery_restricted(&self) -> bool {
        self.battery.get()
    }
    fn ask(&self, permission: &str) {
        self.opened.borrow_mut().push(format!("ask:{permission}"));
    }
    fn open_page(&self, page: &str) {
        self.opened.borrow_mut().push(page.to_string());
    }
    fn cancel_note(&self, id: i32) {
        self.cancelled.borrow_mut().push(id);
        self.notes.borrow_mut().retain(|n| n.id != id);
    }
    fn plan_due(&self, dues: &[Due]) -> Result<(), String> {
        *self.dues.borrow_mut() = dues.to_vec();
        Ok(())
    }
    fn ring_now(&self, ring: &Ring) {
        self.rung.borrow_mut().push(ring.clone());
    }
    fn beeps_start(&self, beeps: &Beeps) {
        *self.beeps.borrow_mut() = Some(beeps.clone());
    }
    fn beeps_stop(&self) {
        *self.beeps.borrow_mut() = None;
    }
    fn speak(&self, lines: &[String], _voice: &str, _speed: f32) {
        self.spoken.borrow_mut().extend(lines.iter().cloned());
    }
    fn calendar_allowed(&self) -> bool {
        self.calendar.borrow().is_some()
    }
    fn events(&self, from: i64, to: i64) -> Vec<CalEvent> {
        self.calendar
            .borrow()
            .clone()
            .unwrap_or_default()
            .into_iter()
            .filter(|e| e.end > from && e.begin < to)
            .collect()
    }
    fn next_event(&self) -> Option<CalEvent> {
        let now = self.now.get();
        self.calendar
            .borrow()
            .clone()?
            .into_iter()
            .filter(|e| e.begin >= now)
            .min_by_key(|e| e.begin)
    }
    fn read_shared(&self, address: &str) -> Option<Rows> {
        self.shared.borrow().get(address).cloned()
    }
    fn fetch(&self, url: &str) -> Result<Vec<u8>, String> {
        self.fetched.borrow_mut().push(url.to_string());
        self.web
            .borrow()
            .iter()
            .find(|(k, _)| url.starts_with(k.as_str()))
            .map(|(_, v)| v.clone().into_bytes())
            .ok_or_else(|| "offline".to_string())
    }
    fn run_job(&self, job: &str) {
        self.jobs.borrow_mut().push(job.to_string());
    }
    fn widgets_changed(&self, tile: &str) {
        *self.tile.borrow_mut() = tile.to_string();
    }
}
