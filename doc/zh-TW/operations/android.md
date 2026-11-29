# Linux 6.12+ 的 Root Android

`android-6.12` 使用 NDK r29 / Bionic 建置 ARM64、API 29+ 執行檔，保留上游
TCX、編譯路由、socket storage 及自有 `dae0` / `daens`。不帶舊 `android`
分支的 6.6 verifier 適配，不整合 BoxProxy。

核心版本不是充分條件：還需 TCX、BPF EXT、socket storage、cgroup v2 sock_ops、
網路命名空間、透明 socket 及 `/sys/kernel/btf/vmlinux`。Android 不接受外部 BTF
取代目前核心匯出的 BTF。缺少必要能力會拒絕啟動；root 本身不能繞過所有系統政策。

## 建置與啟動

推送分支會執行[獨立工作流程](../../../.github/workflows/android-6.12.yml)。
下載 `honk-android-612-arm64`，解壓縮至 `/data/adb/honk/`，核對 `SHA256SUMS`，
編輯 `config.dae`。`BUILD_INFO` 記錄原始碼提交、NDK、API 及功能；內嵌 eBPF 來自
同次工作流程。不需要本機編譯。

[config.android.dae](../../../config.android.dae) 是僅直連的基本檢查設定。
將 `wan_interface` 改為實際出口，`wlan0` 只是範例。測試代理前先新增節點、群組，
並在路由中選中代理群組。以 root 前景啟動：

```sh
cd /data/adb/honk
./honk-core --config config.dae
```

預設鎖定檔為 `/data/adb/honk/run/honk-core.lock`，執行目錄權限為 0700。
`HONK_RUNTIME_DIR` 可指定另一絕對路徑的私有目錄；常駐程式與 reload 命令須一致。
取代執行檔前正常結束，不並行執行真實執行個體，不透過刪除持久 allocator pin 修復啟動。
未設定 `SSL_CERT_FILE` / `SSL_CERT_DIR` 時尋找 Conscrypt / 系統 CA 目錄。
HTTPS 下載直接讀取這些 PEM 根憑證並驗證憑證鏈與主機名稱，無需 JVM；沒有可用根憑證時拒絕下載。
管理 API 需明確設定，綁定回環並設定驗證。

## netd 與核心參數

不卸載、轉換或取代 netd 掛載。基於 link 的 cgroup 掛載已有多程式語義，但無法加入
舊式獨占槽。Android 跳過五個用戶端身分 hook，在 I/O 前把 honk 自有 socket 登記到
原生 socket storage，避免 netd 重寫 SO_MARK 後自我攔截。必要的被動 TCP sock_ops
仍保留；被獨占則拒絕啟動。啟動及 reload 均拒絕 `pname` 路由及非零 direct 規則 mark。

沒有 `sysctl` 命令不代表沒有 `/proc/sys/net/...`。honk 直接寫入自有命名空間、
介面的 procfs，必要寫入失敗會回報錯誤。`/proc/net` 不是替代設定介面。
即使 `auto_config_kernel_parameter: true`，也保留主機轉送、緩衝區上限、
WAN `accept_ra` 及 LAN `rp_filter`。轉送、NAT、DHCP、RA 由 Android 熱點管理。

Android 預設關閉 NFQUEUE，明確要求 `true` 也在 nftables / NFQUEUE 探測前關閉。
Linux 預設值及佇列實作保留。普通 LAN TCP / UDP 使用上游無 NFQUEUE 路徑。
需要控制器或 raw group 接收的 LAN UDP/53 分片在佇列未就緒時捨棄；
原生 `direct(must)` 行為保留。依需求使用較小 DNS 回應或 TCP 回退；不實作 DNS 分片重組。

## 實驗性熱點 LAN

先從 Android 開啟熱點，確認實際軟體介面（例如 `ap0`、橋接器或 USB 共用介面），
再設定 `lan_interface`。介面名稱因裝置而異。介面不存在或無法掛載時產生
`interface_binding` 降級，啟動成功不證明攔截成功。既有 watcher 處理普通介面消失、
重建；修改設定中的介面名稱仍需重啟。

支援經過所設軟體 TC hook 的流量。廠商硬體、韌體或 netd 熱點 BPF 加速可能繞過它們。
不自動關閉加速或修改其他程式，不能只憑啟動成功聲稱所有熱點流量已代理。

主機須允許 `dae0` 到 LAN 的回覆轉送，使用 IPv6 時也需其轉送。
全域及介面 `rp_filter`、Android 政策路由可能阻斷回覆，honk 保留這些設定。
用戶端向手機本機 DNS 代理發出的未分片 53 連接埠請求，仍經過 LAN TC 時受 honk DNS
政策處理。加速後的 DNS、netd DNS 轉送、電信業者 IPv6 均需實機驗證。

## 部署前的證據

工作流程檢查 NDK ELF、內嵌物件、封裝一致性、Linux 使用者空間測試及完整隔離 6.12 VM
測試，包括無 NFQUEUE LAN 及 Android socket 身分模式。Linux VM 不證明 Android、
netd 或 SELinux 行為，舊的 6.6 實機結果也不證明本分支。

在 6.12+ Root Android 上先測本機 TCP、UDP、DNS，再用獨立熱點用戶端及真實代理
群組驗證 TCP、UDP 回覆、外部及手機 DNS、IPv4 / IPv6、reload、熱點關閉重開及正常清理。
觀察選中群組及代理端流量，不能只看請求成功或直連回退。核對 netd 掛載及主機 sysctl
未變。保持 SELinux 不變，明確記錄加速及 DNS 分片限制。
