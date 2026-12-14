# 技术拓展方向候选（2026-12-07）

> 目的：记录项目层面"还能做什么"。与 [review-2026-12.md](review-2026-12.md)（评审记录）分开：
> 那份写"哪里不对"，这份写"哪里可以长"。每条都锚定仓库内事实（catalogue 的 Pending 条目、
> README 路线图、plan 里程碑、评审发现），不做无依据的猜测。
>
> **celld**：评审沙箱无网络（`curl` 与 `urllib` 均被拦截），无法搜索它或查看趋势榜；
> 我的知识库里也没有这个名字；仓库全文检索（`grep -ri celld`）无命中。
> 占位在 §D，拿到信息（链接 / 一句话描述 / 在哪看到的榜单）后再评估写入。

## 0. 待收口（不是"新拓展"，是未完成的事，优先级最高）

1. **T5 `meshkv` 交付收口**。README 表格里它是九条 track 中唯一仍标 **`authored`**（其余全是
   `delivered`）；`handoff-m4.md` 状态是"**M4 收尾中**"，§4 的四条验收腿（全步 `selftest`、
   `verify --slow`、离线快路、`cargo xtask ci`）需要在当前 HEAD 上重跑并记录。
   T5 已含 turmoil 确定性模拟（5.10 / 5.13）与分区演练（5.14），是课程里"operate 深度"
   最重的 track——收口它的收益不只是完成度，还有把 M4 的验收证据钉死。
2. **HEAD 上跑一次完整 `cargo xtask ci`**（review §0 的待办）：评审沙箱无工具链，
   README 声称的数字（148/148、1h33m–2h20m）都不是在 HEAD 上复验的。

## A. 仓库已预留的拓展点（与现有设计同构，成本最可控）

| # | 事项 | 锚点 | 说明 |
| --- | --- | --- | --- |
| A1 | `deny` 门落地（cargo-deny） | `gates/registry.rs:249-258`，`GateStatus::Pending` | 目录里唯一等实现的门，理由已写死："stays a `should` gate"（cargo-deny 不在工具链基线，`must` 会在好机器上红）。路径清晰：`Tool` 探测 + run 函数 + 许可/版本/源三张策略文件。顺带打开"供应链"这一整个能力域 |
| A2 | `kiln site` 托管选型 | README"What is not in yet" | 渲染、双语、`site --check` 进 CI 都已就位，只差一个 host（GitHub Pages + 一步 CI 即可）与自定义域决策 |
| A3 | 四条可选 track | README 已点名：SQL 索引、复制/故障转移演练、批流 ETL、搜索 | 每条的成本参照 plan §11"内容体量"（每步 2–4h）；`new-track` 生成器与指南（M5）已把机械半侧自动化 |
| A4 | `list` / `caps` / `plan` 的 `--json` + 编辑器集成 | plan D3"runner 可替换"愿景 | 目前只有 `verify --json`。结构化输出是 LSP 插件（spec 文件诊断、能力 hover）的前置；改动小、向后兼容 |

## B. 工程效率（直接回应评审痛点）

| # | 事项 | 锚点 | 说明 |
| --- | --- | --- | --- |
| B1 | CI 依赖/构建缓存 | review §2.5；ci.yml 仅 16 行 | 单次 CI 1.5–2.5h，GitHub 上每次 push 重新解析编译全部依赖；`Swatinem/rust-cache` 或 sccache。**不触碰"CI 只调 xtask ci"原则**（缓存是 workflow 层的事） |
| B2 | `xtask ci` 的 selftest 并行化 | `xtask/src/main.rs` 的 `selftest()` 逐 track 串行 | 九条 track 串行走完是 1.5h+ 的主因；可每 track 独立 `CARGO_TARGET_DIR` + scratch 副本并行。**注意** `bf9ac5f` 修过 fixture 碰撞，并行前确认每 track 的临时目录互不重叠 |
| B3 | spec 测试反馈提速（评估 cargo-nextest） | handoff M2 §1 原则 | 课程原则是"must 门只用每台机器一定有的东西判定"——nextest 是外部二进制，只能做 `should` 或 report-only；先评估收益再决定，别为提速破坏判定基线 |

## C. 新能力维度候选（新门 / 新 track，贴合"能力是货币"模型）

| # | 事项 | 说明 |
| --- | --- | --- |
| C1 | **loom / 并发模型检查** | T5 已用 turmoil（场景模拟），loom 是另一维度：对 lock-free 结构做穷举模型检查。可作新门 `loom`（`slow:` 前缀）或 T5 的 deepen 步；对应 `concurrency/*` 的 operate 深度 |
| C2 | **eBPF 可观测排障 track** | T9 `platform` 已覆盖 rollout / OIDC / autoscaling / 外部密钥；eBPF（aya / libbpf-rs）排障是"生产排障"的最硬形态，是 operate 深度目前唯一没有 track 承载的缺口 |
| C3 | **WASM 组件模型 track** | plan §1 非目标里本就留着"WASM 可作后续 track"；wasmtime / wit / component model；适合走 transfer 模式（能力在别处首教，这里换运行时迁移） |
| C4 | **property-based testing 编写模式** | `slow:fuzz` 门已存在（M3）；缺的是 authoring.md 里的模式 + 一道探题题型：让学员在 spec 里写 proptest 式性质而不是例子。与 mutants 门天然互补（mutants 证"非空测"，proptest 证"性质成立"） |
| C5 | **供应链安全能力槽** | A1 的 cargo-deny 之外，评估 cargo-vet / `cargo audit`；对应 `supply-chain@operate` 一类的新能力域（台账里目前没有这个域） |

## D. celld（已评估——2026-12-14 网络恢复后回填）

### D.1 它是什么（实测，非转述）

- **denoland/celld**："Self-hosted, distributed Durable Objects"。Deno Land Inc.（Deno 公司）
  出品的自托管守护进程：在你自己的机器上跑 Cloudflare Workers 应用（Workers、Durable Objects、
  KV、Queues、D1、R2、Workflows、Cron Triggers、静态资产），直接吃现有的 `wrangler.json`。
- 数据：2025-04-25 创建，12 个 release（v0.0.1 → v0.6.3），6433 星；**现已归档**。归档原因：
  **Deno 公司被 Cloudflare 收购**，celld 停止发版，技术并入 **workerd**（cloudflare/workerd，
  C++；其 README 首行现在就是 celld 的标语）。Rust 实现冻结在 v0.6.3，Apache-2.0。
- 本地已克隆 v0.6.3 通读（`unsloth-tmp/celld-v063/`，未跟踪，可随时删）：**116,568 行 Rust**，
  三个 crate——
  - `crates/logic`（13k 行）："clean-sheet decision core"。`on_event(state, event) -> Vec<Effect>`
    （lib.rs:6729）是行为状态前进的唯一通道，**生产执行器与确定性模拟器喂同一个函数**，
    "No adapter may mutate State directly"；
  - `crates/celld`（92k 行）：效应执行器 + 适配器宿主（V8 嵌入、bucket、actor 调度）；
  - `crates/ltx`（11k 行）：SQLite WAL → LTX 段的复制库（压缩、快照、分页 VFS；2026-08-03 由
    rustyriver——Litestream v0.5 的 Rust 重实现——快照孵化，celld 自维护不追上游）。
- **分布式设计（与 T5 meshkv 的 Raft 正面对照）**：无共识、无成员协议、无故障检测器——共享一个
  对象存储桶（S3/R2/GCS/Azure Blob）即成一个 fleet；**条件写（conditional create/overwrite）授予
  cell 所有权**，同一时刻恰一个节点拥有一个 cell；写确认：单节点等桶上传，≥2 节点时 owner 先发给
  1–2 个同伴即确认（远快于桶），事后补传；接管前从旧 owner 恢复未闭合日志。
- **docs/guarantees.md 是诚实文档的范本**（与本课程文化同构）：点名哪些存储合格、哪些不合格
  （Backblaze/Hetzner/DO 无条件写 → "two nodes can own one cell"；MinIO 社区版 bug 连 issue 号
  都给，denoland/celld#162）；每个节点 serving 前跑一遍**不可禁用的存储测试**（四次条件写，
  两次必须失败，失败即拒服并点名存储）。
- **docs/testing.md 的三层测试方法论**：① 与 workerd **差分执行**（同一程序两个运行时输出必须
  一致，workerd 是参考 oracle，并移植其 DO 契约测试与 WPT）；② 协调协议用 **TLA+ 规约 + 模型
  检查**（Heyang Zhou 对 v0.1.0 建模，找出 4 个 bug 和一个丢已确认写的 split-brain；**每个配置
  钉死预期判定，多数判定是失败**——每个失败模型对应一个历史 bug 或故意做坏的 checker，必须产出
  反例；模型检查还**删过代码**：证明 restore 时的 seal 机制可把可恢复的顺序错误变成永久丢失）；
  ③ 活 fleet 上的**故障注入**。另：规约手工随协议更新、**刻意不进 CI**（成本考量）——与本课程
  "机器判得了的都进 CI"恰成对照，值得讨论而非照抄。
- 25+ 个 examples 覆盖整个 Workers 面；release profile 为尺寸调优（fat LTO、opt-level="s"、
  panic=abort、strip），另有 `lab` profile 供 perf 归因——二进制尺寸预算文化的实例。

### D.2 四条判据评估

1. **可判定性：高。** celld 自己的方法论就建在可判定性上：`on_event` 纯核心 + 确定性模拟、钉死
   判定的模型检查、对参考实现的差分执行、故障注入——全部能翻译成本课程已有的门词汇
   （sim/soak/fuzz/conformance/mutants）。它等于把课程的闸门哲学放到了生产规模。
2. **台账映射：多个新槽 + 一个现成的 design 深度对照。** 候选能力域：
   `coordination/ownership-lease`（条件写租约 vs Raft——与 T5 meshkv 正面对照，天然的设计教学
   素材：两种协调哲学、各自的失效模式）；`arch/pure-core-effect-shell`（logic crate 的 on_event
   架构，可用现有 sim 门直接考）；`store/wal-replication`（ltx，T7 broker 的 WAL 内容向生产
   深化的 transfer 候选）；`testing/differential-conformance`（参考实现作 oracle，conformance 门
   的自然扩展）；`testing/model-checking`（钉死反例的"变异模型检查"，TLA+ 思想的小规模 Rust 化）。
   `runtime/v8-isolate-embedding` 属 plan §1 非目标边缘，不建议进。
3. **接线成本：低（作为素材），中（作为新 track）。** celld 本体（116k 行、V8、云桶）不能直接进
   课程，但它的**模式**都能接：conformance 门加"对参考实现差分"变体；"不可禁用的存储测试"是一种
   门设计模式（系统先测自己的依赖再 serving）；"lease vs consensus" 可用假条件桶 + turmoil 做成
   新 track 或 T5 的 deepen 步，零云依赖。工具链基线无需新东西。
4. **维护债：低。** 已归档 = 冻结代码不会腐烂，Apache-2.0 可自由引用研读；概念（租约、复制、
   模型检查）不腐烂。风险只有一条：若当**依赖**引入课程项目则是死项目——只作阅读素材，不作
   依赖。活着的后继是 workerd（C++，不是 Rust 课程素材）。

### D.3 结论与纳入方式（按成本排序）

**值得学，且是近年少见的"课程理念的生产级印证"**：celld 的 testing.md 几乎逐条对应课程的闸门
catalogue（差分≈conformance、钉死判定的模型检查≈mutants 哲学、确定性模拟≈sim、故障注入≈soak），
但同时展示了课程还没教的两样东西：**无共识协调**（条件写租约）与**形式化方法**（TLA+）。
以下四项的取舍决定见 §D.4 决策记录（2026-12-14）。

- [ ] 最便宜：把 celld 的 guarantees.md/testing.md 列入 maintenance.md 或 authoring.md 的
      "诚实文档范本"引用（一段话 + 链接，冻结仓库不会烂）。
- [ ] 便宜：conformance 门文档里加"差分执行"变体说明（参考实现作 oracle）。
- [ ] 中等：新能力槽提案 `coordination/ownership-lease@apply/design`，用假条件桶 + turmoil 做成
      T5 的 deepen 步或独立小 track（lease vs Raft 对照）。
- [ ] 谨慎：`testing/model-checking` 槽——TLA+ 工具链不进基线，按 handoff M2 §1 原则只能
      should/阅读材料，先例不足，缓议。

### D.4 决策记录（2026-12-14）：不建"迷你 celld"

**问题**：本地项目需要模仿 celld 来实现一个共识协调和形式化方法的项目吗？

**结论：不需要。** 不模仿 celld 造项目；只按上表吸收它的模式。celld 对本项目的价值是
**印证**了闸门哲学（其 testing.md 逐条对应 conformance/mutants/sim/soak），不是提供需要复制的
新机制。三条理由：

1. **celld 本体当不了课程模板**：已归档（EOL，只作阅读素材、不作依赖，否则撞上 maintenance §0
   的依赖腐烂行）；主体 116k 行 + V8 嵌入 + 真云对象存储，完整协议依赖"支持条件写的真实桶"
   （S3/R2/GCS/Azure），直接撞课程第一原则"每一步离线、确定性、同 seed 判过/不过"；活着的后继
   workerd 是 C++，不是 Rust 课程素材。
2. **共识协调课程已经教了，且比 celld 能给的更系统**：`curriculum.md:513-514` 已有
   `dist/consensus@aware`（5.2 规则+失败场景清单）与 `@apply`（5.3 openraft/教学版 Raft，三节点
   选主/复制测试），T5 meshkv 配 turmoil/madsim，plan.md 基线内已有 openraft 0.9/turmoil 0.7/
   madsim 0.2。celld 提供的不是"共识"而是**"无共识"的对照案例**——正确动作是给已有的东西加
   对照面，不是补一个共识项目。
3. **形式化方法进"哲学"不进"工具链"**：TLA+ 不在工具链基线（handoff M2 §1：must 门只用基线），
   celld 自己也承认规约"手工更新、刻意不进 CI"。但其模型检查精髓——"每个配置钉死预期判定，
   多数判定是失败，每个失败模型对应一个历史 bug"——与 mutants 门（故意退化必须让门变红）同构，
   用现有 sim/mutants 机器即可表达，无需新工具链。

**对 §D.3 四项的决定**：

| 项 | 决定 | 写代码？ |
| --- | --- | --- |
| 诚实文档范本引用（guarantees.md/testing.md） | 做 | 否 |
| conformance 门"差分执行"变体说明 | 做 | 否 |
| `coordination/ownership-lease` 对照步 | 做——**唯一值得写的**，但是对照案例而非模仿：对假确定性桶（内存、可 seed、turmoil 驱动）实现条件写租约，让学员亲手踩 stale owner / split-brain 窗口，与 T5 的 Raft 形成 design 深度对照 | 是 |
| `testing/model-checking`（TLA+）槽 | 缓议（按原则只能 should/阅读材料） | 否 |

- [x] 决策已记录（2026-12-14）；后续执行按上表与 §D.3 复选框追踪

## E. 趋势榜扫描（2026-12-14 完成；GitHub search API：created:>2026-07-01 language:Rust，按星）

photocraft（84k，纯 Rust 照片编辑器）、craft-anything（52k）、grok-build（28k，xai-org 的编码
agent harness/TUI）、Concat（27k，CapCut 替代）、moli（25k，AI agent 无头浏览器）、sculta（24k，
1.2MB 纯 Rust 3D 内核）、misterdownloadmanager（24k）、anydoc（24k，文档转 Markdown）、
pdfcraft（23k）、solidcraft（21k，参数化 3D CAD）。

**主题**：① AI agent 工具链（harness、无头浏览器、agent 专用引擎）；② "纯 Rust 重写专业软件"
（照片/PDF/CAD/下载器）。与本课程（生产级后端服务）交集不大，但两条可借鉴：agent harness 类
项目正需要课程已教的进程监管/沙箱/结构化输出/预算门（若开 agent 方向 track，现有闸门几乎直接
复用）；"1.2MB 纯 Rust" 背后的尺寸预算文化对应 celld 的 opt-level="s" + LTO 调优，提示可以加
一个 `size-budget` 门候选（二进制尺寸对基线的预算，bench-budget 门的同构）。

- [x] celld 已评估并回填本节（2026-12-14）

---

**处置（2026-12-14，随本文件入库，见 `docs/handoff-m6-log.md` 段 19）**

- §0 两条已收口：README 的 T4/T5 状态已由 `authored` 改为 `delivered`（此前 **T4 与 T5 两条**都还
  标着 authored，不只是 T5——本文 §0 说"唯一"不准确），README 的 Status 补了 M4 关闭一段，
  `handoff-m4.md` 的状态改为"已关闭"；全量 CI 此后已在 `0bda595`、`e81001d` 等提交上跑过多次
  （148/148），不再是待办。
- §A–§C 是候选提案，未立项；§D 的 celld 评估与"不建迷你 celld"的决策保持为决策记录。
- 一处与仓库事实不符已记下：§0 说"HEAD 未跑过完整 CI"是 2026-12-07 当时的状态，现已不成立。
