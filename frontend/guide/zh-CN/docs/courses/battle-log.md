## 记一次战斗行动并回改伤害 {#course-goal}

点主窗口顶部「战斗剧本」或按 `5`。平时可以在工程数据库直接备卡和试播，不必新建。这次跟练要记录一次攻击，所以会在独立的练习副本里新建战斗，不改原工程的卡片。

![记一次战斗行动并回改伤害](../../assets/stage/battle-hit.png "UI 案例：战斗剧本 · 战棋命中与记录回改（1280×720）")

*UI 案例：战斗剧本 · 战棋命中与记录回改（1280×720）。*

## 操作步骤 {#steps}

1. 在工程数据库右上角点「新建战斗剧本」→「战斗演出开始」。小白已经选中，点 B4 放下小白；自动选中小黑，点 F2 放下小黑。点「进入战斗」。
2. 在顶视图先点 B4 的小白，再点 F2 的小黑。点「攻击」，保持默认的「弧光斩」，填伤害 25，点「发动技能」。记录显示小黑 HP 75。
3. 点画面下方战斗日志的第 1 张片段（点正文，不点小三角），把伤害改成 36，点「更新并回放」。
4. 同一张片段显示 HP 64，日志仍然只有一步。

## 完成标准 {#done}

记录了行动并在日志里回改；伤害和 HP 自动重算，但没有写进原剧本。

## 提示 {#tips}

- 小三角只回放这一步。想把画面放大看，点「专注」，按 `Esc` 回来。
- 想试新镜头？点那条攻击记录，切换「镜头」为越肩视角、第一人称或第三人称，点「更新并回放」。再点「继续录入」→「旋转地图」可以单独加一段旋转。
- 伤害填负数表示回血；谁先行动由你决定，不需要行动力。
- 跟练结束后想试走位？点小白，再点 C4 → C3 → B3 → B4。按 `Backspace` 退回 B3，再点「结束本回合」。下一回合还是你选人。
- 把日志放到演出台后还要点「应用到剧本」或转到专业模式才会写剧本。

## 相关阅读 {#related}

- [开场摆棋、移动和收回](../advanced/board-battle.md#battle-entry)
- [逐格走位、退一步和结束回合](../advanced/board-battle.md#battle-map)
- [在底部拖动片段调整顺序](../advanced/board-battle.md#battle-walk)
- [组合界面控件和拖动底板](../advanced/board-battle.md#battle-hud)
- [换远景、对白框和血槽](../advanced/board-battle.md#battle-hud)
- [走一格稳镜、越肩、第一人称、第三人称和地图旋转](../advanced/board-battle.md#battle-map)
- [地图和网格怎么调整](../advanced/board-battle.md#battle-map)
- [用文字写战斗](../advanced/board-battle.md#battle-code)
- [战斗剧本指南](../advanced/board-battle.md#battle-code)
- [演出台导览](../advanced/stage-atelier.md#stage-overview)
