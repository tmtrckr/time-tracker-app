//! The few operating-system calls the sidecar makes: staying out of the way of the programs the user is working in, and
//! noticing that the host is gone. Call `lower_priority` and `limit_cpus` before spawning the threads that should inherit
//! them.

#[cfg(windows)]
mod imp {
    use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, HANDLE, WAIT_OBJECT_0};
    use windows_sys::Win32::System::Threading::{
        GetCurrentProcess, GetCurrentThread, GetProcessAffinityMask, OpenProcess, SetPriorityClass, SetProcessAffinityMask,
        SetThreadPriority, WaitForSingleObject, BELOW_NORMAL_PRIORITY_CLASS, PROCESS_SYNCHRONIZE, THREAD_PRIORITY_ABOVE_NORMAL,
    };

    const ERROR_INVALID_PARAMETER: u32 = 87;

    /// The whole process runs below the other programs (AC6): every thread, including the engine's own pool.
    pub fn lower_priority() {
        unsafe {
            SetPriorityClass(GetCurrentProcess(), BELOW_NORMAL_PRIORITY_CLASS);
        }
    }

    /// At most `n` logical processors (AC6: half the cores by default): the highest-numbered `n` of the system's.
    pub fn limit_cpus(n: usize) {
        unsafe {
            let (mut process, mut system) = (0usize, 0usize);
            if GetProcessAffinityMask(GetCurrentProcess(), &mut process, &mut system) == 0 {
                return;
            }
            if n == 0 || (system.count_ones() as usize) <= n {
                return;
            }
            let (mut mask, mut left) = (0usize, n);
            for bit in (0..usize::BITS).rev() {
                if left > 0 && system & (1 << bit) != 0 {
                    mask |= 1 << bit;
                    left -= 1;
                }
            }
            SetProcessAffinityMask(GetCurrentProcess(), mask);
        }
    }

    /// The audio threads must not be starved while the rest of the process is below normal.
    pub fn boost_thread() {
        unsafe {
            SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_ABOVE_NORMAL);
        }
    }

    /// A handle on the host: `gone()` is true once that process has exited, even when something else still holds our stdin.
    pub struct ParentWatch {
        handle: HANDLE,
        gone_at_open: bool,
    }

    // A process handle is a plain kernel object handle, usable from any thread.
    unsafe impl Send for ParentWatch {}

    impl ParentWatch {
        pub fn new(pid: u32) -> Self {
            let handle = unsafe { OpenProcess(PROCESS_SYNCHRONIZE, 0, pid) };
            // No such process: the host is already gone. Access denied or anything else: carry on, stdin EOF still covers us.
            let gone_at_open = handle.is_null() && unsafe { GetLastError() } == ERROR_INVALID_PARAMETER;
            ParentWatch { handle, gone_at_open }
        }

        pub fn gone(&self) -> bool {
            self.gone_at_open || (!self.handle.is_null() && unsafe { WaitForSingleObject(self.handle, 0) } == WAIT_OBJECT_0)
        }
    }

    impl Drop for ParentWatch {
        fn drop(&mut self) {
            if !self.handle.is_null() {
                unsafe { CloseHandle(self.handle) };
            }
        }
    }
}

#[cfg(unix)]
mod imp {
    pub fn lower_priority() {
        unsafe {
            libc::nice(10);
        }
    }

    /// Linux only; macOS has no affinity call, so there the engine's thread count is the only bound.
    #[cfg(target_os = "linux")]
    pub fn limit_cpus(n: usize) {
        unsafe {
            let size = std::mem::size_of::<libc::cpu_set_t>();
            let mut allowed: libc::cpu_set_t = std::mem::zeroed();
            if n == 0 || libc::sched_getaffinity(0, size, &mut allowed) != 0 || libc::CPU_COUNT(&allowed) as usize <= n {
                return;
            }
            let mut set: libc::cpu_set_t = std::mem::zeroed();
            let mut left = n;
            for cpu in (0..libc::CPU_SETSIZE as usize).rev() {
                if left > 0 && libc::CPU_ISSET(cpu, &allowed) {
                    libc::CPU_SET(cpu, &mut set);
                    left -= 1;
                }
            }
            libc::sched_setaffinity(0, size, &set);
        }
    }

    #[cfg(not(target_os = "linux"))]
    pub fn limit_cpus(_n: usize) {}

    pub fn boost_thread() {}

    /// `gone()` is true once the host is no longer our parent: an orphan is adopted by another process.
    pub struct ParentWatch(u32);

    impl ParentWatch {
        pub fn new(pid: u32) -> Self {
            ParentWatch(pid)
        }
        pub fn gone(&self) -> bool {
            std::os::unix::process::parent_id() != self.0
        }
    }
}

pub use imp::*;
