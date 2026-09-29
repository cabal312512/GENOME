# GENOME

一个小巧的离线图像与素材创作工具。默认英文、浅色，支持中英日韩四语言和青绿色明暗主题。

[下载最新版](https://github.com/cabal312512/GENOME/releases/latest) · [English](../README.md) · [指南](USAGE.md)

![界面](media/create-light.png)

## 下载与运行

Windows 10/11 x64，正常支持 OpenGL 2.1 的显卡驱动。推荐下载 `windows-x64.zip`，
解压运行 `genome.exe`。不需要安装器、管理员权限、开发工具、模型或后台服务。
设置保存在程序旁，请放在可写目录。右上角设置可以切换语言。

- **便携 ZIP**：程序、说明、许可证，推荐选择。
- **单独 EXE**：同一个程序，直接运行。
- **Compact ZIP**：功能相同、体积更小，拟合速度可能较慢。
- **Examples ZIP**：配方、PNG、图集、SVG 和可离线播放的 HTML 示例。
- **SHA256SUMS.txt**：文件校验值。源码 ZIP / TAR.GZ 由 GitHub 提供。

目前程序没有代码签名。只提供 Windows x64 发行版，不将未经验证的平台列为支持。

## 能做什么

**重建**：尝试 32 B 到 16 KiB 的完整文件预算，圈选优先保护区域，查看指令的真实字节贡献。

**创作**：从重复图案拟合配方，改变颜色、密度、倾斜、弯曲和变体，平铺预览、循环动画并独立导出。
像素画支持网格与限色、保护、手绘修正、调色板编辑、合并、清理和撤销。

**实验**：按全图、保护区、边缘误差寻找已找到的最小文件；在实际字节数不增加的前提下重新分配细节。

动画是设计的周期运动，不是从照片推断真实运动。配方不适合所有图片；普通照片在较高预算下
通常用 PNG/WebP 保存更好。失败与实际对照见 [BENCHMARKS](../BENCHMARKS.md)。

## 构建与许可

运行 `scripts/bootstrap.ps1`、`scripts/build.ps1 -Test`。开发工具放在项目 `.tools` 内，
不更改全局 PATH；普通用户无需安装这些工具。

[MIT License](../LICENSE)，Copyright © 2026 Cabal。第三方组件遵循各自许可证。
