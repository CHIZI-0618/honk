# Linux 6.12+ 的 Root Android

`android-6.12` 使用 NDK r29 / Bionic 构建 ARM64、API 29+ 二进制，保留上游
TCX、编译路由、socket storage 和自有 `dae0` / `daens`。不带旧 `android`
分支的 6.6 verifier 适配，不集成 BoxProxy。

内核版本不是充分条件：还需 TCX、BPF EXT、socket storage、cgroup v2 sock_ops、
网络命名空间、透明 socket 及 `/sys/kernel/btf/vmlinux`。Android 不接受外部 BTF
替代当前内核导出的 BTF。缺少必需能力会拒绝启动；root 本身不能绕过所有系统策略。

## 构建与启动

推送分支会运行[独立工作流](../../../.github/workflows/android-6.12.yml)。
下载 `honk-android-612-arm64`，解压到 `/data/adb/honk/`，核对 `SHA256SUMS`，
编辑 `config.dae`。`BUILD_INFO` 记录源码提交、NDK、API 和功能；内嵌 eBPF 来自
同次工作流。不需要本机编译。

[config.android.dae](../../../config.android.dae) 是仅直连的冒烟配置。
将 `wan_interface` 改为实际出口，`wlan0` 只是示例。测试代理前先添加节点、分组，
并在路由中选中代理分组。以 root 前台启动：

```sh
cd /data/adb/honk
./honk-core --config config.dae
```

默认锁文件为 `/data/adb/honk/run/honk-core.lock`，运行目录权限为 0700。
`HONK_RUNTIME_DIR` 可指定另一绝对路径的私有目录；守护进程与 reload 命令必须一致。
替换二进制前正常退出，不并行运行真实实例，不通过删除持久 allocator pin 修复启动。
未设置 `SSL_CERT_FILE` / `SSL_CERT_DIR` 时发现 Conscrypt / 系统 CA 目录。
HTTPS 下载直接读取这些 PEM 根证书并验证证书链和主机名，无需 JVM；没有可用根证书时拒绝下载。
管理 API 需显式配置，绑定回环并配置认证。

## netd 与内核参数

不卸载、转换或替换 netd 挂载。基于 link 的 cgroup 挂载已有多程序语义，但无法加入
旧式独占槽。Android 跳过五个客户端身份 hook，在 I/O 前把 honk 自有 socket 登记到
原生 socket storage，避免 netd 重写 SO_MARK 后自我拦截。必需的被动 TCP sock_ops
仍保留；被独占则拒绝启动。启动和 reload 均拒绝 `pname` 路由及非零 direct 规则 mark。

没有 `sysctl` 命令不代表没有 `/proc/sys/net/...`。honk 直接写入自有命名空间、
接口的 procfs，必需写入失败会报错。`/proc/net` 不是替代配置接口。
即使 `auto_config_kernel_parameter: true`，也保留宿主转发、缓冲区上限、
WAN `accept_ra` 和 LAN `rp_filter`。转发、NAT、DHCP、RA 由 Android 热点管理。

Android 默认关闭 NFQUEUE，显式请求 `true` 也在 nftables / NFQUEUE 探测前关闭。
Linux 默认值和队列实现保留。普通 LAN TCP / UDP 使用上游无 NFQUEUE 路径。
需要控制器或 raw group 接收的 LAN UDP/53 分片在队列不就绪时丢弃；
原生 `direct(must)` 行为保留。按需采用较小 DNS 响应或 TCP 回退；不实现 DNS 分片重组。

## 实验性热点 LAN

先从 Android 开启热点，确认实际软件接口（例如 `ap0`、桥或 USB 共享接口），
再配置 `lan_interface`。接口名因设备而异。接口不存在或无法挂载时产生
`interface_binding` 降级，启动成功不证明拦截成功。已有 watcher 处理普通接口消失、
重建；修改配置中的接口名仍需重启。

支持经过所配软件 TC hook 的流量。厂商硬件、固件或 netd 热点 BPF 加速可能绕过它们。
不自动关闭加速或修改其他程序，不能只凭启动成功声称所有热点流量已代理。

宿主须允许 `dae0` 到 LAN 的回复转发，使用 IPv6 时也需其转发。
全局及接口 `rp_filter`、Android 策略路由可能阻断回复，honk 保留这些设置。
客户端向手机本地 DNS 代理发出的未分片 53 端口请求，仍经过 LAN TC 时受 honk DNS
策略处理。加速后的 DNS、netd DNS 转发、运营商 IPv6 均需真机验证。

## 部署前的证据

工作流检查 NDK ELF、内嵌对象、打包一致性、Linux 用户态测试及完整隔离 6.12 VM
测试，包括无 NFQUEUE LAN 和 Android socket 身份模式。Linux VM 不证明 Android、
netd 或 SELinux 行为，旧的 6.6 真机结果也不证明本分支。

在 6.12+ Root Android 上先测本机 TCP、UDP、DNS，再用独立热点客户端和真实代理
分组验证 TCP、UDP 回复、外部与手机 DNS、IPv4 / IPv6、reload、热点关闭重开及正常清理。
观察选中分组和代理端流量，不能只看请求成功或直连回退。核对 netd 挂载及宿主 sysctl
未变。保持 SELinux 不变，明确记录加速和 DNS 分片限制。
