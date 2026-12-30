# RSTempoHub

RSTempoHub 是一款面向 EDIFIER 桌面音频设备的本地控制中心，使用 **Rust + [CPUI](https://crates.io/crates/cpui)** 编写，通过 Windows USB-HID 与本机设备直接通信。程序为单文件绿色版，无需安装、无需登录账号，也不依赖 Python 或 VC 运行库。

---

## 功能特性

- **深色高质感界面**：自绘品牌标志、渐变 Hero 卡片、动态均衡器 / 灯效预览画布、分组选项卡片、右下角 Toast 提示。
- **中文界面，简单直接**：左侧导航（概览 / 降噪 / 音效 / 场景 / 灯光 / 设置），每页只显示当前设备实际支持的功能。
- **按设备能力自适应**：连接后读取设备能力信息，根据设备支持的降噪、EQ、场景、灯效类型动态生成对应选项。
- **本机直连、即连即用**：连接后自动读取设备名称、MAC、固件版本、电量，以及降噪 / 音效 / 场景 / 灯效 / 低音 / 音量等当前状态。
- **参数自动保存**：任意调节立即写入 `%APPDATA%\RSTempoHub\settings.json`，按设备（MAC 优先）分别保存。
- **开机自启动 + 自动恢复**：登录 Windows 后自动启动、自动连接，并把上次保存的降噪、音效、场景、灯效、低音、音量重新应用到设备。
- **无设备也能体验**：`--demo` 演示模式在内存中模拟一台 Halo Space，可完整体验界面、参数调节、保存与自动恢复流程。
- **单文件可移植**：纯 Rust 实现，无额外 DLL 依赖，复制 exe 即可运行。

---

## 运行环境

- Windows 10 / 11（64 位）
- 一条支持数据传输的 USB 线（仅充电线无法识别设备）
- EDIFIER 设备（USB VID `0x2D99`）

---

## 快速开始

1. 双击 `RSTempoHub.exe` 运行。
2. 用支持数据传输的 USB 线连接 EDIFIER 设备，应用会自动扫描并连接，识别型号后进入「概览」页。
3. 在左侧切换页面进行调整：
   - **概览**：电量、音量、降噪 / 音效 / 场景 / 灯效 / 低音摘要卡片、自动恢复开关。
   - **降噪**：深度降噪、舒适降噪、防风噪、环境声（可调环境声级别 -6 ~ +6）、降噪关（按设备支持情况显示）。
   - **音效**：设备内置 EQ 预设（如纯正 / 动感 / 古典 / 摇滚……按设备支持的 EQ 类型显示）。
   - **场景**：音乐模式 / 游戏模式 / 空间音频等（按设备支持的场景类型显示）。
   - **灯光**：灯效选择、RGB 颜色（预设色板 + 三路滑块）、亮度、速度，实时预览。
   - **设置**：开机自启动、连接后自动应用、蓝牙名称修改、已保存配置管理、打开数据目录、关于信息。

若当前没有设备，界面会显示「连接你的 EDIFIER 设备」引导页，可直接点击 **进入演示模式**，或点击 **重新扫描**。

---

## 命令行参数

命令行参数可组合使用：

```powershell
RSTempoHub.exe                  # 正常启动：扫描并连接本机 EDIFIER 设备
RSTempoHub.exe --demo           # 演示模式：模拟 Halo Space（PID 57416）
RSTempoHub.exe --startup        # 开机自启动入口：连接后自动恢复已保存参数
RSTempoHub.exe --startup --demo # 在演示模式下验证“启动即恢复”
```

---

## 开机自启动与自动恢复

1. 在「设置 → 开启开机自启动」打开开关，应用会写入：

   ```
   HKCU\Software\Microsoft\Windows\CurrentVersion\Run
       RSTempoHub = "<当前 exe 完整路径>" --startup
   ```

   关闭开关时删除该值；界面下方会实时显示当前注册的命令。
2. Windows 登录后由该启动项运行 `RSTempoHub.exe --startup`。
3. 启动后后台线程枚举并连接设备（`--demo` 时连接模拟设备），连接成功即：
   - 读取设备名称、MAC、固件版本与当前状态；
   - 等待设备信息就绪（取不到 MAC 时以 `pid:<PID>` 作为档案键）；
   - 若「连接后自动应用上次保存的调节」已开启且存在该设备档案，则按设备支持能力逐项下发：
     降噪、EQ、场景、灯效、低音、音量；
   - 弹出提示“已自动应用上次保存的设置”，随后重新查询设备状态以确认生效。
4. `--startup` 启动时会额外提示“已通过开机自启动启动”。窗口仍会正常显示（不隐藏到托盘）。

> 每个调节项独立保存：只有保存过的项才会被恢复；例如从未调过音量，就不会覆盖设备当前音量。

---

## 设置文件

位置：`%APPDATA%\RSTempoHub\settings.json`（UTF-8，格式化 JSON）。示例：

```json
{
  "auto_apply": true,
  "profiles": {
    "mac:2D:99:10:20:30:40": {
      "display_name": null,
      "bt_name": "Edifier Halo Space",
      "pid": 57416,
      "anc": { "anc_type": 16, "index": 3, "db": 3 },
      "eq": { "eq_type": 7, "index": 1 },
      "scene": { "scene_type": 1, "index": 1 },
      "light": { "array_type": 3, "effect": 1, "r": 255, "g": 102, "b": 196, "brightness": 80, "speed": 5 },
      "bass": { "level": 3 },
      "volume": { "volume": 16 }
    }
  }
}
```

- 档案键：优先 `mac:<设备 MAC>`，其次 `pid:<PID>`。
- 在「设置」中可查看已保存设备与已保存项数量，并删除某个设备的档案（删除后再次连接不再自动恢复）。
- 蓝牙名称修改会下发到设备，长度上限取决于设备支持（24 / 30 / 29 / 35 字符）。

---

## 支持的设备

内置产品目录（USB VID 均为 `0x2D99` / 11673）：

| PID（十进制） | 型号 |
| --- | --- |
| 41059 | Halo Soundbar |
| 57416 | Halo Space |
| 57417 | Halo Space Dongle |
| 41076 | M30 Plus |
| 41090 | QS30 |
| 41057 | M30SW |
| 41075 | Halo Soundbar Max |
| 41104 | Halo 2.0 SE |
| 57431 | Evo Space |
| 41217 | QR30 |
| 41287 | Halo PixelBar AI |
| 41318 | M30 II |

- 连接后按设备实际返回的能力信息显示对应页面与选项。
- 未在内置目录中的 EDIFIER 设备（VID `0x2D99`）也会尝试连接，并以 `PID <n>` 显示。
- 演示模式固定模拟 Halo Space（PID 57416）。

---

## 暂未支持的功能

- 账号登录、云同步、AI 助手 / AI 翻译、QQ 音乐等在线内容；
- 固件 DFU 升级；
- 音乐律动 / 麦克风律动等依赖实时音频流的功能；
- 多点连接、均衡器自定义曲线编辑、提示音开关 / 音量、自动关机等次要设置项。

---

## 从源码构建

环境：Rust `stable`（Windows 10/11）。

```powershell
cd RSTempoHub
cargo test            # 运行单元测试
cargo build --release # 产物：target\release\RSTempoHub.exe
```

依赖（见 `Cargo.toml`）：

- `cpui = "0.4.3"`、`cpui-icons = "0.4.3"` —— 界面与图标；
- `serde` / `serde_json` —— 设置持久化；
- `windows-sys = "0.61"` —— Win32 HID、注册表、Shell 打开目录。

---

> RSTempoHub 为独立开发的第三方工具，与漫步者（EDIFIER）官方无关。
