---
title: 快速开始
description: 第一次打开 Codex Quota，查看本机用量，连接额度来源并设置提醒。
---

## 查看本机用量

在「用量」选择「7 天」，查看本机已有会话的 Token 用量和估算费用。无需开启额度监测。[没有记录？](faq/#用量页没有记录先看哪里)

## 查看剩余额度

在「设置 → 监测与通知」中选择需要的服务。

### ![](images/readme/codex.svg)Codex 额度

用当前系统用户在 [Codex CLI](https://learn.chatgpt.com/docs/codex/cli) 登录 ChatGPT。Windows 请使用原生版 CLI。开启「Codex 额度监测」后，到「额度」查看余量和重置时间。[读取失败？](faq/#codex-额度读取失败或显示过期怎么办)

### ![](../src/assets/antigravity.svg)Antigravity 额度

开启「Antigravity 额度监测」，[选择额度来源](quota/#antigravity-额度)。可用已同步额度的 IDE、已打开「设置 → 模型」的独立桌面 App，或已登录的 CLI。

首次读取成功后，「额度」页才会显示卡片。若未显示，在监测设置中查看状态，按提示操作后点击「重新读取」。[仍然看不到额度？](faq/#为什么看不到-antigravity-额度卡片)

## 日常使用

- [查看 Codex 本轮用量](analysis/#选择统计范围)，找出消耗最多的项目。
- [从用量峰值找到记录](analysis/#从用量峰值找到记录)，核对单次请求的费用。
- [设置菜单栏或系统托盘](quota/#菜单栏与系统托盘)，关窗后继续查看额度。
- [设置提醒](notifications/)，在 Codex 剩余额度低于阈值时收到通知。

## 统计口径与数据

「额度」读取当前账号的剩余量。「用量」统计这台电脑上的记录，可能包含多个账号。估算费用按模型 API 单价计算，不代表订阅账单。[查看数据来源与定价](data/)

Antigravity 的 CLI、桌面端、独立 ACP 和 T3 Code 都可提供用量记录。若缺少某个来源，可先核对[日志位置和格式](data/#antigravity-本地历史)。

## 应用设置

- 在「设置 → 通用 → 语言」（Settings → General → Language）切换简体中文或 English，默认跟随系统。
- 悬停或用 Tab 聚焦设置项旁的问号可查看说明，按 Esc 收起。
- 点击侧栏的「更新至 v…」查看更新摘要，选择「下载、安装并重启」完成升级。也可在「设置 → 通用 → 软件更新」手动检查更新。
