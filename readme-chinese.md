# thunk

[English](./README.md)

`thunk` 用于帮助使用 `*-pc-windows-msvc` 工具链编译的 Rust 程序兼容旧版 Windows（如 Windows 2000、XP、Vista、7、8 及早期 Windows 10）。

注：`thunk` 不能保证所有程序或第三方依赖在旧版 Windows 上都能成功编译或完全正常运行，请在目标系统上做好实测。

## 解决什么问题

使用较新的 Rust 工具链和 MSVC CRT 编译程序时，通常会遇到以下问题：

1. **缺少新版本 Win32 API**：现代编译器和运行时会引用 XP / Vista / Win7 中不存在的系统 API，导致程序启动失败。
2. **依赖 VC 运行库**：默认编译的二进制文件需要目标机器安装对应版本的 Visual C++ Redistributable。
3. **手动配置繁琐易错**：手工下载解压 [VC-LTL5](https://github.com/Chuyu-Team/VC-LTL5) 与 [YY-Thunks](https://github.com/Chuyu-Team/YY-Thunks)、配置库搜索路径、链接 `.obj` 文件以及设置 `/SUBSYSTEM` 参数，重复成本高且容易出错。
4. **参数污染与可复现性**：通过按目标生效的 `CARGO_ENCODED_RUSTFLAGS` 传递参数（兼容含空格的 Windows 路径，不污染宿主机 `build.rs` 与 proc-macro），使用全局共享缓存避免每个项目重复下载，并通过可更新的 `manifest.json` 索引管理版本与包内路径，支持可选的 SHA-256 校验。

## 工作原理

- 将对应版本的 **VC-LTL5** 库目录加入链接器搜索路径，摆脱外部 VC 运行库依赖。
- 额外链接对应的 **YY-Thunks** 对象文件，补齐旧版 Windows 缺失的系统 API（可通过 `vc_ltl_only` / `--vc-ltl-only` 跳过）。
- 按目标系统和类型自动设置 `/SUBSYSTEM` 链接参数（GUI 程序同时设置 `/ENTRY:mainCRTStartup`，库目标自动跳过）。

## 仓库结构

| Crate | 说明 |
| --- | --- |
| `thunk-core` | 核心库：目标平台与路径映射、`manifest.json` 解析、全局缓存管理、下载/解压后端与 SHA-256 校验。 |
| `thunk-cli` | 命令行工具（同时提供 `thunk` 与 `cargo-thunk` 子命令），无需修改目标项目即可构建并管理本地缓存。 |
| `thunk-rs` | 轻量的 `build.rs` 适配器，复用 `thunk-core` 与全局缓存。 |

## 作为命令行工具使用（`thunk-cli`）

`thunk-cli` 默认启用内置的 Rust 下载后端（`native-download`），**无需安装 `curl` 或 `7z`**，也无需修改目标项目的 `Cargo.toml` 或添加 `build.rs`。

### 安装

```sh
cargo install thunk-cli
```

安装后同时提供 `thunk` 和 `cargo-thunk`（即支持 `cargo thunk ...`）。

### 构建项目

```sh
# 为 Windows XP (x86) 编译 Release（可直接传 --release，无需再写 --）
cargo thunk --os xp --arch x86 --release

# 也可以直接调用 thunk
thunk --os xp --arch x86 --release

# 编译 Windows 7 GUI 程序（隐藏控制台窗口）
cargo thunk --os win7 --subsystem windows --release

# 编译 Windows 10 动态库，并通过 -- 透传其他 cargo 参数
cargo thunk --os win10 --lib -- --features my-feature

# 仅启用 VC-LTL5（跳过 YY-Thunks）
cargo thunk --os win7 --vc-ltl-only --release

# 仅查看解析后的路径、环境变量与 cargo 命令，不执行构建
cargo thunk --os xp --arch x86 --release --dry-run
```

### 管理本地缓存与 `manifest.json`

默认全局缓存位置：Windows 为 `%LOCALAPPDATA%\thunk`，macOS 为 `~/Library/Caches/thunk`，Linux 为 `$XDG_CACHE_HOME/thunk`（或 `~/.cache/thunk`）。可通过 `--cache-dir` 或 `THUNK_CACHE_DIR` 覆盖。

```sh
# 从远端仓库拉取最新的已验证 manifest.json
thunk cache update

# 更新 manifest.json 并下载默认的 VC-LTL5 与 YY-Thunks
thunk install --update

# 仅下载 VC-LTL5（不带版本号时默认取 manifest.json 中的最新已验证版本）
thunk install --vc-ltl

# 安装指定版本或强制重新下载
thunk install --vc-ltl 5.3.1 --force

# 查看已缓存版本 / 打印缓存目录 / 清理缓存
thunk cache list
thunk cache path
thunk cache clean
```

### 常用构建参数

| 参数 | 说明 | 默认值 |
| --- | --- | --- |
| `-o, --os <OS>` | 目标系统：`win2k`、`xp`、`vista`、`win7`、`win8`、`win10`、`20h1` | `xp` |
| `-a, --arch <ARCH>` | 目标架构：`x86`、`x64`、`arm64` | 当前宿主机架构 |
| `-r, --release` | 透传 `--release` 给 `cargo build` | 关闭 |
| `--lib` | 编译共享库（忽略 `--subsystem`） | 关闭 |
| `-s, --subsystem <SUB>` | 链接器子系统：`console`、`windows` | `console` |
| `--vc-ltl-only` | 仅启用 VC-LTL5（跳过 YY-Thunks） | 关闭 |
| `--vc-ltl-version <VER>` | 指定 VC-LTL5 版本 | `manifest.json` |
| `--yy-thunks-version <VER>` | 指定 YY-Thunks 版本 | `manifest.json` |
| `--target-dir <PATH>` | 指定 Cargo 输出目录 | `./target/win<os>_build` |
| `--cache-dir <PATH>` | 覆盖全局缓存目录 | 系统缓存目录 |
| `--offline` | 离线模式：仅使用本地缓存或环境变量，不联网下载 | 关闭 |
| `--dry-run` | 仅打印解析结果与即将执行的命令 | 关闭 |
| `-q, --quiet` | 隐藏 `thunk` 自身信息性输出 | 关闭 |

完整参数请运行 `thunk --help` 或 `thunk <子命令> --help`。

## 作为构建依赖使用（`thunk-rs`）

添加 `build-dependencies`：

```sh
cargo add thunk-rs --build
```

创建 `build.rs`：

```rust
fn main() {
    thunk::thunk();
}
```

默认启用 `xp` 与 `external-download`（未设置 `VC_LTL`/`YY_THUNKS` 且全局缓存中不存在时，使用 `curl` 和 `7z` 下载解压）。如需内置下载后端（不依赖外部工具）：

```toml
[build-dependencies]
thunk-rs = { version = "0.3", features = ["native-download"] }
```

如需完全离线且不编译任何下载后端（配合 `VC_LTL` / `YY_THUNKS` 或已存在的全局缓存使用）：

```toml
[build-dependencies]
thunk-rs = { version = "0.3", default-features = false, features = ["xp"] }
```

更多 feature 说明请参阅 [thunk-rs/README.md](./thunk-rs/README.md)。

## 环境变量

| 环境变量 | 说明 |
| --- | --- |
| `VC_LTL` / `YY_THUNKS` | 指向本地已解压的 VC-LTL5 / YY-Thunks 目录（跳过下载）。 |
| `VC_LTL_URL` / `YY_THUNKS_URL` | 覆盖下载地址（覆盖时跳过 manifest 的 SHA-256 校验）。 |
| `VC_LTL_DOWNLOAD_VERSION` / `YY_THUNKS_DOWNLOAD_VERSION` | 覆盖下载版本。 |
| `THUNK_CACHE_DIR` | 覆盖全局缓存目录。 |
| `THUNK_MANIFEST_URL` | 覆盖 `thunk cache update` 拉取的远端 `manifest.json` 地址。 |

## 目标支持情况

| 系统 | x86 | x64 | ARM64 |
| --- | --- | --- | --- |
| Windows 2000 | VC-LTL5 + YY-Thunks | 仅 VC-LTL5 | - |
| Windows XP | VC-LTL5 + YY-Thunks | VC-LTL5 + YY-Thunks | - |
| Windows Vista | VC-LTL5 + YY-Thunks | VC-LTL5 + YY-Thunks | - |
| Windows 7 | VC-LTL5 + YY-Thunks | VC-LTL5 + YY-Thunks | - |
| Windows 8 | VC-LTL5 + YY-Thunks | VC-LTL5 + YY-Thunks | - |
| Windows 10 (1507) | VC-LTL5 + YY-Thunks | VC-LTL5 + YY-Thunks | 仅 VC-LTL5 |
| Windows 10 (20H1) | VC-LTL5 + YY-Thunks | VC-LTL5 + YY-Thunks | 仅 VC-LTL5 |

## 致谢

本项目基于以下优秀的上游项目与 Rust 类库构建：

- [VC-LTL5](https://github.com/Chuyu-Team/VC-LTL5) — 面向旧版 Windows 的轻量 VC 运行库。
- [YY-Thunks](https://github.com/Chuyu-Team/YY-Thunks) — 用于补齐旧版 Windows 缺失 API 的链接对象文件。
- 核心 Rust 依赖：[clap](https://github.com/clap-rs/clap)、[anyhow](https://github.com/dtolnay/anyhow)、[serde](https://github.com/serde-rs/serde)、[serde_json](https://github.com/serde-rs/json)、[sha2](https://github.com/RustCrypto/hashes)，以及 `native-download` 使用的 [reqwest](https://github.com/seanmonstar/reqwest)、[sevenz-rust2](https://github.com/hasenbanck/sevenz-rust2) 和 [zip](https://github.com/zip-rs/zip2)。

## 贡献者

感谢所有为 `thunk` 做出贡献的开发者：

- [@In-line](https://github.com/In-line) — 下载后端 feature gate、依赖更新与 clippy 修复（#33）。
- [@stevefan1999-personal](https://github.com/stevefan1999-personal) — 纯 Rust 下载与解压实现基础（#17）。

完整列表见 GitHub [Contributors](https://github.com/felixmaker/thunk/graphs/contributors)。

## 许可证

遵循 [Apache-2.0](https://www.apache.org/licenses/LICENSE-2.0) 或 [MIT](https://opensource.org/licenses/MIT) 双重许可。
