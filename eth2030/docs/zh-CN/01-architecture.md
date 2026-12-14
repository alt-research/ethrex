# 01　产品定位与架构

[返回手册](README.md) · [协议与接口](02-protocol.md)

## 1. 这条产品线解决什么问题

团队需要验证一个具体问题。保留既有 Lighthouse 共识和验证者实现时，能否替换执行客户端，同时保持签名所有权、交易执行、请求承诺和共识消费的一致性？

Rust 产品线选择在 Ethrex 的 L1 路径上做这件事。它复用交易池、区块构建、LEVM、区块访问列表、存储和 RPC。新增的代码集中在网络身份、验签、系统合约出队和 Engine 接口。这样，测试可以沿着节点实际使用的路径检查结果。上游的执行或证明性能数据不能直接代表这个带 XMSS 验签的版本。

Go 版继续提供既有实现、合约制品、测试向量和实验工具。两套代码可以用同一输入做差分测试。一次兼容性升级应保留旧网络的可复现性，由新配置明确选择新的协议组合。当前没有切换默认客户端或替换既有网络。

## 2. 三个进程各自负责什么

```mermaid
flowchart LR
    Wallet["测试钱包"] -->|"交易与费用"| EL["Ethrex 执行客户端"]
    VC["Lighthouse 验证者客户端"] -->|"提议、投票、PTC 职责"| BN["Lighthouse 信标节点"]
    VC -->|"签名后的预注册请求"| Wallet
    BN -->|"选择链头、要求构建、提交载荷"| EL
    EL -->|"载荷、请求、执行结果"| BN
    EL --> VM["LEVM 与 XMSS 验签"]
    VM --> Q["存款合约与三条 D04 队列"]
    EL --> DB["RocksDB"]
    BN --> State["BeaconState 与检查点"]
```

图中的钱包可以是实验驱动。单独运行 EL 时，钱包和 VC 均不会随之启动。

| 组件 | 拥有的状态和判断 | 出现问题先查哪里 |
| --- | --- | --- |
| EL，执行客户端 | 账户、合约、区块、余额、交易费用、回执、请求哈希、BAL 和规范链数据库 | [节点入口](../../src/main.rs)、[执行后端](../../../crates/vm/backends/levm/mod.rs) |
| BN，信标节点 | 信标状态、父载荷是否完整、请求的共识语义、候选链头及最终确定检查点 | Lighthouse 仓库的 `beacon_node/orbit_runtime/src/engine.rs` 和 `validator_api.rs` |
| VC，验证者客户端 | 实际密钥、签名授权、叶子分配、VRF 范围、值班与已签请求记录 | Lighthouse 的 `beacon_node/orbit_runtime/src/validator_cli.rs` |
| 实验驱动 | 新网络参数、启动顺序、测试交易、采样、停机重开核验 | [paired.py](../../tools/paired.py)、[lifecycle.py](../../tools/lifecycle.py)、[audit.py](../../tools/audit.py) |

EL 对收到的公钥、消息和签名做验证。它不需要知道验证者的签名种子。BN 即使收到了成功的交易回执，也还要根据自己的状态判断预注册是否重复、凭据是否匹配、提议的父载荷是否应被消费。

## 3. 为什么 Core 和 Orbit 可以减少签名数量

普通的聚合签名可以压缩许多投票。冻结版本的 PQ-Orbit 将单个 XMSS 签名随相应数据传播。每个签名为 1,894 字节，若每个活跃验证者都在每个 epoch 投票，带宽、验证时间和区块空间都会成为约束。该方案限制当期参加证明投票的人数，保留较大的提议者候选集合。

以下是[冻结规范的信标链规则](https://github.com/ethereum/consensus-specs/blob/fcf6be6872e91266d3b3d73228f8ffb652668c17/specs/_features/pq/beacon-chain.md)。实测覆盖范围见[验收记录](04-evidence.md)。

| 问题 | 冻结规则 | 在 32 人实验中的含义 |
| --- | --- | --- |
| 谁可以提议区块？ | 对活跃且未被罚没的候选人进行提议者选择 | 未被抽入当期投票集合的人仍可能提议 |
| 谁进入 Core？ | 优先考虑有效余额较高者，同余额时使用种子和索引排序。进入受余额预算限制 | 目标容量 12，实际成员会随资格、余额和预算变化 |
| 谁进入 Orbit？ | 从 Core 之外的合格候选人中无放回抽取，结果按索引排序 | 若 32 人均合格且 Core 满员，剩余 20 人中抽取 4 人 |
| 谁参与当期证明？ | 当期 Core 与 Orbit 的并集 | 满员时有 16 个证明投票席位 |
| 最终性按什么计权？ | 按对应 epoch 的 Core 及时目标票与当前 Core 总有效余额计算 | 无法用 16 个席位的简单多数解释最终性 |
| 轮转者的激励如何调整？ | 相关奖励和惩罚按候选数与实际 Orbit 人数的比值做整数缩放 | 上例中抽中概率为 1/5，相关项目按 5 倍缩放。实际收益受参与、舍入和惩罚影响 |

**举例。** 假设当前 Core 恰有 12 人且余额相等，8 人及时投出合格目标票，余额比例达到三分之二。即使所有 Orbit 成员都投票，只有 7 个等额 Core 成员投票时，仍达不到同一条件。达到这个比例只满足相应的 justified 判断，最终确定还取决于检查点和历史位图。

再检查两个容易写错的细节。第一，更新 Core 时，排序在前的候选人若超过剩余进入预算，后面的候选人不能跳过他先入列。处于 inactivity leak 且 Core 仍有人时，新增进入会冻结。第二，Core 的存储顺序会影响 SSZ 状态根，只比较成员集合可能漏掉共识差异。分叉选择中计入哪些最新消息，另见[冻结的 fork-choice 规则](https://github.com/ethereum/consensus-specs/blob/fcf6be6872e91266d3b3d73228f8ffb652668c17/specs/_features/pq/fork-choice.md)。

## 4. 从启动到提交区块

1. **生成网络身份。** 实验先构造共识验证者注册表，计算创世验证者根 GVR。创世工具把它写入三条队列，构造 EL 创世区块，随后 BN 将 EL 创世哈希写回信标锚点。这样可以避免两端互相等待对方的最终哈希。
2. **隔离执行规则。** [命令行入口](../../src/main.rs)读取清单和创世文件。[上游运行入口](../../../cmd/ethrex/ethrex.rs)先初始化线程池，再运行产品校验。创世哈希计算可能使用 Rayon，顺序错误会触发全局线程池重复初始化。
3. **绑定运行实例。** [Manifest::activate](../../src/lib.rs)安装进程级配置。[初始化代码](../../../cmd/ethrex/initializers.rs)接收校验后的 Genesis 对象。持久化目录附加身份摘要和链 ID。普通 Ethrex 进程没有安装该配置，同链 ID 本身不会开启 D04。
4. **构建载荷。** BN 通过 Engine 告知 EL 父块和构建属性。EL 执行交易、收集存款事件、处理系统队列、构造请求承诺及 BAL。BN 取得执行载荷和请求列表。
5. **验收与选链。** 接收方重新验证载荷。Engine 返回执行结论后，BN 决定采用哪条分支，再通知 EL 更新规范链头。执行成功、成为规范链头、共识最终确定是三个不同的观察点。
6. **应用请求。** 冻结的共识路径在后继信标块确认父载荷为完整载荷时应用相应请求。因而第 1 块交易成功、第 2 个时隙出现预注册记录，符合该时序。

## 5. 工程修改地图

| 修改目标 | 入口 | 需要同时检查 |
| --- | --- | --- |
| Rust 依赖和工具链 | [Cargo.toml](../../Cargo.toml)、[工具链](../../rust-toolchain.toml) | 嵌套工作区锁文件、上游路径依赖、Lighthouse 绑定版本 |
| 创世配置或预部署 | [orbit-genesis.rs](../../src/bin/orbit-genesis.rs)、[lib.rs](../../src/lib.rs) | [Amsterdam 模板](../../../fixtures/genesis/l1-bal.json)、[系统合约表](../../../crates/vm/system_contracts.rs) |
| 预编译可见性和 gas | [orbit.rs](../../../crates/vm/levm/src/orbit.rs)、[precompiles.rs](../../../crates/vm/levm/src/precompiles.rs) | [交易初始化与复用](../../../crates/vm/levm/src/vm.rs)、[内部调用路径](../../../crates/vm/levm/src/opcode_handlers/system.rs) |
| 新请求或队列容量 | [请求类型与哈希](../../../crates/common/types/requests.rs)、[LEVM 系统调用](../../../crates/vm/backends/levm/mod.rs) | 合约字节码、CL 的 SSZ 类型和数量上限、预构建和导入路径 |
| 私有 Engine 接口 | [方法分发](../../../crates/networking/rpc/rpc.rs)、[能力发现](../../../crates/networking/rpc/engine/mod.rs) | [载荷普通与快速处理路径](../../../crates/networking/rpc/engine/payload.rs)、Lighthouse 严格响应解码 |
| 跨客户端验收 | [测试目录](../../tests)、[联调工具](../../tools) | 同一输入下对照状态根、交易回执、BAL 和请求原始字节 |

## 6. 已知架构限制

当前配置通过 `OnceLock` 在单一进程中安装一次。需要同时运行不同网络时，使用独立进程和独立数据目录。修改磁盘上的清单不会热切换验证规则。

EL 使用进程内 SDK 验签，原 Go D04 实现可以使用外部校验进程。两者遇到本地故障时的行为应独立测试。特别要区分签名确实错误与本机无法完成验证。现有正反向量只能覆盖前一类判断。

本产品复用 Ethrex 的服务启动文件。上游变更合入时，需要重跑 CLI、线程池、Engine 快速路径和普通网络隔离测试。合约制品和 SDK 版本的调整应分开评审，以便定位状态根变化的原因。
