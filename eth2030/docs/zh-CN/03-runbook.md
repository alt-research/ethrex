# 03　构建、联调与排障

[返回手册](README.md) · [协议字段](02-protocol.md) · [验收记录](04-evidence.md)

## 1. 选择验证范围

| 目的 | 需要哪些环境 | 成功标志 |
| --- | --- | --- |
| 检查 Rust 客户端 | 本仓库、Rustup、原生编译工具 | 构建、格式、测试和 Clippy 通过 |
| 只验证创世文件 | 上一步生成的两个二进制 | 两条命令输出相同的清单摘要与创世哈希 |
| 跑基线链 | 增加冻结版 Python 共识规范、Lighthouse 和 Go 仓库工具 | 两端身份一致、出块持续推进、epoch 最终确定 |
| 跑预注册与存款 | 再增加测试钱包依赖 `eth-keys` | 看到预注册、消费、重启并检查注册表变化 |
| 核验停机数据 | 一次已结束且无漏块的完整运行目录、EL 二进制与实验 Python 环境 | `audit.json` 验证父子关系、采样哈希和交易回执 |

命令按 macOS 或 Linux 的 Bash / Zsh 书写，已在 Apple Silicon 本机验证。**工作目录从新仓库根目录进入一次 `eth2030/`，后续命令均在这个目录下执行。** 它与同级的 Go 项目名称相近，先确认 `pwd`。

## 2. 构建并检查 Rust 客户端

需要 Rustup 和可工作的本机 C/C++、链接器、Clang/libclang 环境。原生依赖包含 RocksDB 和 KZG。初次构建要获取 crates 与锁定 Git 依赖。使用[产品工具链文件](../../rust-toolchain.toml)指定的 `nightly-2026-12-04`，在上游仓库根目录运行 Cargo 会选中另一个工作区。

```sh
cd eth2030
pwd
git rev-parse HEAD
rustup show active-toolchain
cargo fmt --check
cargo build --locked
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
target/debug/eth2030-ethrex --version
target/debug/orbit-genesis --help
```

本次版本有 7 个自动测试，包含 1 个上游启动器测试、5 个 D04 测试和 1 个独立进程隔离测试。各个目标单独报告测试数，部分目标显示 0 属正常现象。按需单独运行以下用例。

```sh
cargo test --locked --test d04 manifest_corpus
cargo test --locked --test d04 build_import_drain
cargo test --locked --test d04 authenticated_payload_round_trip
cargo test --locked --test isolation
```

## 3. 不启动共识端的创世自检

以下使用固定时间和重复字节组成的测试根，仅用于验证创世工具和文件加载。`mktemp` 创建父目录，工具自己创建尚不存在的 `network` 子目录。

```sh
tmp=$(mktemp -d)
root_hex=$(python3 -c 'print("0x" + "22" * 32)')
target/debug/orbit-genesis --output "$tmp/network" \
  --genesis-time 1770000000 --genesis-validators-root "$root_hex"
target/debug/eth2030-ethrex --check-orbit \
  --network "$tmp/network/genesis.json" \
  --orbit-manifest "$tmp/network/orbit.json"
```

在本手册的基准版本、默认参数且没有 `--fund` 时，应得到以下结果。

| 输出 | 期望值 |
| --- | --- |
| Chain ID | `31580` |
| Manifest digest | `df6bdfdc70af60952ee0b9df323ee3e9c882388be0e4c35c274d6f45dd6583b1` |
| EL genesis hash | `0xbea7626f22f6ff7ca6e71583129531c7b8d9ace3064ca768f9098cbd91fc8f13` |

`--check-orbit` 校验后退出，不启动 Engine、数据库服务或出块。联调时使用真实注册表计算的 GVR 和本次创世时间，每次得到不同哈希。

## 4. 三端联调前检查

实验脚本直接导入相邻 Go 仓库的 Python 工具。Rust 节点本身不启动 Go 客户端。每个实验使用全新的临时测试身份和本地回环端口。请使用普通用户执行，确保可在 `~/.cache/eth2030` 写入文件。

| 依赖 | 本次复现的参考 |
| --- | --- |
| 共识规范 | `fcf6be6872e91266d3b3d73228f8ffb652668c17`，受跟踪文件应保持干净 |
| Python | 本机为 CPython 3.14.7，已安装生成的 minimal PQ、Heze 模块，以及 `py_lean_pq`、`eth_utils`、`rlp` |
| 实验工具 | `eth2030-orbit-default/tools/orbit`，原始提交 `4be54064` 与复现提交 `73c8a9b0` 的该目录 Git tree 相同 |
| Lighthouse | `v8.4.0-rc.0-1658d7d`，包含 `orbit-validator` 和 `--experimental-orbit-config` |
| 辅助工具 | 生命周期实验用 `uv` 将 `eth-keys==0.7.0` 安装到隔离目录 |

下面是已验证的本机布局。其他机器需要替换 `spec`、`lab`、`lighthouse` 和 `python_bin`。脚本会校验规范仓库的提交，导入 Python 包则依赖解释器环境，两个检查都要做。若从空白机器开始，先在[冻结规范仓库](https://github.com/ethereum/consensus-specs/tree/fcf6be6872e91266d3b3d73228f8ffb652668c17)按该版本的构建说明生成对应模块，并准备带 Orbit 功能的 Lighthouse 构建。本仓库未打包这些外部产物。

```sh
spec="$HOME/.cache/eth2030/orbit-d01-20261211/repo-head"
python_bin="$spec/.venv/bin/python"
lab="$(cd ../../eth2030-orbit-default/tools/orbit && pwd)"
lighthouse="$(cd ../../lighthouse-orbit-default && pwd)/target/debug/lighthouse"
git -C "$spec" rev-parse HEAD
git -C "$spec" status --porcelain --untracked-files=no
git -C "$lab" rev-parse HEAD:tools/orbit
"$lighthouse" --version
"$lighthouse" orbit-validator generate --help
"$python_bin" -B -c 'import py_lean_pq, eth_consensus_specs.pq.minimal, eth_consensus_specs.heze.minimal, eth_utils, rlp'
```

实验工具目录的参考 tree 为 `78ea6da22d99dfb420a89154130db6bfc8f16de6`。`audit.py` 也会间接导入 `py_lean_pq`。使用系统自带 Python 运行重开检查可能导致模块缺失。

## 5. 跑一条新链

两种模式任选其一。脚本将运行目录作为第一行输出。下面用独立日志捕获目录名，避免在多个实验之间选错数据库。保留终端中设置的变量，关闭 Python 的优化模式，确保脚本的断言生效。日志被重定向到文件，命令结束后才会执行下面的取目录和查看结果步骤。

### A. 基线模式

```sh
log_dir=$(mktemp -d)
"$python_bin" -Bu tools/paired.py --spec "$spec" --lab "$lab" \
  --lighthouse "$lighthouse" --slots 36 >"$log_dir/run.log"
run_dir=$(head -n 1 "$log_dir/run.log")
tail -n 3 "$log_dir/run.log"
```

### B. 预注册、存款和重启模式

```sh
log_dir=$(mktemp -d)
deps=$(mktemp -d)
uv pip install --python "$python_bin" --target "$deps" --no-deps eth-keys==0.7.0
PYTHONPATH="$deps" "$python_bin" -Bu tools/paired.py \
  --spec "$spec" --lab "$lab" --lighthouse "$lighthouse" \
  --slots 36 --lifecycle >"$log_dir/run.log"
run_dir=$(head -n 1 "$log_dir/run.log")
tail -n 3 "$log_dir/run.log"
```

如需实时观察，在启动前记下 `log_dir` 的值，在另一终端对该目录下的 `run.log` 使用 `tail -f`。命令正常运行约四分钟。若命令返回非零，先检查运行目录的对应日志，保留失败现场。不要把失败后的下一次重新生成视作原网络恢复。

### 运行过程中应观察到什么

1. `D04 Engine identity verified` 表示脚本对照了两端的创世哈希、公开端口链 ID、认证清单和能力列表。BN 随后还会检查认证端口和公开端口的网络身份。
2. 一个 VC 运行 32 个初始验证者，另准备两名构建者的创世公钥。生命周期模式多生成一名待加入验证者，其签名范围从叶 1 开始。
3. 看到 `preregistered=1` 后，脚本核对新公钥、提款凭据和 VRF 根，再发送 32 测试 ETH 存款。看到 `pending=1` 时还会检查预注册消失、金额正确、两笔交易回执成功。
4. 从 slot 8 开始，满足消费条件后，脚本正常停止 EL，再用同一数据库启动并核对重启前的区块哈希。BN 与初始 VC 保持运行。
5. 36 个时隙结束时，检查最终确定 epoch 大于零，EL 继续出块。还要核对 `validators` 是否从 32 变为 33。脚本退出成功本身不保证注册表一定增长。

`--slots` 允许 1 至 160，生命周期模式至少 12。少于 32 个时隙的实验不检查最终性。启动后约 60 秒内没有初始进度或后续超过约 55 秒没有新时隙，脚本会超时。退出时依次停止本次启动的子进程。

## 6. 停机后核验

只对已停止、预期每个时隙都有区块的单链实验使用以下检查。`run_dir` 来自上一步。该工具会短暂重启 EL，在实验目录写入或更新 `audit.json`，结束时关闭 EL。

```sh
printf '%s\n' "$run_dir"
"$python_bin" -B tools/audit.py "$run_dir" --lab "$lab"
cat "$run_dir/audit.json"
```

重点检查 `canonical_links=36`、`snapshot_count=37`、审计链头与最后一次采样一致。生命周期模式还应有两条成功交易，分别发往 `85b7` 队列与存款合约。审计检查采样所指向的区块是否属于最终规范链，无法从当前数据库独立证明历史上每一条分支都被正确处理。

## 7. 运行目录与恢复边界

| 相对路径 | 含义 | 处理原则 |
| --- | --- | --- |
| `execution/genesis.json`、`execution/orbit.json` | 创世与实验身份 | 保留原始文件，和原数据库一起使用 |
| `el/eth2030-d04-<digest>/chain-31580/` | Ethrex 持久化目录 | 审计传入整个运行目录，脚本自动寻找 `el`。手动启动传 `--datadir <运行目录>/el` |
| `anchor.ssz`、`network/`、`cl/` | 信标锚点、配置与链数据 | 使用同一清单，保留完整状态 |
| `validators/`、`builders/`、`pending/` | 本次实验独立生成的身份 | 私有目录，不提交、不复制到另一条链 |
| `work/`、`pending-work/`、`anchors/` | 签名历史、请求记录和保留锚点 | 保持绑定。禁止用较旧快照覆盖或重新登记相同签名身份 |
| `jwt.hex`、`control.hex` | 本地进程间认证材料 | 不提交、不粘贴到工单 |
| `trace.json`、`audit.json` | 公开状态采样和审计摘要 | 经字段检查后，可作为复现证据 |
| `el.log`、`el-restart.log`、`bn.log`、`vc.log` | 进程日志 | 优先本地查看，分享前去除环境路径和敏感信息 |

EL 可以用相同的创世与数据库重启。VC 的 XMSS 叶子分配与签名历史有额外约束，不能套用数据库回滚流程。这两个脚本不提供既有 VC 灾难恢复、长期密钥轮换或生产级托管。

## 8. 按症状排查

| 观察结果 | 先查 | 处理 |
| --- | --- | --- |
| 找不到 `orbit-genesis` 或 `--orbit-manifest` | 当前目录与二进制路径 | 从产品工作区构建，使用 `target/debug/eth2030-ethrex` |
| `ModuleNotFoundError` | 缺失模块名、`python_bin` 和工具目录 | 先运行环境导入检查。`eth_keys` 单独装入临时目录，`py_lean_pq` 来自参考环境 |
| `EL genesis mismatch` | 两个文件是否出自一次生成，时间和链 ID 是否一致 | 恢复原配对文件，先运行 `--check-orbit` |
| `unsupported D04 chain configuration` | 分叉时间、blob 计划、存款地址等配置 | 对照模板，不能只看创世哈希 |
| `contract bundle mismatch` | 两个 JSON 的原始字节和拼接顺序 | 对照冻结制品检查，避免重新序列化 |
| 无对等节点时持续 `SYNCING` | 同步模式和最新 Engine 回复 | 新私网使用 `--syncmode full`，检查 BN 能否确认准确的父块哈希 |
| `-32602` | 方法版本、参数个数、请求宽度与排序 | 按[接口表](02-protocol.md)核对，空请求类型要省略 |
| EL 收据成功但注册表未变化 | 后继信标块、父载荷状态、预注册和待存款计数 | 先判断处于哪个阶段，再核对提款凭据、VRF 根和到期条件 |
| 重开时链头不符 | 数据根目录、摘要、链 ID、内存模式、运行是否完整 | 使用原目录。目录末级为 `memory` 时会走内存后端。漏块或主动重组实验需换用相应审计规则 |
