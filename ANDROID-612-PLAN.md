# Minimal Android 6.12 port

Base: `origin/main` at `0b632da7a13b8b7f8f5f8e0c6bbadf478ca8e15b`.
Reference: `android` at `b57764827e332068d6f882051f17f31076c0733d`.
Risk: High (socket ownership, namespace lifecycle, privileged startup).

## Goal and scope

Build honk-core for rooted ARM64 Android using NDK r29 / Bionic, keeping the
upstream 6.12 kernel floor and TCX/EXT/daens architecture. Reuse Android-specific
runtime fixes, without the old branch's 6.6 verifier rewrites, handcrafted
routing-descriptor BTF, 6.1/6.6 gates or socket_assign replacement datapath.
Enable explicitly configured hotspot LAN interfaces through upstream LAN hooks.
No BoxProxy, APK, Magisk service, SELinux changes or replacement of netd hooks.

## Trigger and source paths

- `crates/honk-core/src/ebpf/real/mod.rs` gates the real backend on Linux only.
  The same target guards in socket/DNS/observation paths leave Android on inert
  implementations; retain Linux behavior while enabling the Android ABI.
- `lib.rs::instance_lock` uses `/run/honk-core.lock`; Android needs a private
  runtime directory and reload must resolve the same inode.
- `ebpf/real/attach.rs::load` attaches five root-cgroup identity programs.
  Android netd can hold these hooks exclusively, and rewrite SO_MARK on connect.
  Reuse native SOCKET_IDENTITY registration for honk-owned sockets before I/O,
  plus the small Android-gated WAN own-PID bypass. Keep required sock_ops proof.
- `lib.rs::prepare_nfqueue_startup` probes nftables/NFQUEUE before starting.
  Android must disable the queue before probing even if explicitly requested.
- `daens.rs::setup_dae0_interface` writes host forwarding/buffer ceilings;
  `ebpf/real/interface_state.rs::claim` schedules host RA/rp_filter writes.
  Android preserves these and only configures owned dae0/daens state.
- `ingress.rs::do_tproxy_lan_ingress` already has an NFQUEUE-disabled path.
  Reuse it rather than introducing a new UDP state machine. Fragmented LAN
  UDP53 requiring queue/reassembly remains fail-closed, as upstream specifies.

## Coexistence and sysctl decisions

The sing-ebpf reference first tries multi attach, but also contains a legacy
netd placeholder takeover/restore path. Multi cannot override an existing
exclusive owner. Do not import takeover or convert system hook modes. Upstream
Aya BPF_LINK_CREATE with flags=0 already provides link-based multi semantics
for required sock_ops; preserve it and refuse exclusive conflicts.

Android has the kernel sysctl interface at `/proc/sys/net/...`; a missing sysctl
executable does not imply missing tunables. honk already writes procfs first.
Use direct writes in owned namespaces/interfaces, with no Android subprocess
fallback on failure. Android tethering owns host forwarding, NAT, DHCP and RA.
Do not write arbitrary `/proc/net` files or automate netd/offload settings.

## Hotspot support contract

Accept explicit `lan_interface` configuration and reuse upstream TCP, UDP and
DNS interception. Keep pname and nonzero direct-mark configuration rejected
because system identity capture is not installed. Startup and reload share
admission. Do not claim that NFQUEUE-disabled behavior is equivalent to the
held-packet path, or that vendor tethering acceleration traverses TC.

Document hotspot offload, client DNS to Android's local DNS proxy, IPv6 and
real device lifecycle as validation requirements. No automatic hotspot creation,
NAT/firewall rewriting, offload disabling or Android egress selection is added.

## Planned commits

1. Add the NDK build scripts and an android-6.12 push workflow using same-revision
   objects, ELF/checksum packaging and the complete upstream 6.12 VM gate.
2. Enable Android runtime/socket support, private locking, running-kernel BTF,
   host-sysctl preservation and no-NFQUEUE startup.
3. Register owned sockets without replacing netd hooks and retain the upstream
   kernel program shape except the Android ownership flag and bypass.
4. Cover Android admission, no-NFQUEUE LAN behavior and socket ownership through
   remote tests; document operational requirements and unverified boundaries.

Keep behavior changes separate where practical; do not commit temporary
intermediate combinations that cannot build. Commits are unsigned. Push only
the new branch; leave android, main and existing untracked artifacts intact.

## Impact inventory

| Contract | Consumers / disposition |
| --- | --- |
| NDK ABI | core sockets, DNS UDP batching/audit, outbound probes: enable Android guards and reuse tested constants |
| Instance ownership | daemon and reload CLI: same private descriptor-owned lock; preserve Linux path |
| Socket identity | outbound util, core listeners/bootstrap/audit, real loader, egress: reuse registration and join lifetime |
| Runtime admission | startup and full reload: reject unsupported pname/marks; permit explicit LAN |
| NFQUEUE | config defaults, startup preflight, runtime listeners: Android disabled; Linux unchanged |
| Host tuning | daemon startup, dae0 setup, interface watcher: preserve Android host tunables; owned daens stays strict |
| Kernel/map ABI | upstream shared types, maps, route compiler: unchanged except new read-only Android ownership global |
| Tests/CI | native tests remote only; complete upstream 6.12 VM plus Android-profile ownership/LAN tests |
| Docs | EN/Simplified/Traditional Android runbooks, global reference, changelog fragment |

## Proof and review

Independent review found that `marked_http::Client::new` at the base revision
selects the Android JVM-backed verifier for standalone HTTPS downloads. Add an
Android-only system-PEM/WebPKI path; retain the existing Linux verifier, normal
chain/hostname checks and explicit CA environment overrides. Exercise the actual
Android configuration helper in isolated child processes for file and hashed
directory stores, trusted chains, wrong names, unrelated roots and empty stores.
Consumers (subscriptions, geodata and UI downloads) converge at this client and
need no separate verifier. Run the regression remotely with the core suite.

No local Cargo/Rust/NDK builds. Local shell syntax, formatting, workflow/static
checks are permitted. Remote CI builds NDK and eBPF, validates .BTF and ELF,
checks byte-identical embedded objects, runs affected config/core/outbound tests
and the full isolated upstream 6.12 VM gate. Test each new behavior with a
failing baseline/ablation or explicitly record missing evidence.

Independent plan review precedes implementation; independent final review covers
negative space, failure direction, socket FD/map lifetime and Linux behavior.
No throughput improvement is claimed. Existing device evidence is on 6.6.118
and cannot validate this 6.12-only branch; require an eligible Android device
for real hotspot TCP/UDP/DNS, offload, IPv6, reload and cleanup certification.
