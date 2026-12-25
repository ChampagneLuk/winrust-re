<h1 align="center">
  <img src="assets/icons/svg/app.svg" alt="WinRust:RE 标志" width="72" valign="middle"> WinRust:RE
</h1>

<p align="center">
  <img alt="Windows 10 和 11，x64" src="https://img.shields.io/badge/Windows-10%20%7C%2011%20x64-14b8a6?style=flat-square&logo=windows&logoColor=white&labelColor=0f172a">
  <img alt="用 Rust 2024 版编写" src="https://img.shields.io/badge/Rust-2024%20edition-14b8a6?style=flat-square&logo=rust&logoColor=white&labelColor=0f172a">
  <img alt="许可证：MIT 或 Apache-2.0" src="https://img.shields.io/badge/license-MIT%20%7C%20Apache--2.0-14b8a6?style=flat-square&labelColor=0f172a">
  <a href="https://github.com/limeflash/winrust-re/releases/latest"><img alt="最新版本" src="https://img.shields.io/github/v/release/limeflash/winrust-re?style=flat-square&label=release&color=14b8a6&labelColor=0f172a"></a>
  <a href="https://github.com/limeflash/winrust-re/releases"><img alt="所有版本的下载量" src="https://img.shields.io/github/downloads/limeflash/winrust-re/total?style=flat-square&color=14b8a6&labelColor=0f172a"></a>
  <a href="https://github.com/limeflash/winrust-re/stargazers"><img alt="GitHub 星标" src="https://img.shields.io/github/stars/limeflash/winrust-re?style=flat-square&color=14b8a6&labelColor=0f172a"></a>
</p>

<p align="center">
  <sub><a href="README.md">English</a> · <a href="README.ru.md">Русский</a> · <a href="README.ja.md">日本語</a> · <a href="README.pt-BR.md">Português (Brasil)</a> · 简体中文</sub>
</p>

<h2 align="center">用 Rust 重新打造你的 Windows 桌面。</h2>

<p align="center">
  任务栏、开始菜单、文件资源管理器、设置、任务管理器和 Windows 搜索，全部重做成由 GPU 绘制的小型原生程序，另外还有我们自己的终端和六个可选的 Windows 工具。不用 .NET，也不用 WebView：每个窗口都在几十毫秒内打开，浅色深色都是同一套设计，安装程序改动的一切都能一键还原。
</p>

<h3 align="center"><a href="https://github.com/limeflash/winrust-re/releases/latest"><ins>下载 WinRust:RE</ins></a> &nbsp;·&nbsp; <a href="#安装"><ins>安装</ins></a> &nbsp;·&nbsp; <a href="#功能"><ins>浏览功能 →</ins></a></h3>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: light)" srcset="docs/screenshots/hero-light.webp">
    <img src="docs/screenshots/hero.webp" width="960" alt="铺满屏幕的 WinRust:RE 开始菜单：顶部一排三个桌面，下面是搜索框、应用标签、带文件夹的应用网格、最近打开的文件，底部是任务栏">
  </picture>
</p>

<p align="center"><sub>本页所有图片都由程序自己在无窗口模式下用演示数据绘制（<a href="scripts/readme-shots.py">scripts/readme-shots.py</a>），并跟随你的 GitHub 主题切换。</sub></p>

<p align="center">最初是 WinRust 的分支，如今是独立的项目。<a href="#winrustre-与-winrust">两者的关系 →</a></p>

> [!WARNING]
> WinRust:RE 会关闭 Windows 搜索、隐藏任务栏，还可以代替资源管理器成为外壳。exe 没有代码签名，所以 SmartScreen 会发出警告。如果已开启系统保护，安装前会创建还原点，卸载时会撤销所有改动，但请先在备用电脑或虚拟机上试用。
>
> **请只从 [GitHub Releases](https://github.com/limeflash/winrust-re/releases) 下载。** WinRust:RE 没有官方网站：`winrust.com` 与本项目无关。

## 功能

<table>
<tr>
<td width="50%" valign="middle">

### 全屏的开始菜单

按下 Win，开始菜单铺满屏幕：顶部是你的桌面，可以搜索应用、文件和设置，还有你自己整理的应用标签。把一个应用拖到另一个上，就成了文件夹。

[源码 →](plugins/topbar/src/ui/start_panel.rs)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/start-light.webp"><img src="docs/screenshots/start.webp" width="100%" alt="正在为名为 Craft 的标签挑选应用的开始菜单：一格格应用磁贴中勾选了八个，上方是搜索框和 Done 按钮"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### 也可以是紧凑的开始菜单

同样的应用、标签和搜索，放进任务栏上方的一张卡片里，在任务栏设置中一个开关即可切换。两种大小的“所有应用”列表都可以保留 Windows 开始菜单里的文件夹。

[源码 →](plugins/topbar/src/ui/start_panel/compact.rs)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/start-compact-light.webp"><img src="docs/screenshots/start-compact.webp" width="100%" alt="任务栏上方卡片形式的紧凑开始菜单：搜索框、应用标签、夹有文件夹的应用网格、最近打开的文件和账户"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### 随心的任务栏

选择 Classic、Floating 或 Dock，放在每台显示器的底部、左侧或右侧，拖动固定的按钮调整顺序。在全屏视频上，把指针停在边缘，任务栏就会滑出来。可选的灵动岛会显示正在播放的内容、时钟和下一个提醒，在最大化窗口旁则收成一条细线。放不下的应用图标会变小，再放不下就收进“+N”；把文件拖到应用按钮上即可用它打开。并排贴靠的窗口可以从应用预览里一起恢复，任务栏右键菜单里有什么也由你决定。任务栏设置会用画面直接展示每个开关的效果，可以按名称找到任何设置，也可以把一页恢复为默认值，并能撤销。

[源码 →](plugins/topbar)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/bar-light.webp"><img src="docs/screenshots/bar.webp" width="100%" alt="任务栏设置的 What to show 页面：左侧是带图标的分区，上方是标签页，一条可点击图标的任务栏实时预览，以及搜索、任务视图和电脑负载的开关"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### 玻璃任务栏

打开后，桌面会模糊地透过任务栏显现：三种浓度，停靠栏图标四种尺寸，图标在指针下抬起，还可以要一个搜索框。在远程会话中、Windows 透明效果关闭时，以及按你的设置在使用电池时，它会变为不透明。

[源码 →](plugins/topbar/src/glass.rs)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/glass-light.webp"><img src="docs/screenshots/glass.webp" width="100%" alt="海景壁纸上的玻璃停靠栏和任务栏设置的 Glass 页面：停靠栏实时预览、玻璃开关、浓度、色调、发光边缘和使用电池时关闭模糊"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### 快速设置

Wi-Fi、蓝牙、夜间模式、声音、正在播放的媒体和电池，在任务栏上点一下就到。把磁贴拖到你想要的位置，面板会记住顺序。蓝牙有自己的页面，显示每个设备的电量；VPN、夜间模式强度和音量合成器也都在这里。

[源码 →](plugins/topbar/src/ui/quick_popup.rs)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/quick-light.webp"><img src="docs/screenshots/quick.webp" width="100%" alt="任务栏右端上方的快速设置：Dark style 磁贴被拿起、拖向第二个位置，其余磁贴变暗"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### 时钟旁的日历

粘贴 Google、iCloud 或 Outlook 日历的 iCal 地址，或任意 .ics 订阅，当天的日程就排在提醒旁边。只读；地址在你的电脑上加密保存。

[源码 →](plugins/topbar/src/calendars.rs)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/calendar-light.webp"><img src="docs/screenshots/calendar.webp" width="100%" alt="时钟上方的日历面板：带标记的月份、来自工作和家庭日历的今日日程，以及添加提醒的输入框"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### 剪贴板历史

资源管理器不是外壳时，按 Win+V 打开最多 25 条文本、链接、代码和图片。要保留的可以固定，点一下即粘贴。内容只存在内存中，程序标记为私密的复制不会记录。

[源码 →](plugins/topbar/src/ui/clip_panel.rs)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/clipboard-light.webp"><img src="docs/screenshots/clipboard.webp" width="100%" alt="剪贴板卡片中的三条内容：一个链接、一张 1920×1080 的图片和一条备注，以及 Clear all 按钮"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### 以块呈现的终端

每条命令都以块的形式返回，附带文件夹、分支、退出码和 "Did you mean" 建议。把窗口拆分成多个窗格，在输出中查找，所有操作都能在命令面板（Ctrl+Shift+P）中找到。

[源码 →](plugins/rust-term)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/terminal-light.webp"><img src="docs/screenshots/terminal.webp" width="100%" alt="拆分为两个窗格的终端：左边是 git status、带一条警告的 cargo 构建和带 Did you mean cargo test 建议的失败命令等块，右边是在自己窗格中运行的 htop"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### 文件管理器

用标签页和预览窗格浏览，像打开文件夹一样打开 .zip，复制成千上万个小文件的速度约为资源管理器引擎的七倍。重命名、复制和移动不会不经询问就顶替另一个文件。它还能绘制你的桌面。你固定的文件夹在侧栏里自成一组。

[性能数据 →](#性能数据)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/explorer-light.webp"><img src="docs/screenshots/explorer.webp" width="100%" alt="打开图片文件夹的文件管理器，左侧是驱动器及其可用空间，右侧是所选照片的预览"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### 搜索与撤销

搜索在后台进行，支持 * 和 ?，范围可选当前文件夹、所在驱动器或整台电脑。Ctrl+Z 和 Ctrl+Y 撤销和重做重命名、移动、复制以及删除到回收站。

[源码 →](plugins/rust-explorer)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/explorer-search-light.webp"><img src="docs/screenshots/explorer-search.webp" width="100%" alt="文件管理器中的搜索结果，上方是 This folder、Drive C: 和 This PC 三个范围"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### 可以暂停的复制

显示当前文件、速度、剩余时间和队列，可以暂停和取消。失败的文件连同原因留在列表里，“重试”只复制没有到达的文件。

[源码 →](plugins/rust-explorer/src/fm/jobview.rs)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/explorer-copy-light.webp"><img src="docs/screenshots/explorer-copy.webp" width="100%" alt="文件管理器正在复制文件夹：底部面板显示当前文件、684 个文件中的 315 个、速度、剩余时间以及 Pause 和 Cancel 按钮"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### 设置

调整分辨率、缩放、亮度和 HDR，切换声音设备并设置每个应用的音量，连接 Wi-Fi，配对蓝牙时先核对配对码再连接。分辨率或缩放的更改如果不确认，15 秒后会自动恢复。许多页面可以一键恢复为 Windows 的初始值，并且可以撤销。

[源码 →](plugins/rust-settings)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/settings-light.webp"><img src="docs/screenshots/settings.webp" width="100%" alt="设置中的蓝牙页面：左侧是分区，上方是 Network 和 Bluetooth 标签页，下面是已配对的耳机、鼠标和键盘卡片，其中两个显示电量"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### 自己的快捷键

在一个页面里更改、关闭或恢复 WinRust 的快捷键。Windows 需要的组合或已被其他操作占用的组合会被拒绝，并说明原因。

[源码 →](common/src/keys.rs)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/shortcuts-light.webp"><img src="docs/screenshots/shortcuts.webp" width="100%" alt="设置中的 Shortcuts 页面：操作列表，每项都有按键组合和 Change 按钮"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### 动态壁纸

把你自己的视频放在桌面图标后面，每台显示器可以不同。在全屏窗口下、锁屏时和省电模式下会停住。装有 Wallpaper Engine 时，也可以在这里选择它的壁纸。

[源码 →](plugins/rs-wallpaper)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/wallpapers-light.webp"><img src="docs/screenshots/wallpapers.webp" width="100%" alt="设置中的 Personalization 页面：显示器 1 正在播放动态壁纸 Northern lights over the bay，下面是大小、音量和速度"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### 一页看安全

Windows 安全中心报告的状态、Defender 的快速、完整和文件夹扫描、威胁历史和从隔离区还原。这个页面从不关闭防护。

[源码 →](plugins/rust-settings/src/security.rs)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/security-light.webp"><img src="docs/screenshots/security.webp" width="100%" alt="设置中的 Security 页面：Protected，杀毒、防火墙和实时防护均已开启，以及快速、完整和文件夹扫描按钮"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### 任务管理器

按应用分组查看进程的 CPU、内存、磁盘、网络和 GPU，一次结束整个进程树，还能找出哪个启动项拖慢了开机、拖慢了多久。有窗口的程序排在前面，指针停在列表上时顺序保持不变。按 Ctrl+Shift+Esc 打开。优先级规则能让某个程序每次都以你设定的优先级启动。

[源码 →](plugins/rtaskmgr-win32)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/taskmgr-light.webp"><img src="docs/screenshots/taskmgr.webp" width="100%" alt="任务管理器的进程页面：按应用分组的 CPU、内存、磁盘、网络和 GPU 占用，列表上方有一条关于未签名进程的警告"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### 加速

切换到游戏或工作模式，用不到的后台服务就会停止，切换回来时再重新启动。每项调整都需要你主动开启，卸载时全部撤销。

[对 Windows 的更改 →](#对-windows-的更改)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/taskmgr-speed-light.webp"><img src="docs/screenshots/taskmgr-speed.webp" width="100%" alt="任务管理器的加速页面：Normal、Game、Work 三个模式，带 Clear cache 按钮的内存条，以及每项都有开关的调整列表"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### Windows 工具，重新做过

记事本、计算器、事件查看器、设备管理器、注册表编辑器和磁盘管理，每个都是可选的，并在 Windows 自带程序的位置打开。卸载其中一个，Windows 自带的程序就回来了。

[对 Windows 的更改 →](#对-windows-的更改)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/events-light.webp"><img src="docs/screenshots/events.webp" width="100%" alt="打开 System 日志的事件查看器：左侧是日志和错误数，中间是按天分组的事件，选中了 Windows Search 服务的错误，右侧是它的详细信息"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### 截图与录屏

按 Win+Shift+S 截取区域、窗口或整个屏幕，按 Win+Shift+R 录制为 MP4，可以选择同时录下麦克风。选择框永远不会出现在录像里。截取之前可以用画笔、方框、箭头和模糊标注选区，把它固定在窗口最前，或复制其中的文字。

[源码 →](plugins/topbar/src/snip.rs)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/capture-light.webp"><img src="docs/screenshots/capture.webp" width="100%" alt="变暗桌面上的截图选择器：选中的区域及其尺寸，上面有红色方框、黄色箭头、蓝色线条和一处模糊，顶部有 Region、Window、Full screen 选项，选区旁有 Copy 和 Done"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### 按你的方式截图

选择按键、剪贴板、文件或两者、文件夹、文件名模板以及 PNG、JPG 或 WebP。可以上传到你自己的服务器，默认关闭。

[源码 →](plugins/topbar/src/ui/settings_panel/shot_page.rs)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/shot-settings-light.webp"><img src="docs/screenshots/shot-settings.webp" width="100%" alt="任务栏设置中的 Screenshots 页面：截图键、保存位置、文件夹和文件名模板"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### WinRust Disk

用矩形地图看清是什么占满了磁盘，几秒内直接从 NTFS 主文件表读取，然后删除不需要的东西。系统文件夹会被拒绝删除。

[源码 →](plugins/winrust-disk)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/disk-light.webp"><img src="docs/screenshots/disk.webp" width="100%" alt="WinRust Disk 把 C 盘显示为按类型着色的文件夹树状图，右侧一栏是总计和最大的文件夹"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### 磁盘管理

按比例画出磁盘和卷。可以调整大小、新建卷、改盘符、改卷标和格式化；Windows 赖以运行的卷被锁定，删除或调整大小时要求输入盘符。

[源码 →](plugins/rs-diskmgmt)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/diskmgmt-light.webp"><img src="docs/screenshots/diskmgmt.webp" width="100%" alt="磁盘管理，两块磁盘按比例绘制：卷显示为彩色条，下方是带可用空间的卷列表，右侧是选中的卷 Data (D:)，有 Extend、Resize、Change letter、Change label、Format 和 Delete volume"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### 照片查看器

大约 47 毫秒打开一张图片：窗口还在创建时图片就已开始解码。浏览缩略图条，查看详细信息，一键设为壁纸。

[源码 →](plugins/photoview)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/photos-light.webp"><img src="docs/screenshots/photos.webp" width="100%" alt="显示一张发光抽象壁纸的照片查看器，下方是缩略图条，右侧是尺寸、颜色和 Set as wallpaper 按钮"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### 视频播放器

基于 Windows 自带解码器的小巧播放器：拖动进度时的预览、字幕、倍速、以文件夹为播放队列、迷你播放器。HEVC 和 AV1 需要 Store 中的扩展；可选的 mpv 引擎在计划中。

[源码 →](plugins/videoview)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/video-light.webp"><img src="docs/screenshots/video.webp" width="100%" alt="暂停中的视频播放器：带字幕的极光画面，下方是按章节分段的进度条和按钮，右侧是文件夹中五个视频的播放队列"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### 可以撤销的安装程序

打开你想要的程序，每个都有实时预览，支持五种语言。Remove all 会让 Windows 恢复原样，所有保存的值都会还原。Update 可以更新所有已安装的内容，也可以只更新你选的模块。

[安装 →](#安装)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/installer-light.webp"><img src="docs/screenshots/installer.webp" width="100%" alt="显示 Windows tools 分组的安装程序：带开关的 rs-notepad、rs-calc、rs-regedit、rs-events、rs-devices 和 rs-diskmgmt，右侧是记事本的预览，底部是 Remove all、Update 和 Install 按钮"></picture>
</td>
</tr>
</table>

**Windows 工具**（安装程序里的“Windows tools”分组，开启前不会安装）：

- **记事本**（rs-notepad）：标签页、查找替换、转到行，保持文件读入时的编码，半秒打开 50 MB 的文件，未保存的标签页以草稿保留。
- **计算器**（rs-calc）：标准、科学、程序员和换算，64 位十进制运算，所以 0.1 + 0.2 等于 0.3。
- **事件查看器**（rs-events）：所有 Windows 日志、筛选、事件详情；System 日志的前几行几毫秒就能显示。
- **设备管理器**（rs-devices）：设备树、属性、启用、禁用、卸载和驱动程序操作；Windows 需要的设备不能被禁用或卸载。
- **注册表编辑器**（rs-regedit）：支持每种值类型的编辑器、查找、.reg 导入和导出；每次删除、重命名和导入前都会先备份，可在 Backups 页面还原。没有管理员权限时只能修改 HKEY_CURRENT_USER。
- **磁盘管理**（rs-diskmgmt）：把磁盘和卷画成地图；调整大小、新建卷、删除、盘符、卷标、格式化。Windows 赖以运行的卷和系统分区被锁定；删除或调整大小时要求输入盘符。

**还包括：**

- **毫秒级搜索**：Alt+Space 直接从主文件表搜索所有 NTFS 驱动器，并通过更改日志保持最新。在右键菜单里固定一个结果，它就排在最前；设置里的 Search 页可以列出要跳过的文件夹。`*.mp3` 按扩展名查找，Win+R 可以按名称启动应用。
- **通知与日历**：日历上方的通知中心，显示 WinRust 自己的通知和托盘图标的气泡提示，并有免打扰模式。可以给日历上的任何一天添加提醒，到点时任务栏会通知你。
- **任务栏上**：运行中应用下方的标记（每个应用一种颜色）、程序加在图标上的角标、Discord 的未读数、应用请求注意时的小圆点，以及负载旁边的网速和（开启后）GPU，各带详情卡片。
- **表情和符号**：Win+. 或 Win+; 打开选择器，有肤色、符号、搜索和最近使用，并插入你正在输入的窗口，不需要资源管理器。
- **窗口触手可及**：任务视图把每个窗口显示为实时画面，Alt+Tab，任务栏按钮上的跳转列表和预览，Win+X，Win+1..9，没有资源管理器时还有 Win+方向键、Win+M 和 Win+Home。把窗口拖到屏幕边缘或角落时，会显示它将停在哪里。
- **我们自己的快捷键**：Win+T 或 Ctrl+Alt+T 打开终端（文件管理器里的"在终端中打开"也一样），Ctrl+Alt+W 平铺打开的窗口，在文件管理器中按 ` 在当前文件夹打开终端，没有资源管理器时，触控板三指可以打开搜索、显示桌面或切换窗口。
- **你的外观**：浅色、深色或自动，五种强调色或任意颜色，任务栏的不透明度和大小，自动隐藏，保存整套外观的模板，动画完整、减弱或关闭，五种语言即时切换，每个程序和任务栏上的 Windows 工具都有我们自己的图标。
- **签名更新**：计划任务检查本仓库的发布版本，验证 ed25519 签名的清单和每个文件的 SHA-256，绝不安装更旧的版本。
- **不需要资源管理器的外壳**：rs-shell 维持会话（桌面、自启动、登录），reshell 让 Win+D、Win+E 和 Win+I 照常工作，并在任务栏崩溃时恢复系统任务栏，再重新启动任务栏。
- **清理工具**：rs-du 清理缓存并隔离 30 天；在命令行中，debloat 关闭遥测、Copilot、Recall 和广告（可撤销），purge 删除预装的 Store 应用（不可撤销，会先列出）。

---

## 安装

1. 从[最新版本](https://github.com/limeflash/winrust-re/releases/latest)下载 `WinRust.exe`（Windows 10 或 11，x64），或[自行构建](#构建)。
2. 以管理员身份运行。SmartScreen 会提示 exe 未签名：**更多信息 → 仍要运行**。
3. 窗口打开时已开启推荐的程序：任务栏、搜索、任务管理器、设置、终端、WinRust Disk、照片查看器和视频播放器，资源管理器保持不变。想让 rust-explorer 成为外壳就打开它，关掉不需要的，然后按 **Install**。组件按正确顺序安装；某个失败不会影响其他组件，最后一页列出每个组件的结果。Windows 工具（记事本、计算器等）在单独的分组里，开启前不会安装。

如果 UAC 要求输入其他管理员的密码，你的个人设置仍会写给当前登录的用户；如果安装程序无法确定是谁，它会在改动任何内容之前停止。

**更新。** 计划任务 `WinRust-update` 在开机时和每天一次检查新版本。正在运行的程序会在下次启动时切换到新版本。要关闭更新，运行 `plugin-launcher autoupdate off`（`on` 可恢复；该选择保存在 `HKLM\...\Uninstall\WinRust\AutoUpdate`，重新安装后依然有效）；要手动更新，运行更新的 `WinRust.exe` 并按 **Update**。日志：`%ProgramData%\plugin-launcher\install.log`。

**卸载。** 在安装程序中按 **Remove all**，或在 **设置 → 应用 → 已安装的应用 → WinRust → 卸载**，即可恢复 Windows 搜索、任务栏、资源管理器和各项服务。卸载单个组件：`plugin-launcher uninstall <名称>`。没有任务栏也没有桌面了？按 Ctrl+Alt+Del → 任务管理器 → 运行新任务 → `explorer.exe`，然后运行安装程序并按 Remove all。

### 对 Windows 的更改

| 组件 | 更改 |
|---|---|
| rust-search | 关闭 Windows Search 服务，阻止 SearchHost.exe，隐藏任务栏的搜索框 |
| rtaskmgr | `taskmgr.exe` 被重定向到它（系统文件不变）；安装 rs-du；加速页面的开关需主动开启，卸载时撤销 |
| topbar | 隐藏系统任务栏；安装 reshell、rs-du 和可选的 PowerShell 配置文件片段（`zoxide`、`rg`、`eza`、`bat`，缺少时不起作用） |
| rust-explorer | 文件夹在它里面打开；资源管理器不再是外壳（任务栏出错时会恢复）；全新安装时，在能备份原值的前提下调整 InventorySvc、DoSvc 和 svchost 拆分阈值。需要 topbar |
| 设置、终端、Disk、照片查看器、视频播放器 | 只有自己的文件和一个开始菜单快捷方式，照片查看器和视频播放器各有一个"打开方式"条目；选了动态壁纸时，其播放器会在登录时启动 |
| Windows 工具：记事本、计算器、注册表编辑器、事件查看器、设备管理器、磁盘管理（可选） | 每个都有自己的文件夹和一个开始菜单快捷方式。`notepad.exe`、`calc.exe`、`regedit.exe` 和 `eventvwr.exe` 被重定向到它们（系统文件不变），事件查看器、设备管理器和磁盘管理也能从各自的 `.msc` 打开：只要其中一个已安装，就由小巧的 rs-mmc 代替 `mmc.exe`，并把其他所有控制台交给真正的 mmc。重定向只在新 exe 成功启动一次之后才写入，卸载时恢复之前的值 |
| debloat（命令行） | 服务和策略；旧值会保存，卸载时恢复 |
| purge（命令行） | **不可撤销。** 为所有用户并从系统映像中删除预装应用；单独运行 `purge.exe` 只会列出 |

原始值保存在 `HKLM\SOFTWARE\plugin-launcher\<组件>`；系统文件只会被绕过，从不删除。

---

## 架构设计

1. **所有程序共用一层绘制。** `ui/`（`winrust-ui`）是我们自己的：Direct2D 和 DirectWrite，任务栏及其面板用 DirectComposition，带贴靠布局的窗口边框，以及逻辑可以脱离窗口测试的控件。
2. **可测试的画面。** 每个窗口都能不开窗口就把自己画成 PNG（`--render`），在两种主题下走遍所有状态（`--render-all`），与真实绘制路径对照（`--selftest`），并测量帧时间（`--bench`）。
3. **不需要资源管理器的外壳。** rust-explorer 作为外壳时，由 `rs-shell` 维持会话。只能在资源管理器下打开的 Windows 页面，会在打开期间借用资源管理器，并使用你的普通权限。
4. **启动的程序使用普通权限。** 任务栏可以以提升权限运行，但它启动的程序拿到的是会话自己的令牌，你的应用永远不会继承管理员权限。
5. **事件驱动，而非轮询。** 任务栏跟踪窗口事件而不是定时枚举窗口，文件夹的变化通过通知获得，没有变化时什么也不绘制。
6. **一切都能撤销。** 每个原始值在修改前保存，卸载时恢复；任务栏崩溃时，reshell 会恢复系统任务栏。

```mermaid
flowchart LR
  installer["WinRust.exe<br/>安装 · 更新 · 撤销"]
  subgraph shell["外壳"]
    bar["topbar<br/>任务栏 · 开始 · 面板"]
    rsshell["rs-shell<br/>维持会话"]
    reshell["reshell<br/>快捷键 · 看门狗"]
    explorer["rust-explorer<br/>文件 · 桌面"]
  end
  subgraph apps["应用"]
    term["rs-term<br/>终端"]
    settings["rust-settings"]
    taskmgr["rtaskmgr"]
    search["rust-search"]
    disk["WinRust Disk"]
    photos["照片查看器"]
    video["视频播放器"]
    tools["Windows 工具<br/>记事本 · 计算器 · 事件<br/>设备 · 注册表 · 磁盘"]
  end
  ui[("winrust-ui<br/>Direct2D · DirectComposition · 控件")]
  installer -- "安装并保存原始值" --> shell
  installer --> apps
  reshell -- "恢复系统任务栏" --> bar
  rsshell -- "维持桌面，借用资源管理器" --> explorer
  shell --> ui
  apps --> ui
```

## 性能数据

一台机器（Windows 11，Ryzen 笔记本，NTFS SSD）；只代表数量级，不是实验室结果。

| 项目 | Windows | WinRust:RE | |
|---|---|---|---|
| 在整个 C: 中查找文件（rust-search 对比在一个文件夹上运行 `dir /s`） | 8,340 ms | 45 ms | **快 185 倍** |
| 复制 5,000 个小文件，约 160 MB（自研复制器对比 IFileOperation） | 16.3 s | 2.3 s | **快 7 倍** |
| 把同样的文件打包成 ZIP（对比 `Compress-Archive`） | 48.4 s | 0.75 s | **快 64 倍** |
| 复制一个 1 GB 的文件 | 0.58 s | 0.60 s | 相同 |
| 文件管理器 exe | 3,280 KB（explorer.exe） | 2,512 KB | 小 23% |
| 任务管理器 exe | 5,791 KB（Taskmgr.exe） | 2,020 KB | 小 65% |

搜索读取现成的 MFT 索引（约 50 MB 内存），而 `dir` 要遍历磁盘。复制和 ZIP 的数据来自 `cargo test -p rust-explorer --release bench -- --ignored`。

---

## 开发者指南

```
src/          安装程序（plugin-launcher.exe，发布为 WinRust.exe）：PLUGINS 表、install/、update/、ui/
common/       winrust-common：语言（t!/tf!）、样式与配色、注册表、进程、MFT 读取
ui/           winrust-ui：窗口宿主、Direct2D/DirectComposition 渲染器、控件、--render/--selftest/--bench
plugins/      每个程序一个 crate：topbar、rust-explorer、rs-shell、rust-settings、rs-wallpaper、rtaskmgr-win32、winrust-disk、photoview、
              videoview、rust-term、rust-search（独立 workspace）、rs-du、debloat、purge、
              rs-notepad、rs-calc、rs-events、rs-devices、rs-regedit、rs-diskmgmt、rs-mmc（Windows 工具）
ReShell/      reshell：桌面快捷键和任务栏看门狗
scripts/      构建、更新单个插件、发布、图标、README 图片
```

### 构建

Windows x64，带 MSVC 工具链的 Rust 1.100+。

```powershell
powershell -ExecutionPolicy Bypass -File scripts\build-all.ps1   # 插件 -> payload\ -> target\release\plugin-launcher.exe
cargo test --workspace --release                                   # 以及：cd plugins\rust-search; cargo test --release
```

`build-plugins.ps1` 只构建插件，`update-plugin.ps1 <插件>` 重新构建并重装一个插件，`user-mode.ps1` 无需管理员权限在资源管理器之上运行外壳组件，`readme-shots.py` 绘制本页图片。

### 不运行即可查看窗口

```powershell
target\release\topbar.exe --render-panel out.png start state=picker scale=1.5
target\release\rs-term.exe --render out.png state=blocks light
target\release\rtaskmgr-win32.exe --render-all shots\        # 所有状态，深色和浅色，1x 和 1.5x
```

### 命令行（管理员）

```
plugin-launcher list
plugin-launcher install <插件>... --yes     (或 `all`；不加 --yes 只打印警告)
plugin-launcher install <插件>... --dry-run --json   (install 将执行内容的 JSON，按顺序；不改动任何内容；两个参数都必须)
plugin-launcher uninstall <插件>
plugin-launcher rollback --yes                (全部移除)
plugin-launcher autoupdate                    (立即检查一次更新)
plugin-launcher autoupdate now                (自动更新关闭时也检查；安装前会询问)
plugin-launcher autoupdate on|off            (自动更新的开关)
```

添加插件：在 `plugins/` 中新建 crate，在 `payload.txt` 中加一行，在 `src/install/` 中写一对先保存原始值的 install/uninstall，并在 `PLUGINS` 中加一项。

---

## WinRust:RE 与 WinRust

WinRust:RE 始于 2026 年 11 月，最初是 [WinRust](https://github.com/HuhDept/WinRust) 的分支，如今是独立的项目。

| | |
|---|---|
| **代码** | 约 280,000 行 Rust。分支时只有 45,000 行，其中一半以上已不复存在。 |
| **设计** | 所有窗口统一的自有外观，以及自己的绘制层。 |
| **决策** | 自己的计划、代码结构、发布和版本号。 |
| **许可证与规则** | 以本仓库所载为准：[MIT](LICENSE-MIT) 或 [Apache-2.0](LICENSE-APACHE)。即使 WinRust 更改其许可证、声明或规则，我们的也不变。 |

适合我们的想法或修复会借鉴过来，并在代码中注明。WinRust:RE 的问题和想法请提交到[我们的 issues](https://github.com/limeflash/winrust-re/issues)。

## 致谢

WinRust:RE 由 Lemxy 和 HuhDept 的 [WinRust](https://github.com/HuhDept/WinRust) 发展而来。安装程序的基础、rust-search、文件复制器以及早期大部分系统层面的工作来自该项目及其[贡献者](CONTRIBUTORS.md)。谢谢！

## 许可证

可任选 [MIT](LICENSE-MIT) 或 [Apache-2.0](LICENSE-APACHE)。
