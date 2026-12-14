//! A phone for tests: a fixed clock in Brisbane, device storage in memory, and a record of what was asked.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;

use plenty_shell::alarm::Ring;

use crate::phone::{Note, Phone};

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
}
