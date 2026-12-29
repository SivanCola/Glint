"""Record app windows only for 120 s. Display changes replay two work areas."""

import json
import os
import time

from desktop import Desktop

os.environ["M3_RECORD"] = "1"
with Desktop() as d:
    time.sleep(1)
    assert d.windows()
    print(d.work, flush=True)
    start = time.monotonic()
    frames = []
    cues = [
        (0, "实时监控", "整机 CPU、内存与上下行网速"),
        (5, "外观设置", "切换尺寸后，桌面上的小窗实时更新", (-1, 7, 0)),
        (10, "Mini", "保留全部读数，缩小桌面占用", (500, 398, 241)),
        (15, "横排", "适合贴在编辑器顶部", (500, 316, 199)),
        (20, "浅色主题", "小窗、趋势和设置同步切换", (500, 317, 282)),
        (25, "竖排", "适合放在窗口两侧", (500, 425, 199)),
        (30, "常驻指标", "选择一到四项，其他读数保留在详情", (500, 156, 79)),
        (34, "添加 GPU", "只有常驻或展开时才读取 GPU", (500, 453, 318)),
        (38, "调整顺序", "把 GPU 拖到网络前面", (-8, 60, 319), (-9, 60, 290)),
        (39, "调整顺序", "松手后落到新位置", (-10, 60, 275)),
        (42, "保存配置", "尺寸、布局和顺序一起保存", (500, 437, 535)),
        (46, "查看 GPU", "点击指标，查看最近 60 秒趋势", (142, 40, 74)),
        (51, "温度与风扇", "下方的指标行也能展开趋势", (370, 84, 328)),
        (56, "桌面设置", "检查吸附、屏幕和窗口层级", (-1, 7, 0)),
        (58, "桌面设置", "选择交互屏幕，也可开启只读副本", (500, 331, 78)),
        (62, "保存桌面设置", "鼠标穿透和位置固定分开控制", (500, 431, 536)),
        (
            65,
            "跨屏移动 · 模拟工作区",
            "左屏 2×，右屏 1×。使用测试坐标回放",
            (-2, 2, 0),
            (-5, 116, 155),
        ),
        (70, "跨屏拖动 · 模拟工作区", "按工作区相对位置记忆"),
        (78, "断开副屏 · 模拟工作区", "主屏接管，保留原屏位置", (-2, 1, 0)),
        (83, "重新连接 · 模拟工作区", "自动返回原屏幕和原位置", (-2, 2, 0)),
        (
            88,
            "多屏同步 · 模拟工作区",
            "副本共享同一个采样器",
            (-1, 7, 0),
            (500, 333, 79),
            (500, 449, 264),
            (500, 432, 539),
        ),
        (94, "隐藏小窗", "隐藏后暂停采集", (-1, 6, 0)),
        (98, "重新打开应用", "再次启动，找回小窗并解除穿透", "reopen"),
        (103, "还原默认外观", "所有更改先进入草稿", (500, 67, 538)),
        (107, "取消修改", "返回上次保存的竖排 Mini", (500, 351, 537)),
        (111, "回到单屏", "继续沿用已保存的设置", (-2, 0, 0)),
        (115, "恢复点击", "随时通过右键菜单或重新打开应用找回", (-1, 16, 0)),
    ]
    for i in range(240):
        t = i / 2
        time.sleep(max(0, start + t - time.monotonic()))
        for cue in cues:
            if cue[0] == t:
                title, subtitle = cue[1:3]
                for c in cue[3:]:
                    if c == "reopen":
                        d.reopen()
                    else:
                        d.send(*c, wait=0.13)
        if 70 <= t < 78:
            k = min(1, (t - 70) / 6)
            d.send(-5, round(116 + 1172 * k), round(155 + 320 * k), wait=0.06)
        windows = d.windows()
        items = []
        for row in windows:
            name = f"{i:03}-{row[0]}.png"
            try:
                d.shot(row, d.work / name)
            except Exception:
                if row in d.windows():
                    raise
                continue
            items.append([name, *row[1:]])
        frames.append(
            {
                "title": title,
                "subtitle": subtitle,
                "windows": items,
                "clock": time.monotonic() - start,
            }
        )
        if i % 10 == 0:
            print(t, title, len(items), flush=True)
    (d.work / "frames.json").write_text(json.dumps(frames, ensure_ascii=False))
