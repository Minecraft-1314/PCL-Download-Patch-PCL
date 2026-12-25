# PCL Download Patch PCL 下载限制补丁

## 重要公告（必读）

- 本工具只改写 `Plain Craft Launcher 2.exe` 内的 IL 字节，不改动 PCL 其他文件
- **版本自适应**：工具解析 PCL 的 .NET 元数据并按「类型名 + 方法名 + IL 结构」定位修改点，不依赖版本号、文件哈希或固定偏移；`status` 显示的适配版本附带 PE 文件版本（如 `2.99.1.0+ (file 2.99.2.0)`）仅作参考，判定始终以二进制内容为准
- 适配 PCL 2.99.0.0 及以上版本：2.99.0.0 恢复版本列表加载器并修复整合包安装流程（1 处 + `ilpatch`）；2.99.0.1 额外恢复全部下载入口（共 8 处，含整合包安装流程）；2.99.1.0 起官方改为统一门控 `ModSecret.get_HasDeveloperKey`，本工具自动识别并只补该门控（1 处），覆盖 2.99.1.0 / 2.99.1.1 / 2.99.2.0 及以后沿用该门控的版本
- 2.99.1.0+ 门控模式按「类型名+方法名」优先、同名方法、`LoaderInit` 调用点启发式逐级定位门控，不依赖版本号、文件哈希或固定偏移，后续版本只要门控方法仍在即可复用
- 若旧版 0.2.0 工具曾在 2.99.1.0+ 上打过补丁（导致界面报「指定的 Visual 已经是另一个 Visual 的子级」），新版 `patch` 会自动清理旧痕迹并切换为门控模式
- 修改前会自动在 PCL 同目录生成 `Plain Craft Launcher 2.exe.bak` 备份；目标为原版状态时会刷新为当前版本的原版备份，否则保留已有备份。备份与目标 PE 文件版本一致时，`restore` 直接整体回写原版（可无损撤销 `ilpatch` 的改动），否则逐点还原
- **更新检测**：每次成功打补丁（含已是补丁状态的跳过路径）后会在同目录写入 `Plain Craft Launcher 2.exe.patch.json` 补丁记录（补丁后文件 SHA-256、模式、PE 版本、时间、原版哈希）；PCL 官方更新替换 exe 后，`status` 与交互菜单会提示「检测到 PCL 已更新或文件已变化（与上次打补丁时不同），请重新运行 patch」，`patch` 会提示并重新打补丁。没有补丁记录时（旧版工具用户），会退回比较 `.bak` 与当前文件的 PE 文件版本，不同则提示可能已更新；`restore` 成功后记录会自动删除
- 特征不匹配时工具会拒绝修改并保留原文件，不会造成损坏
- 低于 2.99.0.0 的版本本就没有下载限制，无需使用本工具
- 请在 PCL 完全退出后执行，文件被占用时无法写入
- 本工具不联网、无任何运行时依赖

## 项目介绍

PCL2 为遵守相关法律法规移除了「下载原版游戏」功能，两个版本的手法不同：

| 版本 | 官方手法 | 本工具恢复内容 |
|------|----------|----------------|
| 2.99.0.0 | 编译期常量折叠：下载页的版本列表加载器被替换为固定抛出限制提示的加载器；整合包安装方法直接抛出限制异常 | 还原该调用为真正的版本列表加载器（1 处）；`ilpatch` 克隆恢复 `ModModpack.ModpackInstall` 两个重载的完整实现 |
| 2.99.0.1 | 在上述基础上进一步删除全部下载入口（官方更新日志：「删除：MC 下载功能相关入口」），并在「社区资源」标题上加了隐藏逻辑 | 恢复下载页「原版游戏」入口与「社区资源」标题、版本列表加载器、启动页「下载游戏」按钮、实例列表「整合包安装」入口等全部 8 处（含 `ilpatch`） |
| 2.99.1.0+ | 下载限制统一由 `ModSecret.get_HasDeveloperKey()` 门控（未授权时显示限制提示/关闭下载），下载页等 UI 入口默认可见；2.99.1.0、2.99.1.1、2.99.2.0 均为该形态 | 让门控方法恒返回 true（`ldc.i4.1; ret`），原版方法字节可由 `.bak` 或元数据重建无损还原 |

## 使用方法

把 `PCLPatch.exe` 放进 PCL 目录（与 `Plain Craft Launcher 2.exe` 同级）后执行：

| 命令 | 作用 |
|------|------|
| `PCLPatch.exe patch` | 打补丁（省略命令名时同样执行） |
| `PCLPatch.exe restore` | 还原为原版限制状态 |
| `PCLPatch.exe status` | 查看当前状态与适配版本 |
| `PCLPatch.exe help` | 显示帮助 |

也可显式指定路径：`PCLPatch.exe patch "D:\PCL\Plain Craft Launcher 2.exe"`

直接双击 `PCLPatch.exe` 会打开交互式菜单窗口（↑↓ 方向键或数字选择，中英双语随时切换），打补丁、还原、查状态全部在一个 exe 里完成；把 PCL 主程序拖到 `PCLPatch.exe` 图标上同样会打开菜单并自动选中该文件（首次运行选择语言，之后自动记住）

退出码：`0` 成功；`1` 失败（文件不存在、特征不匹配、特征歧义或读写错误）

## 下载

| 产物 | 说明 |
|------|------|
| `dist\PCLPatch.exe` | 单文件命令行工具，解压即用 |

## 恢复明细

| # | 位置（类型.方法） | 官方限制 | 恢复为 |
|---|------------------|----------|--------|
| 1 | `PageDownloadInstall.LoaderInit` | 版本列表加载器 = 抛「不再提供 MC 下载功能」异常的 LoaderTask | `ldsfld ModDownload::DlClientListLoader`，官方原 48 字节 IL 保留在跳转死区内以便无损还原 |
| 2 | `PageDownloadLeft..ctor` | 「原版游戏」入口 Collapsed、「社区资源」标题 Collapsed、默认子页=模组、默认选中模组 | 入口与标题可见、默认子页=原版游戏、默认选中「原版游戏」 |
| 3 | `PageLaunchLeft.RefreshButtonsUI` | 无版本时按钮状态号=1（伪装加载中，下载入口不可达） | 状态号=2（「下载游戏」按钮分支） |
| 4 | `PageInstanceModDisabled.BtnDownload_Loaded` | 下载按钮无条件 Collapsed | 无条件 Visible |
| 5 | `PageResource.set_PageType` | 整合包页「搜索安装 Mod 包」按钮无条件 Collapsed | 按 `PageType==2` 显示 |
| 6 | `PageSelectRight.McInstanceListUI` | 空版本列表的下载按钮在两个分支里均 Collapsed | 两个分支均恢复显示 |
| 7 | `PageSelectLeft.McFolderListUI` | 实例列表的「整合包安装」按钮整句 `PanList.Children.Add` 被删除（22 字节） | 等长借用紧随其后的间隔元素 Add 槽位改放该按钮；被删指令的令牌以跳板形式嵌入 nop 区供无损还原 |
| 8 | `PageDownloadResourceDetail.InstallOrSave_Click` | 整合包安装流程被官方摘除，版本行点击无处理入口 | 版本行点击按 `ResourceVersion.ResourceType` 分流：整合包（=2）走下载并安装整合包，Mod / 数据包 / 资源包 / 光影包走 `Save_Click` 下载资源文件；「另存为」按钮始终为 `Save_Click` |

以上 1–8 的适用范围：2.99.0.1 全部；2.99.0.0 只有 1 和 8（8 由 `ilpatch` 完成）；2.99.1.0+ 不使用这些点，改为下节的门控模式。

所有下载入口与门控的 Rust 补丁均为等长 IL 替换，不改变文件大小与后续所有偏移。修改点是 IL 而非机器码。补丁点 8 的 `ilpatch` 会克隆/新增方法并重建元数据，文件大小可能变化（例如 2.99.0.0：5980160 → 5976064 字节），此时请用 `.bak` 整体还原原版。

## 2.99.1.0+ 门控模式（1 处）

2.99.1.0 起官方不再隐藏 UI 入口，而是用 `PCL.ModSecret.get_HasDeveloperKey()` 统一门控：`PageDownloadInstall.LoaderInit`、`ModModpack.ModpackInstall`（两个重载）、`PageDownloadModify.LoadInstanceFinished`、`PageDownloadResourceDetail.InitializeStackResourceVersions` 等都检查它。因此旧版 7 个 UI 补丁点在该版本上不再需要，本工具改为只把该方法开头 2 字节改写为 `ldc.i4.1; ret`（`17 2A`）：

- 定位顺序：`PCL.ModSecret.get_HasDeveloperKey`（类型名+方法名）→ 任意类型的 `get_HasDeveloperKey` → 在 `PageDownloadInstall.LoaderInit` 的限制文案前启发式查找 `call get_*` 后紧跟条件分支
- 旧补丁痕迹：门控模式下旧点全部不参与判定；若检测到旧 `LoaderInit` 48 字节跳转块或旧整合包按钮误改块（0.2.0 工具在 2.99.1.0+ 上的误判，会导致重复 `Add` 触发「指定的 Visual 已经是另一个 Visual 的子级」运行时异常），`patch` 会先无损还原它们再写门控
- 还原：优先用 `.bak` 中同一方法的原字节整体还原（校验首 2 字节之外一致）；无备份时按门控方法所属类型的 `$Init` 静态字段 token 与保留字节匹配重建首条 `ldsfld` 指令
- `status` 会显示「适配版本: 2.99.1.0+ (file x.y.z.w)」，门控模式下不会再运行旧版 `ilpatch` 组件
- 更新检测：`patch` 成功后生成的 `.patch.json` 记录当前 exe 的 SHA-256；PCL 官方更新后新 exe 哈希不同，`status`/菜单提示重新运行 `patch`，`patch` 在重新打补丁前也会给出提示。没有记录时按 `.bak` 与当前文件的版本差异判断

## 整合包安装流程的适用范围

补丁点 8 由内置的 `ilpatch` 组件（dnlib 实现）完成。整合包安装流程只在版本条目本身的资源类型为整合包（`ResourceTypes = 2`）时启用，Mod、数据包、资源包、光影包的版本条目点击后走正常的资源文件下载，不会再触发整合包安装。

## 还原原理（无损往返）

补丁 1 采用「跳转死区」结构：恢复形态的 48 字节 = `ldsfld DlClientListLoader` + `br.s` + 官方原版 IL 的后 41 字节（跳转死区，永不执行）。还原时从死区取回官方 IL 主体，配合从 #US 流按名称解析的加载器名字符串即可逐字节重建官方原版，`restore` 后文件与官方原版完全一致（已通过 SHA-256 验证）

由 0.2.0 旧版工具打过的文件（LoaderInit 处为 43 个 `00` 的旧形态）功能不受影响，但无法无损还原，`restore` 时会提示改用 `.bak` 备份或重装官方原版

2.99.1.0+ 门控模式的 2 字节修改（`7E <t0>` → `17 2A`）在还原时优先从 `.bak` 取回同一方法的原始字节；没有备份时用方法体其余保留字节（`<t1> <t2> <t3>` 与 `ldc.i4.0...`）匹配门控类型中 `$Init` 结尾的静态字段 token 重建 `ldsfld`，同样可逐字节恢复官方原版

`.bak` 备份与目标 PE 文件版本一致且处于原版状态时，`restore` 直接整体回写备份：可无损撤销 `ilpatch` 对方法、元数据与文件布局的改动（逐点还原无法还原已删除的限制提示字符串，因此必须整体回写）。备份版本不一致时会被忽略并走逐点还原

`.patch.json` 补丁记录只用于更新检测，不参与还原：`restore` 成功后记录会被删除，因此还原后不会误报「需要重新打补丁」

## 手动补丁指南（不使用本工具）

面向希望理解或手动完成修改的专业人士。工具按结构定位，手动操作建议用 dnSpy 等 IL 编辑器：

1. 完全退出 PCL，复制一份 `Plain Craft Launcher 2.exe` 作为备份
2. 用 dnSpy 打开 exe，定位下表中的类型与方法
3. 按下表修改（编辑方法 IL，注意保持栈平衡与长度不变；dnSpy 编辑方法可勾选「保持最大栈」并手动补 `nop` 对齐）

| 版本 | 修改点 | 修改内容 |
|------|--------|----------|
| 2.99.0.0 / 2.99.0.1 | `PageDownloadInstall.LoaderInit` | 方法体中 `ldstr ...; ldsfld ...; brfalse.s; ldsfld; br.s; ldsfld; ldtoken; newobj; dup; stsfld; ldnull; ldc.i4.2; newobj` 的 48 字节块整体替换为 `ldsfld <ModDownload.DlClientListLoader 的字段令牌>` 后跟 43 个 `nop` |
| 2.99.0.1 | `PageDownloadLeft..ctor` | `ItemInstall`/`LabResource` 的 `ldc.i4.2`（Collapsed）改为 `ldc.i4.0`（Visible）；第二处 `ldc.i4.2; stfld PageID` 改为 `ldc.i4.0`（Default）；`callvirt get_ItemMod` 改为 `callvirt get_ItemInstall` |
| 2.99.0.1 | `PageLaunchLeft.RefreshButtonsUI` | `callvirt get_McInstanceSelected; brtrue.s +4;` 之后的 `ldc.i4.1` 改为 `ldc.i4.2` |
| 2.99.0.1 | `PageInstanceModDisabled.BtnDownload_Loaded` | 方法体开头的 `ldc.i4.2; stloc.0` 改为 `ldc.i4.0; stloc.0` |
| 2.99.0.1 | `PageResource.set_PageType` | `pop; pop` 之后的 `ldc.i4.2` 改为 `ldc.i4.0` |
| 2.99.0.1 | `PageSelectRight.McInstanceListUI` | 两处 `callvirt get_BtnEmptyDownload` 之后的 `ldc.i4.2` 均改为 `ldc.i4.0` |
| 2.99.1.0+ | `ModSecret.get_HasDeveloperKey` | 方法体前 2 字节改为 `17 2A`（`ldc.i4.1; ret`），其余字节保持不变 |

整合包安装流程（补丁点 8）涉及方法克隆与元数据重建，不适合手动逐字节修改，请使用本工具内置的 `ilpatch` 组件完成。

4. 保存模块，启动 PCL 验证：「下载 → 原版游戏」入口恢复，版本列表正常加载
5. 还原：用备份覆盖回去

### 注意事项

- 官方更新后若上述方法的实现结构变化，工具会拒绝修改并提示，此时不要强行修改，也不建议按偏移盲改
- 带数字签名的程序集修改后签名会失效

## 项目贡献者

| 贡献者 | 贡献内容 |
|--------|----------|
| Minecraft-1314 | 全部代码开发 |

欢迎通过 Issues 或 PR 加入贡献者列表

## 许可协议

本项目采用 MIT 许可证，详情见 [LICENSE](LICENSE) 文件
