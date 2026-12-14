# 02　D04 协议与接口

[返回手册](README.md) · [联调手册](03-runbook.md) · [验收记录](04-evidence.md)

本文以仓库内可执行代码和冻结向量为准。**D04 是一套从创世启用的最小化私网配置。** 地址、所有权域、费用、清单 RPC 和队列标签属于该配置。公开规范提供的通用请求承诺与存款事件规则分别见 [EIP-7685](https://eips.ethereum.org/EIPS/eip-7685) 和 [EIP-6110](https://eips.ethereum.org/EIPS/eip-6110)。

## 1. 网络如何识别自己

[创世工具](../../src/bin/orbit-genesis.rs)同时产生 `genesis.json` 与 `orbit.json`。前者提供 EL 的链规则、区块头和初始账户，后者让 EL、BN 和 VC 共同确认这次实验的身份。两者的用途不同，不能只传一份。

### 固定项与可变项

| 清单字段 | 当前规则 |
| --- | --- |
| `schema` / `lineage` | `eth2030-orbit-manifest-v2` / `orbit-fcf6be68-xmss023-v1` |
| `consensus_revision` | [fcf6be6872e91266d3b3d73228f8ffb652668c17](https://github.com/ethereum/consensus-specs/tree/fcf6be6872e91266d3b3d73228f8ffb652668c17) |
| `crypto_revision` | [c61a17c4349fc810cb3715cf6d7ae71a871da365](https://github.com/leanEthereum/leanVM/tree/c61a17c4349fc810cb3715cf6d7ae71a871da365)，lean-pq 0.23.0-beta.3 |
| `preset` / `slots_per_epoch` / `slot_duration_ms` | `minimal` / 8 / 6000，故每个 epoch 长 48 秒 |
| `chain_id` / `genesis_time` | 链 ID 非零，默认 31580。时间取 Unix 秒，必须为正且转毫秒后不溢出 u64 |
| `genesis_validators_root` / `execution_genesis_hash` | 各 32 字节，非零，使用 `0x` 前缀和小写十六进制。前者简称 GVR |
| `core_size` / `orbit_size` | 工具默认 12 / 4。EL 检查 Core 至少为 1、两者合计至多 16384。联调脚本固定使用 12 / 4 |
| `activation_mode` / `fork_epoch` / `el_timestamp` | `genesis` / 0 / 等于 `genesis_time` |
| `preparation_version` / `fork_version` | `0x00000000` / `0x85580001` |
| `execution_proof.mode` | `disabled` |
| `execution_requests.profile` | `orbit-fcf6be68-sdk023-requests-v1` |
| `execution_requests.contract_lock` | 两份制品原始字节的 SHA-256，见下节 |

[清单实现](../../src/lib.rs)对外层、证明对象和请求对象都使用严格反序列化。未知字段、重复字段、缺项、错误大小写或不同的版本组合都会被拒绝。对接工具应保留收到的原始 JSON 做验证，先读成字典再写回可能掩盖重复键。

### 身份摘要的二进制编码

清单 v2 沿用 v1 身份前缀，并在结尾写入请求配置的专用后缀。直接对 JSON 做哈希会得到不同结果。按下列顺序拼接，`\0` 表示单个零字节，所有 revision 与哈希先从十六进制解码。

| 顺序 | 长度 | 内容 |
| --- | ---: | --- |
| 1 | 26 | ASCII `eth2030/orbit-manifest/v1\0` |
| 2 | 40 | 共识 revision 和密码库 revision，各 20 字节 |
| 3 | 64 | GVR 和 EL 创世区块哈希，各 32 字节 |
| 4 | 64 | 依次写入链 ID、创世秒数、每 epoch 时隙数、时隙毫秒数、Core 容量、Orbit 容量、分叉 epoch、EL 生效时间。每项是小端 u64 |
| 5 | 2 | minimal、genesis 的枚举值均为 0 |
| 6 | 8 | 准备分叉与目标分叉版本，各 4 字节，保持原字节序 |
| 7 | 1 | 证明关闭，值为 0 |
| 8 | 18 | ASCII `orbit-requests-v1\0` |
| 9 | 32 | 合约锁 |

总长 255 字节。对它执行 SHA-256 后以小写十六进制输出，作为数据目录身份。该摘要只用于配置一致性，签名密钥历史和 SSZ 状态根分别独立维护。[首个合法向量](../../tests/manifest-cases.json)的预期摘要为 `a2c8fad03094433caa275139d32b9c1a6fd97d141502e178b2756f3a1d7f00b2`。该向量的链 ID 为 8558，专门用于编码测试。

## 2. 创世和合约锁

工具从 [l1-bal.json](../../../fixtures/genesis/l1-bal.json) 取 Amsterdam 配置，筛选系统合约，安装 D04 队列和标准存款合约，设置 `difficulty = 0`、`nonce = 0`、`slot_number = 0` 与 3000 万 gas 上限。可选资助一个测试账户。EL 校验将传入配置与模板逐项比较，因为区块哈希没有覆盖全部链配置。

存款合约使用地址 `0x00000000219ab540356cbb839cbe05303d7705fa`。构造初始树时，令 `z[0]` 为全零 32 字节，`z[h] = SHA256(z[h-1] || z[h-1])`。对 `h = 1..31`，将结果写入存储槽 `33+h`。三条队列的存储槽 4 写入同一 GVR。合约账户 nonce 为 1，初始余额为 0。校验拒绝在专用验签地址上分配账户。

合约锁将 [runtimes023.json](../../contracts/runtimes023.json) 和 [deposit.json](../../contracts/deposit.json) 的文件字节按此顺序拼接后取 SHA-256。重新排版 JSON 也会改变结果。[Yul 源码](../../contracts/RequestQueue023.yul)和 [Solidity 源码](../../contracts/deposit_contract.sol)供审阅，节点加载的是制品中的 runtime。

```text
faa205198b8c7e80a02ba159429ce91679c19f5f28cadaf9f5f1b3c905bd4043
```

## 3. 从所有权签名到执行请求

### 三种记录

地址列只写最后两个字节，前面均为 18 个零字节。宽度、调用数据长度均以字节计。调用数据是裸记录加 1894 字节签名，无 Solidity 函数选择器。出队时只返回记录。

| 操作 | 地址 | 标签 | 记录布局 | 记录宽度 | 调用数据 | 每块上限 / 费用目标 |
| --- | --- | --- | --- | ---: | ---: | ---: |
| 验证者预注册 | `85b7` | `07` | XMSS 公钥 36 + 提款凭据 32 + VRF 根 36 | 104 | 1998 | 64 / 16 |
| 构建者预注册 | `85b8` | `08` | XMSS 公钥 36 + 提款凭据 32 | 68 | 1962 | 4 / 1 |
| 自愿退出 | `85b9` | `09` | XMSS 公钥 36 | 36 | 1930 | 16 / 4 |

### 绑定关系与验签

```text
D          = Keccak256(UTF8("eth2030 orbit fcf6be68 sdk023 request ownership v1"))
root       = Keccak256(D || chain_id_BE32 || queue_address_BE32 || GVR || record)
message    = root || zero4
call_data  = record || signature
verify_in  = public_key36 || message36 || signature1894
```

`BE32` 表示 32 字节大端编码，地址在左侧补零。使用 Ethereum Keccak-256。Python 标准库的 `sha3_256` 与这里的 Keccak 填充规则不同。合约只接受满足长度、费用、非零公钥和容量条件的调用，自己重算消息后以 `STATICCALL` 调用 `0x00000000000000000000000000000000000085a4`。

预编译按次收取 150000 gas，输入固定为 1966 字节，返回 32 字节布尔值。验签失败返回零，队列随后回退。外层交易还涉及固有 gas、存储和调用开销。150000 不能当成整笔交易所需的 gas 上限。

域中包含链 ID、队列地址、GVR 和记录。改变其中之一会改变签名消息。消息没有绑定付款人 nonce 或 EL 创世哈希，完全相同的有效请求可由另一笔交易再次提交。系统必须分别处理 EL 的有序记录、CL 的重复请求语义和 VC 的一次性签名历史。

### 队列如何进出

| 存储槽 | 用途 |
| --- | --- |
| 0、1 | 累积超额与本块已接收数量 |
| 2、3 | 队首与队尾位置 |
| 4 | 固定 GVR |
| 8 起 | 按固定数量的 32 字节字保存每条记录，尾字屏蔽签名字节 |

- 空 calldata、零付款的普通调用查询当前费用。费用随超额变化。实验中的 1 wei 适用于初始条件。
- 每条队列最多容纳 4096 条未消费记录。系统地址在区块处理末尾按序取出至多本块上限的记录，清理已使用的槽位，更新队首和费用状态。
- 五条构建者记录会在两个区块中分别取出四条和一条。即使后一个块没有用户交易，也需要执行系统出队。
- [执行后端](../../../crates/vm/backends/levm/mod.rs)检查代码是否存在、调用是否成功、输出是否整除记录宽度及是否超限。缺失合约或异常返回应使执行失败。

## 4. Engine API 和请求承诺

| 方法 | 对接时核对什么 |
| --- | --- |
| `eth_chainId`、`eth_getBlockByNumber` | 比较公开 RPC、认证端口和清单中的链 ID 与创世哈希 |
| `engine_exchangeCapabilities` | D04 实例应声明专用的清单方法 |
| `engine_getOrbitManifestV1` | 认证端口，参数 `[]`，返回完整 v2 对象。方法名中的 V1 表示接口版本 |
| `engine_forkchoiceUpdatedV4` | 传入 head、safe、finalized。构建时传属性，单独切换链头时第二个参数传 `null` |
| `engine_getPayloadV6` | 按 `payloadId` 取得 `executionPayload` 和 `executionRequests`。本配置要求载荷含 `slotNumber` 与 `blockAccessList` |
| `engine_newPayloadV5` | 四个参数依次为执行载荷、预期 blob 版本化哈希列表、父信标块根、请求列表。要求 `VALID` 且 `latestValidHash` 精确对应目标块 |

同一类型在列表内只出现一次，编码为单字节标签加该类型所有记录的拼接。空类型省略。D04 使用上游类型 0 至 4 和私有类型 7 至 9。没有配置 Heze 迁移队列 5、6。仅有标签、重复、倒序、未知私有类型或私有记录宽度不符时，当前测试预期参数错误 `-32602`。普通处理路径和单请求 HTTP 快速路径都调用[同一个 D04 检查函数](../../../crates/networking/rpc/engine/payload.rs)。

下面的独立算例在 `eth2030/` 下运行。它只取三条公开的 D04 记录，各一条，不加存款。它演示请求承诺，与联调链上任一具体区块的交易集合无关。

```python
from hashlib import sha256
import json
from pathlib import Path

cases = json.loads(Path("tests/public-sdk023.json").read_text())["cases"]
assert [int(x["tag"]) for x in cases] == [7, 8, 9]
items = [bytes([int(x["tag"])]) + bytes.fromhex(x["record"]) for x in cases]
assert [len(r) for r in items] == [105, 69, 37]
digest = sha256(b"".join(sha256(r).digest() for r in items if len(r) > 1))
assert digest.hexdigest() == "b1b2e4362c24971d0461ee81a07141173914ceba0d9bffa2a02d48d7d7c3875c"
print(digest.hexdigest())
```

[哈希实现](../../../crates/common/types/requests.rs)对每个非空类型分别做 SHA-256，再对按标签排序的摘要拼接做一次 SHA-256。所有类型为空时结果是 `SHA256(b"")`。不要把每条记录单独哈希，也不要把签名、JSON 文本或 RLP 包装加进该计算。

## 5. 存款如何进入信标状态

```mermaid
sequenceDiagram
    participant VC as 待加入密钥
    participant W as 测试钱包
    participant EL as Ethrex
    participant BN as Lighthouse BN
    VC->>W: 已签预注册记录
    W->>EL: 交易 1，调用 85b7
    EL-->>BN: 标签 07 的执行请求
    BN->>BN: 后继块确认父载荷，写入预注册
    W->>EL: 交易 2，调用标准存款合约
    EL-->>BN: DepositEvent 对应的标签 00 请求
    BN->>BN: 核对凭据和 VRF 根，消费预注册
    BN->>BN: 处理待存款，更新注册表
```

D04 把 XMSS 公钥映射为 `zero12 || pubkey36`，把存款的 96 字节签名字段填为 `VRF_root36 || zero60`。真正的所有权签名已经在预注册阶段提交。存款沿用标准 ABI 和存款数据根计算。EL 从存款事件提取 48 字节公钥、32 字节凭据、8 字节小端 Gwei、96 字节签名字段以及 8 字节小端索引，每条共 192 字节。

共识状态中若存在相应的预注册，凭据或 VRF 根不匹配会阻止该路径继续处理。预注册有到期规则，不能把它当作永久授权。注册表增长之后还要检查生效 epoch、规范和最终确定的状态、实际职责与签名历史。自愿退出也要满足活跃状态、最短参与期、未安排退出、无待取余额等共识条件。合约成功只能证明请求在 EL 被接受。
