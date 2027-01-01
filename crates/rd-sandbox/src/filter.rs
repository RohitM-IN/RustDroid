//! The system calls an application may make. Anything else ends it at once.

use seccompiler::{
    BpfProgram, SeccompAction, SeccompCmpArgLen, SeccompCmpOp, SeccompCondition, SeccompFilter,
    SeccompRule, TargetArch,
};
use std::collections::BTreeMap;

/// What a static Rust program that draws windows and calls services needs. Nothing here changes
/// files by name, starts programs other than its own, or reaches other processes.
const ALLOWED: &[libc::c_long] = &[
    // Files already permitted by the filesystem view.
    libc::SYS_read,
    libc::SYS_write,
    libc::SYS_readv,
    libc::SYS_writev,
    libc::SYS_pread64,
    libc::SYS_pwrite64,
    libc::SYS_close,
    libc::SYS_openat,
    // Keeping its own data. Only that directory can be written to.
    libc::SYS_mkdirat,
    libc::SYS_renameat,
    libc::SYS_renameat2,
    libc::SYS_unlinkat,
    libc::SYS_fsync,
    libc::SYS_lseek,
    libc::SYS_fstat,
    libc::SYS_statx,
    libc::SYS_newfstatat,
    libc::SYS_faccessat,
    libc::SYS_faccessat2,
    libc::SYS_readlinkat,
    libc::SYS_getdents64,
    libc::SYS_getcwd,
    libc::SYS_fcntl,
    libc::SYS_dup,
    libc::SYS_dup3,
    libc::SYS_pipe2,
    // Shared pictures.
    libc::SYS_memfd_create,
    libc::SYS_ftruncate,
    // Memory.
    libc::SYS_mmap,
    libc::SYS_munmap,
    libc::SYS_mremap,
    libc::SYS_mprotect,
    libc::SYS_madvise,
    libc::SYS_brk,
    // Threads, signals and time.
    libc::SYS_clone,
    libc::SYS_clone3,
    libc::SYS_futex,
    libc::SYS_set_tid_address,
    libc::SYS_set_robust_list,
    libc::SYS_sched_yield,
    libc::SYS_sched_getaffinity,
    libc::SYS_rt_sigaction,
    libc::SYS_rt_sigprocmask,
    libc::SYS_rt_sigreturn,
    libc::SYS_sigaltstack,
    libc::SYS_tkill,
    libc::SYS_nanosleep,
    libc::SYS_clock_nanosleep,
    libc::SYS_clock_gettime,
    libc::SYS_gettimeofday,
    libc::SYS_restart_syscall,
    libc::SYS_getrandom,
    // How long the device has been on, its memory and its kernel's name.
    libc::SYS_sysinfo,
    libc::SYS_uname,
    libc::SYS_prlimit64,
    libc::SYS_getpid,
    libc::SYS_gettid,
    libc::SYS_getuid,
    libc::SYS_getgid,
    libc::SYS_geteuid,
    libc::SYS_getegid,
    libc::SYS_exit,
    libc::SYS_exit_group,
    // Talking to services; `socket` is added below.
    libc::SYS_connect,
    libc::SYS_sendto,
    libc::SYS_recvfrom,
    libc::SYS_sendmsg,
    libc::SYS_recvmsg,
    libc::SYS_shutdown,
    libc::SYS_setsockopt,
    libc::SYS_getsockopt,
    libc::SYS_getsockname,
    libc::SYS_getpeername,
    libc::SYS_ppoll,
    // Starting the application itself, which happens under the filter.
    libc::SYS_execve,
];

/// Older forms that the C library still uses here.
#[cfg(target_arch = "x86_64")]
const OLD: &[libc::c_long] = &[
    libc::SYS_open,
    libc::SYS_mkdir,
    libc::SYS_rename,
    libc::SYS_unlink,
    libc::SYS_rmdir,
    libc::SYS_stat,
    libc::SYS_lstat,
    libc::SYS_access,
    libc::SYS_readlink,
    libc::SYS_dup2,
    libc::SYS_poll,
    libc::SYS_arch_prctl,
];
#[cfg(not(target_arch = "x86_64"))]
const OLD: &[libc::c_long] = &[];

/// What using the network takes besides, receiving connections as well as making them.
const NETWORK: &[libc::c_long] = &[libc::SYS_bind, libc::SYS_listen, libc::SYS_accept4];

pub fn programs(internet: bool) -> Result<Vec<BpfProgram>, seccompiler::BackendError> {
    let mut rules: BTreeMap<i64, Vec<SeccompRule>> = ALLOWED
        .iter()
        .chain(OLD)
        .map(|&call| (call, Vec::new()))
        .collect();
    // Local sockets and network ones. Which of the latter it may make is settled below.
    let equals = |argument, value: u64| {
        let condition =
            SeccompCondition::new(argument, SeccompCmpArgLen::Dword, SeccompCmpOp::Eq, value)?;
        SeccompRule::new(vec![condition])
    };
    let network = [libc::AF_INET, libc::AF_INET6];
    if internet {
        rules.extend(NETWORK.iter().map(|&call| (call, Vec::new())));
        // The standard library makes a socket not block this way, to connect within a time.
        // Its type differs between C libraries.
        #[allow(clippy::unnecessary_cast)]
        let nonblocking = libc::FIONBIO as u64;
        rules.insert(libc::SYS_ioctl, vec![equals(1, nonblocking)?]);
    }
    let families = [libc::AF_UNIX].into_iter().chain(network);
    let sockets = families.map(|family| equals(0, family as u64));
    rules.insert(libc::SYS_socket, sockets.collect::<Result<_, _>>()?);
    let arch: TargetArch = std::env::consts::ARCH.try_into()?;
    let only = SeccompFilter::new(
        rules,
        SeccompAction::KillProcess,
        SeccompAction::Allow,
        arch,
    )?
    .try_into()?;
    let mut programs = Vec::new();
    // As on Android, trying to use a network one may not is an error, not the end. Of two
    // filters the stricter answer wins, so this refuses what the other lets by.
    if !internet {
        let refused = network.map(|family| equals(0, family as u64));
        let refused = refused.into_iter().collect::<Result<_, _>>()?;
        let sockets = BTreeMap::from([(libc::SYS_socket, refused)]);
        let error = SeccompAction::Errno(libc::EACCES as u32);
        programs.push(SeccompFilter::new(sockets, SeccompAction::Allow, error, arch)?.try_into()?);
    }
    programs.push(only);
    Ok(programs)
}

/// What no service has any use for: calls that change the system itself, or look into other
/// programs, or are a common way into the kernel.
const REFUSED: &[libc::c_long] = &[
    libc::SYS_mount,
    libc::SYS_umount2,
    libc::SYS_pivot_root,
    libc::SYS_chroot,
    libc::SYS_unshare,
    libc::SYS_setns,
    libc::SYS_ptrace,
    libc::SYS_process_vm_readv,
    libc::SYS_process_vm_writev,
    libc::SYS_kexec_load,
    libc::SYS_init_module,
    libc::SYS_finit_module,
    libc::SYS_delete_module,
    libc::SYS_reboot,
    libc::SYS_swapon,
    libc::SYS_swapoff,
    libc::SYS_bpf,
    libc::SYS_perf_event_open,
    libc::SYS_keyctl,
    libc::SYS_add_key,
    libc::SYS_request_key,
    libc::SYS_io_uring_setup,
    libc::SYS_io_uring_enter,
    libc::SYS_io_uring_register,
    libc::SYS_userfaultfd,
    libc::SYS_open_by_handle_at,
    libc::SYS_acct,
    libc::SYS_quotactl,
    libc::SYS_settimeofday,
    libc::SYS_clock_settime,
    libc::SYS_sethostname,
    libc::SYS_setdomainname,
    libc::SYS_syslog,
    libc::SYS_mknodat,
];

/// Lets everything through but [`REFUSED`], which fail, and, for a service without the network,
/// any socket but a local one.
pub fn refusing(network: bool) -> Result<BpfProgram, seccompiler::BackendError> {
    let mut rules: BTreeMap<i64, Vec<SeccompRule>> =
        REFUSED.iter().map(|&call| (call, Vec::new())).collect();
    if !network {
        let other = SeccompCondition::new(
            0,
            SeccompCmpArgLen::Dword,
            SeccompCmpOp::Ne,
            libc::AF_UNIX as u64,
        )?;
        rules.insert(libc::SYS_socket, vec![SeccompRule::new(vec![other])?]);
    }
    let arch: TargetArch = std::env::consts::ARCH.try_into()?;
    SeccompFilter::new(
        rules,
        SeccompAction::Allow,
        SeccompAction::Errno(libc::EPERM as u32),
        arch,
    )?
    .try_into()
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_filters_compile() {
        assert_eq!(super::programs(false).unwrap().len(), 2);
        assert_eq!(super::programs(true).unwrap().len(), 1);
        assert!(!super::refusing(true).unwrap().is_empty());
        assert!(!super::refusing(false).unwrap().is_empty());
    }
}
