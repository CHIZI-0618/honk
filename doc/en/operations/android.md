# Rooted Android on Linux 6.12+

The `android-6.12` branch builds ARM64 Android API 29+ binaries with NDK r29
and Bionic. It retains upstream TCX, compiled routing, socket storage and
the owned `dae0`/`daens` namespace. It does not include the older `android`
branch's 6.6 verifier adaptations or BoxProxy integration.

Kernel version alone is insufficient: the device must permit TCX, BPF EXT,
socket storage, cgroup v2 sock_ops, network namespaces, transparent sockets
and access to running-kernel BTF at `/sys/kernel/btf/vmlinux`. Android does not
accept a detached operator-supplied BTF blob. Startup refuses missing required
capabilities. Root does not override every Android policy restriction.

## Build and start

Pushes to `android-6.12` run [the branch workflow](../../../.github/workflows/android-6.12.yml).
Download `honk-android-612-arm64`, unpack it under `/data/adb/honk/`, verify
`SHA256SUMS` and edit `config.dae`. The package records its source revision,
NDK, API and features in `BUILD_INFO`; its eBPF object is embedded from the
same workflow run. No local compilation is needed.

Use [config.android.dae](../../../config.android.dae) as a direct-only smoke
configuration. Set `wan_interface` to the actual uplink; `wlan0` is only an
example. Add proxy nodes/groups and select them in routing before testing
proxy behavior. Start in the foreground as root:

```sh
cd /data/adb/honk
./honk-core --config config.dae
```

The default instance lock is `/data/adb/honk/run/honk-core.lock`. The runtime
directory is private (0700). `HONK_RUNTIME_DIR` selects another absolute
private directory; use the same value for the daemon and reload command.
Stop gracefully before replacing the binary. Do not run parallel real
instances or delete persistent allocator pins to fix a startup failure.

Android CA discovery uses the Conscrypt/system certificate directory unless
`SSL_CERT_FILE` or `SSL_CERT_DIR` is already set. HTTPS downloads load these PEM
roots directly with standard chain and hostname verification; no JVM is required,
and an empty usable CA store fails closed. API listeners remain disabled
until configured; bind administration to loopback and configure authentication.

## netd and kernel parameters

No netd hook is detached, converted or replaced. Link-based cgroup attachment
already has multi-program semantics; it cannot join a legacy exclusive slot.
The five client-identity hooks are omitted on Android. honk registers its own
sockets in native socket storage before network I/O so netd's SO_MARK rewrite
does not cause self-interception. The required passive TCP sock_ops link
remains; an exclusive owner causes startup refusal. `pname` routing and nonzero
direct rule marks are rejected at startup and reload.

Android has sysctl interfaces under `/proc/sys/net/...` even without a `sysctl`
executable. honk writes procfs directly for its owned namespace/interfaces;
a failed required write is fatal. `/proc/net` is not a replacement configuration
API. honk preserves host forwarding, buffer ceilings, WAN `accept_ra` and LAN
`rp_filter`, even with `auto_config_kernel_parameter: true`. Android tethering
must provide forwarding, NAT, DHCP and RA; honk does not configure them.

NFQUEUE defaults off on Android. Even explicit `true` is disabled before any
nftables/NFQUEUE probe. Linux defaults and its queue implementation stay intact.
The ordinary no-NFQUEUE LAN TCP/UDP path is retained. Fragmented LAN UDP/53
requiring controller/raw delivery drops without a ready queue; native
`direct(must)` keeps its existing semantics. Prefer small DNS responses/TCP
fallback where appropriate; this branch does not implement DNS fragment reassembly.

## Experimental hotspot LAN

Enable tethering through Android, identify its actual software-facing interface
(for example `ap0`, a bridge, or a USB tether interface), then set `lan_interface`
to that interface. Interface names are device-specific; an absent or unattachable
interface produces an `interface_binding` degradation rather than making startup
proof of interception. The existing watcher handles ordinary disappearance and
recreation. Restart honk after changing configured interface names.

Hotspot support targets packets that traverse the configured software TC hooks.
Vendor hardware/firmware offload or netd tethering BPF acceleration may bypass
them. This branch does not disable offload or change foreign programs. Do not
claim all hotspot traffic is proxied merely because honk starts.

The host must forward replies between `dae0` and the LAN, including IPv6 when
used. Host/global/per-interface `rp_filter` and Android policy routing may reject
the reply path; honk deliberately preserves those settings. Hotspot clients often
send DNS to Android's local DNS proxy: non-fragmented port 53 still traversing
LAN TC is subject to honk DNS policy. Offloaded DNS, netd DNS forwarding and
carrier-specific IPv6 need device validation.

## Evidence required before deployment

The workflow checks NDK ELF/embedded-object/package consistency, Linux userspace
tests and the complete isolated 6.12 VM gate, including no-NFQUEUE LAN and an
Android socket-ownership profile. A Linux VM is not Android/netd/SELinux evidence.
Existing 6.6 device results do not validate this branch.

On a rooted 6.12+ Android device verify device-local TCP/UDP/DNS, then a separate
hotspot client using a real proxy group: TCP, UDP replies, DNS to both an external
server and the phone, IPv4/IPv6, reload, hotspot off/on and graceful cleanup.
Observe the selected group and proxy-side traffic, not only successful requests
or direct fallback. Check that netd-owned hooks and host sysctls are unchanged.
Keep SELinux unchanged. Report offload and fragmented-DNS limitations explicitly.
