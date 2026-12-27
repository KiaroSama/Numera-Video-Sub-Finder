use crate::{Result, fail};
#[cfg(windows)]
use std::io::Write;
use std::{
    process::{Child, ChildStdin, ChildStdout, Command, ExitStatus, Stdio},
    time::{Duration, Instant},
};

pub(crate) struct Process {
    child: Child,
    _lease: Option<ChildStdin>,
    #[cfg(windows)]
    job: Option<super::windows::Job>,
    status: Option<ExitStatus>,
    cleanup_deadline: Option<Instant>,
    tree_signalled: bool,
}

fn cleanup_deadline(stored: &mut Option<Instant>, now: Instant) -> Instant {
    *stored.get_or_insert(now + Duration::from_secs(2))
}

fn cleanup_pause(deadline: Instant, now: Instant) -> Result<Duration> {
    let remaining = deadline.saturating_duration_since(now);
    if remaining.is_zero() {
        return Err(fail("Owned worker did not exit within cleanup deadline"));
    }
    Ok(remaining.min(Duration::from_millis(10)))
}

impl Process {
    pub(crate) fn spawn(command: &mut Command) -> Result<Self> {
        command.stdin(Stdio::piped()).stderr(Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x08000000);
        }
        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt;
            command.process_group(0);
        }
        let mut owned = Self {
            child: command.spawn()?,
            _lease: None,
            #[cfg(windows)]
            job: None,
            status: None,
            cleanup_deadline: None,
            tree_signalled: false,
        };
        #[cfg(windows)]
        {
            owned.job = Some(super::windows::Job::attach(&owned.child)?);
        }
        let lease = owned
            .child
            .stdin
            .take()
            .ok_or_else(|| fail("Worker parent-lifetime pipe unavailable"))?;
        #[cfg(windows)]
        let lease = {
            let mut lease = lease;
            lease.write_all(b"S")?;
            lease
        };
        // Keep outside Child: wait() otherwise closes the parent's lifetime writer.
        owned._lease = Some(lease);
        Ok(owned)
    }

    pub(crate) fn id(&self) -> u32 {
        self.child.id()
    }

    pub(crate) fn request_pipe(&mut self) -> Result<&mut ChildStdin> {
        self._lease
            .as_mut()
            .ok_or_else(|| fail("Worker request pipe is closed"))
    }

    pub(crate) fn finish_preview(&mut self) -> Result<ExitStatus> {
        self._lease.take();
        // Give the worker a short chance to close its decoder before forcing cleanup.
        let deadline = Instant::now() + Duration::from_millis(500);
        while self.exited().is_ok_and(|exited| !exited) && Instant::now() < deadline {
            std::thread::park_timeout(Duration::from_millis(5));
        }
        self.finish()
    }

    pub(crate) fn stdout(&mut self) -> Result<ChildStdout> {
        self.child
            .stdout
            .take()
            .ok_or_else(|| fail("Worker progress stream unavailable"))
    }

    pub(crate) fn exited(&mut self) -> Result<bool> {
        if self.status.is_some() {
            return Ok(true);
        }
        #[cfg(windows)]
        return Ok(self.child.try_wait()?.is_some());
        #[cfg(unix)]
        {
            // WNOWAIT retains this exact child PID until group cleanup, preventing PGID reuse.
            #[repr(C, align(16))]
            struct Info([i32; 32]);
            let mut info = Info([0; 32]);
            #[cfg(target_os = "linux")]
            const OPTIONS: i32 = 4 | 1 | 0x01000000;
            // SAFETY: supported native64 siginfo_t fits this aligned 128-byte storage;
            // waitid writes synchronously and its first c_int is si_signo on Linux.
            let status = unsafe { waitid(1, self.id(), info.0.as_mut_ptr().cast(), OPTIONS) };
            if status != 0 {
                return Err(std::io::Error::last_os_error().into());
            }
            Ok(info.0[0] != 0)
        }
    }

    pub(crate) fn signal_tree(&mut self) -> Result<()> {
        if self.status.is_some() || self.tree_signalled {
            return Ok(());
        }
        #[cfg(windows)]
        if let Some(job) = &self.job {
            job.terminate()?;
        } else {
            self.child.kill()?;
        }
        #[cfg(unix)]
        {
            // SAFETY: the unreaped child still reserves this isolated group's identity.
            if unsafe { kill(-(self.id() as i32), 9) } != 0 {
                let error = std::io::Error::last_os_error();
                if error.raw_os_error() != Some(3) {
                    // ESRCH: group already empty.
                    return Err(error.into());
                }
            }
        }
        self.tree_signalled = true;
        Ok(())
    }

    pub(crate) fn finish(&mut self) -> Result<ExitStatus> {
        if let Some(status) = self.status {
            return Ok(status);
        }
        // Signal failures and destructor retries share this first forced-cleanup budget.
        let deadline = cleanup_deadline(&mut self.cleanup_deadline, Instant::now());
        self.signal_tree()?;
        while !self.exited()? {
            std::thread::park_timeout(cleanup_pause(deadline, Instant::now())?);
        }
        let status = self.child.wait()?;
        self.status = Some(status);
        self._lease.take();
        #[cfg(windows)]
        self.job.take();
        Ok(status)
    }
}

impl Drop for Process {
    fn drop(&mut self) {
        if self.status.is_none() {
            let _ = self.finish();
        }
    }
}

#[cfg(test)]
#[path = "worker_process_tests.rs"]
mod tests;

#[cfg(windows)]
pub(crate) fn guard_parent_pipe(_requests: bool) -> Result<()> {
    super::windows::await_start()
}

#[cfg(unix)]
pub(crate) fn guard_parent_pipe(requests: bool) -> Result<()> {
    let pid = std::process::id();
    // SAFETY: getpgrp takes no arguments and returns this process's group.
    if pid <= 1 || unsafe { getpgrp() } != pid as i32 {
        return Err(fail("Worker requires its own isolated process group"));
    }
    // SAFETY: after fork the guardian uses only async-signal-safe C operations and stack data.
    // Poll with no requested events: the kernel reports pipe hangup without consuming requests.
    unsafe {
        let guardian = fork();
        if guardian < 0 {
            return Err(std::io::Error::last_os_error().into());
        }
        if guardian == 0 {
            close(1);
            close(2);
            if requests {
                let mut pipe = PollFd {
                    fd: 0,
                    events: 0,
                    revents: 0,
                };
                while poll(&mut pipe, 1, -1) < 0 && *errno() == 4 {}
                // Let the worker exit cleanly before killing its process group.
                for _ in 0..50 {
                    if kill(pid as i32, 0) != 0 {
                        _exit(0);
                    }
                    let _ = poll(std::ptr::null_mut(), 0, 10);
                }
            } else {
                let mut byte = 0u8;
                while read(0, (&mut byte as *mut u8).cast(), 1) < 0 && *errno() == 4 {}
            }
            kill(-(pid as i32), 9);
            _exit(70);
        }
    }
    Ok(())
}

#[cfg(unix)]
#[repr(C)]
struct PollFd {
    fd: i32,
    events: i16,
    revents: i16,
}

#[cfg(unix)]
unsafe extern "C" {
    fn waitid(kind: u32, id: u32, info: *mut std::ffi::c_void, options: i32) -> i32;
    fn kill(pid: i32, signal: i32) -> i32;
    fn getpgrp() -> i32;
    fn fork() -> i32;
    fn close(fd: i32) -> i32;
    fn read(fd: i32, buffer: *mut std::ffi::c_void, size: usize) -> isize;
    fn poll(fds: *mut PollFd, count: usize, timeout: i32) -> i32;
    fn _exit(code: i32) -> !;
    #[link_name = "__errno_location"]
    fn errno() -> *mut i32;
}

pub(crate) fn executable() -> Result<std::path::PathBuf> {
    let current = std::env::current_exe()?;
    let preferred_name = if cfg!(windows) {
        "Numera-Video-Sub-Finder-cli.exe"
    } else {
        "Numera-Video-Sub-Finder-cli"
    };
    let legacy_name = if cfg!(windows) { "nvsf.exe" } else { "nvsf" };
    let stem_matches = current
        .file_stem()
        .is_some_and(|s| s == "Numera-Video-Sub-Finder-cli" || s == "nvsf");
    let worker = if stem_matches {
        current
    } else {
        let dir = current
            .parent()
            .ok_or_else(|| fail("Missing executable root"))?;
        let primary = dir.join(preferred_name);
        if primary.is_file() {
            primary
        } else {
            dir.join(legacy_name)
        }
    };
    if !worker.is_file() {
        return Err(fail(
            "Packaged Numera-Video-Sub-Finder-cli worker missing; reinstall matching package",
        ));
    }
    Ok(worker)
}
