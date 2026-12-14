# 04　验收记录与证据

[返回手册](README.md) · [重新运行实验](03-runbook.md) · [后续验收条件](05-roadmap.md)

**验收结论。** 2026 年 12 月 14 日，三条独立的本地网络均运行至 slot 36，EL 高度达到 36，信标链报告 finalized epoch 2。两次生命周期实验都观察到一名待加入者完成预注册和存款，随后注册表条数增加。当前证据支持继续开展跨客户端和共识测试，尚不足以切换默认客户端。

## 1. 每份记录对应什么实验

| 实验 | 初始参与者 | 新身份及存款 | 运行中 EL 重启 | 停机重开 | 原始数据 |
| --- | --- | --- | --- | --- | --- |
| 初始基线 | 32 | 无 | 无 | 36 条父子链接 | [轨迹](../../evidence/2026-12-14/baseline/trace.json) · [审计](../../evidence/2026-12-14/baseline/audit.json) |
| 首次生命周期 | 32 | 一笔预注册、一笔存款 | slot 8 | 36 条父子链接、两笔回执 | [轨迹](../../evidence/2026-12-14/lifecycle/trace.json) · [审计](../../evidence/2026-12-14/lifecycle/audit.json) |
| 文档复现 | 32 | 重新生成身份并提交两笔交易 | slot 8 | 36 条父子链接、两笔回执 | [轨迹](../../evidence/2026-12-14/runbook/trace.json) · [审计](../../evidence/2026-12-14/runbook/audit.json) |

前两次在开发过程中运行，随后用收紧链配置校验后的客户端重新打开。第三次用已提交的 `7635811fe526c12974bbf0ff6293752740bbc2a7` 构建，按手册流程从新创世运行。三次的网络身份、区块哈希和数据库不同，不能拼成高度 108 的连续链。

第三次使用 Lighthouse 自报版本 `v8.4.0-rc.0-1658d7d`。Go 工具仓库当时为 `73c8a9b04b0a03b451c5598eb04a777f6766c0bb`，与初次运行的 `4be54064` 共享同一 `tools/orbit` Git tree。代码版本、密码库和共识规范的对应关系见[联调手册](03-runbook.md)。

## 2. 从一笔预注册追到第 33 条记录

下表选用文档复现这一轮。EL 区块号来自交易回执，CL 时隙来自信标节点采样，两者按各自的时间点记录。

| 位置 | 观察结果 | 可以推断什么 |
| --- | --- | --- |
| slot 0 | 32 名验证者，预注册 0，待存款 0 | 建立初始状态 |
| EL block 1 | `0xa6726836…2034f4` 发往 `85b7`，状态 1 | 验证者预注册合约调用成功 |
| slot 2 | 匹配目标公钥的预注册变为 1 | CL 已接受对应记录，驱动核对凭据与 VRF 根后发出存款 |
| EL block 3 | `0x20ae1061…377e5a` 发往标准存款合约，状态 1 | 存款交易执行成功 |
| slot 4 | 匹配目标公钥的预注册变为 0，待存款变为 1 | 驱动核对金额为 32×10⁹ Gwei，且两条回执均成功 |
| slot 8 | `restart_verified=true` | 以相同数据目录重启 EL 后，原高度区块哈希未变 |
| slot 32 | 待存款变为 0，注册表为 33，finalized epoch 为 2 | 注册表增长与待存款处理同时可见 |
| slot 36 | 高度 36，注册表仍为 33 | 本轮结束，停机审计能重新读到两笔交易 |

**证据到此为止。** `preregistered` 和 `pending` 是按该次待加入公钥筛选的计数。`validators` 是整个注册表的长度。当前归档没有逐条保留新公钥在规范状态和最终确定状态中的索引、激活 epoch 或已签职责。因此即便确认了注册表增长，也不能从这组文件得出第 33 名验证者已经激活、完成投票或退出的结论。slot 32 当时的 finalized epoch 2 也不能用来证明 slot 32 本身已最终确定。

### 为什么有的 slot 与 height 不相等

[采样脚本](../../tools/paired.py)先读取 BN，再读取 EL，两次读取没有原子快照。首次生命周期运行在 slot 30 和 32 分别读到高度 29 和 31。文档复现在 slot 30 读到高度 29。后续采样追平，停机审计按每个样本记录的实际高度检查区块哈希。

这些数据表明最终检查没有发现断链或回执丢失。它们没有测量 Engine 响应延迟，也无法区分采样时差、载荷交付和数据库提交分别占了多少时间。

## 3. 可直接复核的公开数据

在 `eth2030/` 下执行。只依赖 Python 标准库，不读取私有运行目录。此处核对已提交的三份记录。其他配置或人为漏块实验应另设断言。

```sh
python3 - <<'PY'
import json
from pathlib import Path

base = Path("evidence/2026-12-14")
for name in ("baseline", "lifecycle", "runbook"):
    trace = json.loads((base / name / "trace.json").read_text())
    audit = json.loads((base / name / "audit.json").read_text())
    assert [r["slot"] for r in trace] == list(range(37))
    assert audit["snapshot_count"] == len(trace)
    assert audit["canonical_links"] == trace[-1]["height"] == 36
    assert trace[0]["block"] == audit["genesis"]
    assert trace[-1]["block"] == audit["head"]
    assert trace[-1]["finalized"] == 2
    if name == "baseline":
        assert audit["receipts"] == []
    else:
        assert trace[2]["preregistered"] == 1
        assert (trace[4]["preregistered"], trace[4]["pending"]) == (0, 1)
        assert trace[8]["restart_verified"]
        assert trace[0]["validators"] == 32
        assert trace[32]["validators"] == trace[-1]["validators"] == 33
        assert trace[32]["pending"] == 0
        assert [(r["height"], r["status"]) for r in audit["receipts"]] == [(1, 1), (3, 1)]
        assert audit["receipts"][0]["to"] == "0x" + "00" * 18 + "85b7"
        assert audit["receipts"][1]["to"] == "0x00000000219ab540356cbb839cbe05303d7705fa"
    print(name, trace[-1]["height"], trace[-1]["finalized"])
PY
```

此检查能发现摘要和时间线矛盾。需要核对原始区块、时间戳、交易归属和回执时，应按[停机核验流程](03-runbook.md)使用保存的数据库。审计工具会复查链数据，但不会从创世重新执行整条链，也不会重放历史共识签名。

## 4. Rust 自动测试矩阵

执行 `cargo test --locked` 共通过 7 个测试。15 条清单用例和 3 类签名样本属于数据驱动测试内的样本，不重复计入测试总数。

| 测试 | 覆盖内容 | 仍需补充 |
| --- | --- | --- |
| [线程池默认值](../../../cmd/ethrex/ethrex.rs) | 上游线程数和覆盖值边界 | 不同 CPU 配置下的实际吞吐量 |
| [manifest_corpus](../../tests/d04.rs) | 15 条跨语言清单样本，合法编码及摘要，拒绝重复字段、错误锁等 | 公开版本与迁移前后清单 |
| [sdk023_vectors](../../tests/d04.rs) | 三类合法签名，长度错误及公钥、消息、签名篡改 | 随机化差分测试与不同 SDK 版本 |
| [reject_mismatched_and_rehashed_genesis](../../tests/d04.rs) | 不同链 ID、相同创世哈希下变更分叉配置、破坏队列存储、长度边界 | 不同客户端对相同 Genesis 的完整解析 |
| [build_import_drain](../../tests/d04.rs) | 独立存款编码、有效和无效调用、承诺重算、伪造承诺拒绝、独立实例导入验证及队列跨块取出 | 多实现重放、断电恢复和长时间队列压力 |
| [authenticated_payload_round_trip](../../tests/d04/engine.rs) | 启动实际 EL 进程，经认证 Engine 构建、导入和切换同父分支，核对账户 nonce 在 3、0、3 之间变化 | BN 自动选择竞争分支、长重组及跨节点传播 |
| [same_chain_id_does_not_activate_orbit](../../tests/isolation.rs) | 未安装 D04 的独立进程同链 ID 可构建并导入普通 Amsterdam 空块 | 完整标准 Ethereum 跨客户端测试集 |

## 5. 判定一次新实验是否成功

先记录二进制版本、规范提交、清单摘要、拓扑和测试条件。再检查脚本退出码以及预期阶段是否真正出现。若一次生命周期实验只有两条状态为 1 的回执，结论只写到执行层成功。若只有注册表长度变化，不能补写新公钥已在最终确定状态中出现。

提交可公开的证据时保留 `trace.json` 和 `audit.json`，按需要补充已脱敏的版本信息和判定条件。原始密钥、控制令牌、完整签名历史和本地数据库保留在独立的运行目录。
