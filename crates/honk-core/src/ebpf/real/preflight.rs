//! Android prerequisite checks that run before network state is changed.

#[cfg(target_os = "android")]
use std::io;
#[cfg(target_os = "android")]
use std::os::fd::{AsRawFd as _, OwnedFd};

#[cfg(target_os = "android")]
use anyhow::Context as _;
use aya_obj::generated::BPF_F_ALLOW_MULTI;
#[cfg(target_os = "android")]
use aya_obj::generated::{bpf_attach_type, bpf_attr, bpf_cmd};

#[cfg(target_os = "android")]
use super::syscall::bpf_syscall;

pub(super) fn diagnostic_object(object: &[u8], btf: &aya::Btf) -> anyhow::Result<aya::Ebpf> {
    super::layout::validate_object(object)?;
    let param = honk_ebpf_common::DaeParam {
        has_bpf_get_current_task: 0,
        tcp_daens_netns_id: 0,
        control_plane_pid: std::process::id(),
        ..Default::default()
    };
    Ok(aya::EbpfLoader::new()
        .btf(btf)
        .verifier_log_level(aya::VerifierLogLevel::VERBOSE | aya::VerifierLogLevel::STATS)
        .override_global("PARAM", &param, true)
        .override_global("ANDROID_SOCKET_OWNERSHIP", &1u8, true)
        .override_global("IPV6_SOCKETS_AVAILABLE", &1u8, true)
        .load(object)?)
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct CgroupHookState {
    flags: u32,
    program_ids: Vec<u32>,
}

fn cgroup_hook_coexists(state: &CgroupHookState) -> bool {
    state.program_ids.is_empty() || state.flags & BPF_F_ALLOW_MULTI != 0
}

#[cfg(target_os = "android")]
fn query_cgroup_hook(
    cgroup: &OwnedFd,
    name: &'static str,
    attach_type: u32,
) -> anyhow::Result<CgroupHookState> {
    const INITIAL_CAPACITY: usize = 64;
    let mut capacity = INITIAL_CAPACITY;
    for attempt in 0..2 {
        let mut program_ids = vec![0u32; capacity];
        let mut attr: bpf_attr = unsafe { core::mem::zeroed() };
        attr.query.__bindgen_anon_1.target_fd = cgroup.as_raw_fd() as u32;
        attr.query.attach_type = attach_type;
        attr.query.__bindgen_anon_2.prog_cnt = capacity as u32;
        attr.query.prog_ids = program_ids.as_mut_ptr() as u64;
        let result = unsafe { bpf_syscall(bpf_cmd::BPF_PROG_QUERY as _, &mut attr) };
        let count = unsafe { attr.query.__bindgen_anon_2.prog_cnt } as usize;
        match result {
            Ok(_) => {
                program_ids.truncate(count);
                return Ok(CgroupHookState {
                    flags: unsafe { attr.query.attach_flags },
                    program_ids,
                });
            }
            Err(code)
                if code == libc::ENOSPC as std::ffi::c_long && attempt == 0 && count > capacity =>
            {
                capacity = count;
            }
            Err(code) => {
                return Err(io::Error::from_raw_os_error(code as i32))
                    .with_context(|| format!("query root cgroup hook {name}"));
            }
        }
    }
    unreachable!("the second cgroup query attempt returns")
}

#[cfg(target_os = "android")]
fn open_root_cgroup() -> anyhow::Result<OwnedFd> {
    let path = super::detect_cgroup_path().context("discover Android cgroup v2 mount")?;
    let cgroup =
        std::fs::File::open(&path).with_context(|| format!("open Android root cgroup {path}"))?;
    Ok(cgroup.into())
}

#[cfg(target_os = "android")]
fn require_cgroup_coexistence() -> anyhow::Result<()> {
    let cgroup = open_root_cgroup()?;
    let state = query_cgroup_hook(
        &cgroup,
        "sock_ops",
        bpf_attach_type::BPF_CGROUP_SOCK_OPS as u32,
    )?;
    anyhow::ensure!(
        cgroup_hook_coexists(&state),
        "Android root cgroup sock_ops is exclusive (flags=0x{:x}, programs={:?}); honk will not detach or replace it",
        state.flags,
        state.program_ids
    );
    Ok(())
}

/// Validate the Android kernel and externally owned integration points without
/// creating a link, route, namespace, pin, qdisc, filter, or attachment.
#[cfg(target_os = "android")]
pub(crate) fn run(object: &[u8], bypass_mark: u32) -> anyhow::Result<()> {
    let version = super::kernel_version().context("cannot determine Android kernel version")?;
    anyhow::ensure!(
        version >= (6, 12, 0),
        "Android requires kernel 6.12 or newer (running {}.{}.{})",
        version.0,
        version.1,
        version.2
    );
    super::layout::validate_object(object).context("validate embedded eBPF object")?;
    let (_, kernel_btf) = super::btf::load_kernel().context("load exact running-kernel BTF")?;
    let bpf = diagnostic_object(object, &kernel_btf)
        .context("relocate Android eBPF object against running-kernel BTF")?;
    require_cgroup_coexistence()?;
    super::bindings::require_tcx().context("Android TCX prerequisite")?;
    super::socket_registration::check_round_trip(
        bpf.map("SOCKET_IDENTITY")
            .context("SOCKET_IDENTITY unavailable")?,
        bypass_mark,
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_and_multi_cgroup_hooks_are_safe_to_join() {
        assert!(cgroup_hook_coexists(&CgroupHookState {
            flags: 0,
            program_ids: Vec::new(),
        }));
        assert!(cgroup_hook_coexists(&CgroupHookState {
            flags: BPF_F_ALLOW_MULTI,
            program_ids: vec![7, 9],
        }));
    }

    #[test]
    fn an_existing_exclusive_hook_is_never_rewritten() {
        assert!(!cgroup_hook_coexists(&CgroupHookState {
            flags: 0,
            program_ids: vec![42],
        }));
        assert!(!cgroup_hook_coexists(&CgroupHookState {
            flags: aya_obj::generated::BPF_F_ALLOW_OVERRIDE,
            program_ids: vec![43],
        }));
    }
}
