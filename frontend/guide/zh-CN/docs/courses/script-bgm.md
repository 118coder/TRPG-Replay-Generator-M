## 课程目标：给开场换背景和过渡效果 {#course-goal}

在专业模式源码视图中给换场景加上 `<cross=18>` 交叉溶解过渡，并切回卡片确认无报错。

![专业模式源码与时间轴](../../assets/pro/overview-1280.png "UI 案例：专业模式 · 剧本与时间轴同屏（1280×720）")

## 操作步骤 {#steps}

1. 点剧本栏顶部的「源码」页签，找到第 1 行 `<background>:bg_street`。
2. 把第 1 行改成 `<background><cross=18>:bg_hall`（英文半角符号；切到「中文指令」会自动显示为 `<交叉溶解=18>`）。
3. 切回「剧本」卡片视图，确认编译无红字报错。

## 完成标准 {#done}

第 1 行已改为 `<background><cross=18>:bg_hall` 且成功编译。

## 相关阅读 {#related}

- [编辑剧本](../basic/edit-script.md#rgl-lines)
- [指令语法表](../reference/commands.md#core-lines)
