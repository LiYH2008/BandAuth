<p align="center"><img src="companion/icon.png" width="112" height="112" alt="BandAuth 图标：砂时"></p>

# BandAuth

在小米手环上查看双重验证代码，在 AstroBox 里导入和管理条目。**BandAuth** 是手环上的 Canopus 模块，负责生成验证码；**BandAuth 管理器**是配套的 [AstroBox API Level 5](https://abox.run/docs/plugin-development/v5) 插件。

## 界面预览

| 首页 | 详情 | 删除 | 关于 |
| :--: | :--: | :--: | :--: |
| <img src="design/preview/band10pro-home.png" width="168" alt="小米手环 10 Pro 首页"> | <img src="design/preview/band10pro-detail.png" width="168" alt="小米手环 10 Pro 详情"> | <img src="design/preview/band10pro-delete.png" width="168" alt="小米手环 10 Pro 删除"> | <img src="design/preview/band10pro-about.png" width="168" alt="小米手环 10 Pro 关于"> |
| <img src="design/preview/band11-home.png" width="106" alt="小米手环 11 首页"> | <img src="design/preview/band11-detail.png" width="106" alt="小米手环 11 详情"> | <img src="design/preview/band11-delete.png" width="106" alt="小米手环 11 删除"> | <img src="design/preview/band11-about.png" width="106" alt="小米手环 11 关于"> |

[查看手环 10 Pro 动图](design/preview/band10pro-demo.webp)。预览使用 DevBox 的测试条目与演示验证码。

## 安装与使用

| 设备 | 对应固件 | 模块下载 |
| --- | --- | --- |
| 小米手环 10 Pro | `3.101.043` | [BandAuth 1.0.0](https://raw.githubusercontent.com/qihe114514/BandAuth/refs/heads/astrobox-release/modules/BandAuth-10Pro-1.0.0.canopus) |
| 小米手环 11 | `4.100.179` | [BandAuth 1.0.0](https://raw.githubusercontent.com/qihe114514/BandAuth/refs/heads/astrobox-release/modules/BandAuth-11-1.0.0.canopus) |

1. 按型号和固件安装并启用对应的手环模块。REDMI Watch 6 仅提供 DevBox 预览。
2. 在支持 API Level 5 和 CanopusConnect 的 AstroBox 中导入本地构建的 `BandAuth-1.1.0.abp`，允许访问设备、发送和监听模块消息。手环模块继续使用 1.0.0。
3. 连接手环，点「读取手环数据」。如果同时连接了多台设备，请选择目标手环。列表只显示服务名和图标，验证码在手环端查看。
4. 在「添加 TOTP」中粘贴 `otpauth://` 链接或备份文本后点「添加到手环」，也可以点「选择文件」直接导入。支持 Google Authenticator 单批次迁移、Aegis 和 2FAS 明文 JSON，最大 512 KiB。自动跳过重复条目，手环最多保存 32 条。
5. 点「排序」用箭头调整顺序，再点「保存排序」。点「多选」可勾选服务，删除前会弹出确认框。同步期间关闭页面不影响后端任务，重新打开可查看进度。未提交的文本、排序和勾选状态只保留在当前页面。

旧版管理器 1.0.0 的上架记录见[官方插件源投稿](https://github.com/AstralSightStudios/AstroBox-NG-Plugin-Repo/pull/84)，市场文件见[发布分支](https://github.com/qihe114514/BandAuth/tree/astrobox-release)。

支持标准 TOTP（SHA-1、SHA-256、SHA-512，6 位或 8 位，自定义周期）以及 Steam Guard 五位字母数字验证码。插件会补传能匹配的服务图标；无图标时手环显示服务名首字。

**隐私提示：** 手环不会在列表查询时返回密钥、账号或验证码。手环密钥文件以明文保存，同步协议本身不提供加密；请妥善保管设备、导入链接和备份。

旧 `bandtotp` 模块的数据目录独立，新 `bandauth` 模块不会读取旧密钥；请从原始备份重新导入。

## 项目结构

- `core/`：`no_std` TOTP、时钟锚点和设备同步协议。
- `companion/`：AstroBox v5 组件插件。Rust 后端处理导入与 CanopusConnect 通信，`web/` 提供单文件网页界面。
- `watch/bandtotp/`：BandAuth Canopus 手环模块、Aeris 原生页面与 DevBox 预览入口。

## 检查与构建

桌面可运行的内核测试：

```powershell
cargo test --manifest-path core/Cargo.toml
```

AstroBox 插件测试与 WASI 构建：

```powershell
$hostTarget = (rustc -vV | Select-String '^host: ').ToString().Substring(6)
cargo test --manifest-path companion/Cargo.toml --target $hostTarget
cargo build --manifest-path companion/Cargo.toml --target wasm32-wasip2 --release
```

打包 v5 插件需要 Node.js 20.19+（20.x）或 22.12+，以及 [PluginSystem 源码](https://github.com/AstralSightStudios/AstroBox-NG-Module-PluginSystem/tree/6910c2b12bc384f6603ac4b3f856460ec70859d6/sdk/v5)（本次使用 `6910c2b12bc384f6603ac4b3f856460ec70859d6`）。下例把 `PLUGIN_SYSTEM` 设为该源码的根目录。

```bash
rustup target add wasm32-wasip2
npm ci --prefix "$PLUGIN_SYSTEM/sdk/v5"
node companion/build-release.mjs "$PLUGIN_SYSTEM"
```

脚本在 `companion/target/abp/` 中准备组件和 SDK，由官方 `astrobox-pack` 内联网页，输出 `companion/target/BandAuth-1.1.0.abp`。更新插件时同步修改 `companion/Cargo.toml`、锁文件和 `manifest.json` 的版本。`companion/wit/` 引入 [AstroBox-Plugin-WIT](https://github.com/AstralSightStudios/AstroBox-Plugin-WIT/tree/571123672aa40ac2e22202872b7f191dd94c6675)，本地 `bandauth.wit` 在 `psys-world-v5` 基础上导出 CanopusConnect 消息回调。

使用 Canopus CLI `0.2.1`、SDK 修订 `b12b70d35b74f7bfabb447517aa77afbc4dd2746`、Rust 目标 `thumbv8m.main-none-eabi`、Node.js 22.18 以上版本和 LLVM 的 `llvm-nm`、`llvm-objcopy`。发布时同步更新 `Cargo.toml` 和三份 Canopus 清单的版本号，并递增三份 Canopus 清单的 `version_code`。

```bash
cd watch/bandtotp
./build-release.sh band10pro
./build-release.sh band11
```

发布构建仅打包 `watch/bandtotp/aeris-bitmaps.toml` 中按设备列出的 Aeris 位图，不在 ELF 中嵌入库存素材。列表中不带后缀的条目使用原始像素，带 `:角色` 的条目在构建时着色。修改原生页面所用的组件或按钮样式时，请同步更新列表；DevBox 不受此列表限制。

发布包中的位图按内容去重并无损压缩；首次显示时将其解压到模块数据目录，之后复用。启动器图标随模块内嵌，并在注册前写入此目录，Band 11 的关于页读取同一文件。发布构建缩短 Rust 内部符号名，保留 Canopus 入口和重定位信息。发布脚本仅在 ELF 和安装包通过 Canopus 校验且不超过 1,000,000 字节时替换最终产物。

主题色和 Band 10 Pro、Band 11、REDMI Watch 6 的预览配置集中在 `watch/bandtotp/aeris.config.toml`。按 [Aeris DevBox 文档](watch/bandtotp/vendor/aeris-ui/devbox/README.md)准备工具链。启动器和项目使用同一 [Aeris UI 修订](watch/bandtotp/vendor/aeris-ui/UPSTREAM.md)，在仓库根目录运行：

```bash
cargo install --locked --force --git https://github.com/ClaralightDesign/Aeris-UI.git --rev 749f67e5ffe85a80fcc1b67872469bfac38acfcd cargo-aeris-devbox
cargo aeris-devbox watch/bandtotp/aeris.config.toml
```

当前 Canopus SDK 的 target-private 原生页面后端尚未包含 REDMI Watch 6，因此 RW6 仅用于 DevBox 预览，不生成原生发布包。

## 许可证

BandAuth 手环模块及配套插件的自有代码采用 [GNU GPL v3 或后续版本](LICENSE)（`GPL-3.0-or-later`）。第三方依赖、字体和素材仍遵循各自的许可证；品牌图标的授权与署名见下方链接。

## 致谢与素材

- 开发：其核。特别感谢安龙。
- 品牌图标来自 Stratum Auth，详见[素材署名](companion/ATTRIBUTION.md)和[随包许可](companion/STRATUM-GPL-3.0.txt)。界面图标使用 [Lucide](companion/Lucide-ISC.md)。
- 应用图标「砂时」用倾斜的沙漏表示验证码的有效期。见[配色与导出方法](design/icon/README.md)。
