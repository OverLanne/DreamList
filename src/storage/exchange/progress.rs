//! A worker stops at a checkpoint. Publication and cancellation share the same lock.
use super::Result;
use std::sync::{Condvar, Mutex, MutexGuard};

#[derive(Debug, Clone, Default)]
pub struct Snapshot {
    pub stage: &'static str,
    pub done: usize,
    pub total: usize,
    pub bytes: u64,
    pub total_bytes: u64,
    pub paused: bool,
    pub committing: bool,
    pub cancelled: bool,
    partial: Option<usize>,
}
#[derive(Debug, Default)]
pub struct Progress {
    state: Mutex<Snapshot>,
    wake: Condvar,
}
impl Progress {
    fn lock(&self) -> MutexGuard<'_, Snapshot> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }
    pub fn snapshot(&self) -> Snapshot {
        self.lock().clone()
    }
    pub fn pause(&self, pause: bool) -> bool {
        let mut s = self.lock();
        if s.committing || s.cancelled || s.partial.is_some() {
            return false;
        }
        s.paused = pause;
        self.wake.notify_all();
        true
    }
    pub fn stop(&self, keep: bool) {
        let mut s = self.lock();
        if s.committing {
            return;
        }
        if keep && s.done > 0 {
            s.partial = Some(s.done);
        } else {
            s.cancelled = true;
        }
        s.paused = false;
        self.wake.notify_all();
    }
    fn ready(&self) -> Result<MutexGuard<'_, Snapshot>> {
        let s = self
            .wake
            .wait_while(self.lock(), |s| s.paused)
            .unwrap_or_else(|e| e.into_inner());
        if s.cancelled {
            return Err("Операция отменена".into());
        }
        Ok(s)
    }
    pub fn start(&self, stage: &'static str, total: usize) -> Result<()> {
        let mut s = self.ready()?;
        s.done = 0;
        s.bytes = 0;
        s.total_bytes = 0;
        s.stage = stage;
        s.total = total;
        Ok(())
    }
    pub fn record(&self, done: usize) -> Result<bool> {
        let mut s = self.ready()?;
        if s.partial.is_some() {
            return Ok(false);
        }
        s.done = done;
        Ok(true)
    }
    pub fn set_total_bytes(&self, total: u64) -> Result<()> {
        self.ready()?.total_bytes = total;
        Ok(())
    }
    pub fn copied(&self, n: u64) -> Result<()> {
        self.ready()?.bytes += n;
        Ok(())
    }
    pub fn check(&self) -> Result<()> {
        drop(self.ready()?);
        Ok(())
    }
    pub fn finish(&self) -> Result<usize> {
        let mut s = self.ready()?;
        s.committing = true;
        s.stage = "Сохранение…";
        Ok(s.partial.unwrap_or(s.done))
    }
    pub fn copy(
        &self,
        mut from: impl std::io::Read,
        mut to: impl std::io::Write,
        count: bool,
    ) -> Result<u64> {
        let mut buf = [0; 65536];
        let mut total = 0;
        loop {
            self.check()?;
            let n = from.read(&mut buf)?;
            if n == 0 {
                break;
            }
            to.write_all(&buf[..n])?;
            total += n as u64;
            if count {
                self.copied(n as u64)?;
            }
        }
        Ok(total)
    }
}
