# 50 個技能欄位的效果遷移

[技能設定](../content/abilities.json) · [編輯指南](../content/README.md#效果定義) · [建置驗證](../sim-core/src/spell_contracts.rs) · [實戰測試](../sim-core/src/spells_test/skill_review/migration.rs) · [第一批審查](SKILL_REVIEW.md)

> 這份報告保留技能遷移時的版本與回放。後續已完成[裝備效果遷移](ITEM_EFFECTS.md)，新版的事件與動作格式見[編輯指南](../content/README.md#效果定義)。

## 結果

本次補齊 40 個欄位，也把第一批 10 個欄位尚未移出的主要公式接到相同結構。十位英雄都有 P、Q、W、E、R，合計 50 個欄位、110 份 `EffectDefinition`、128 個 `BasicEffect`。每個欄位至少有一份定義。資料包升為 `LDB7`，對局快照升為 `LSS4`。每 Tick 仍為 33 ms，PlayerAdapter V2 的操作、觀測、批次和時序介面不變。

### 這次補齊的欄位

| 英雄 | 本次新增 | 原有定義 | 完成後效果數 | 本次涵蓋的行為舉例 |
|---|---|---|---:|---|
| 艾希 | P、Q、W、E、R | 無 | 11 | 緩速、專注、每箭傷害、沿途視野、依距離暈眩 |
| 蓋倫 | P、Q、W、R | E | 11 | 回復、強化普攻、沉默、護盾、減傷、已損生命傷害 |
| 易大師 | P、Q、W、E、R | 無 | 9 | 雙擊、連跳、週期治療、附加真傷、擊殺延長 |
| 阿璃 | P、Q、W、R | E | 10 | 治療、回程轉真傷、狐火、衝刺彈及延長 |
| 雷歐娜 | P、Q、W、R | E | 12 | 印記、強化普攻、雙防與引爆、內外圈控制 |
| 伊澤瑞爾 | P、W、E | Q、R | 10 | 攻速疊層、印記引爆與回魔、位移追蹤彈 |
| 達瑞斯 | Q、W、E、R | P | 14 | 外圈回血、擊殺返還、穿甲、處決與恐懼 |
| 菲艾 | P、Q、W、E、R | 無 | 14 | 被動盾、蓄力、疊層、降防、錐形傷害、沿途控制 |
| 拉克絲 | P、W、R | Q、E | 9 | 印記刷新、往返護盾、光束及揭露 |
| 魔甘娜 | P、E、R | Q、W | 10 | 傷害轉治療、魔盾與免控、鎖鏈兩段傷害和暈眩 |
| **合計** | **40** | **10** | **110** | **50 個欄位都已接入結算** |

## 如何讀設定

一份效果指定 `trigger`、`target`、`timing` 和 `basic_effects`。`key` 在所屬技能或裝備內唯一。例如艾希 W 的一級基礎值為 60，額外物攻為 25 時，單次命中造成 85 點減傷前物理傷害。飛出幾支箭、是否穿過前排和同一目標能否重複扣血，由飛行與命中規則決定。

```json
{
  "key": "damage",
  "trigger": "OnProjectileHit",
  "target": "HitTarget",
  "timing": "Once",
  "basic_effects": [
    {
      "Damage": {
        "damage_type": "Physical",
        "amount": { "by_rank": [60, 95, 130, 165, 200], "bonus_ad": 1 }
      }
    }
  ]
}
```

| 所在位置 | 負責內容 |
|---|---|
| [SpellDefinition](../sim-core/src/catalog.rs) | 目標、前搖、消耗、冷卻、傳遞方式與幾何。`stats` 保留位移速度、距離、段數、內外圈及特殊時序。 |
| [EffectDefinition 與 BasicEffect](../sim-core/src/definitions.rs) | 觸發、作用對象、時間、疊層、傷害類型及公式。同一事件可以觸發多個效果，例如蓋倫 W 的短盾、韌性和較長的減傷。 |
| [技能執行](../sim-core/src/spellbook.rs) | 確定飛行、命中、區域與目標。魔甘娜 W 的時鐘只在 `area`，每輪查詢當下圈內的敵人，再各自執行 `OnAreaPulse + Once`。 |
| [EffectSystem](../sim-core/src/effects.rs) | 每個 World 自己保存生效中的狀態、來源、期限、層數、印記及週期。Unit 快取生效數值。達瑞斯流血由自身週期驅動，隨目標移動。 |
| [命中結算](../sim-core/src/settle.rs) | 檢查護盾、抗性、控制、致死及同刻互動，保留原有事件順序和去重機制。 |

110 份定義中，48 份為 `Once`、60 份為 `Duration`、2 份為 `Periodic`。兩份單位週期效果是達瑞斯流血和易大師冥想。31 個欄位的 `delivery` 仍為 `Custom`，其中包括 10 個被動。菲艾追蹤衝刺、易大師跳躍選敵、阿璃狐火分配、達瑞斯血怒時序等仍有專屬 Rust 邏輯。只調既有係數可以改 JSON，新增行為仍要有執行端和驗證規則。

建置及載入資料包均檢查目標、傳遞、參數、表格長度、時間、疊層和各公式能取得的輸入。錯誤的事件、重複的同一操作、缺少定義、過期的 `program.school` 或 `stats.heal` 都會遭拒。事件名稱相同時依操作或狀態選取，例如菲艾 W 滿層會造成傷害、降低敵方物防並提高自身攻速。

## 改變結果的修正

### 四招原先跳過魔防

舊共用命中流程在特殊施法缺少傷害類型時，會落到真實傷害。現在每個命中的 `Damage` 明定類型，移除 `program.school` 和這個預設分支。下表以本機一級技能、0 魔攻、單一目標、100 魔防、無盾和額外減傷測試。數字是實際扣血，網頁只用來核對魔法傷害類型。

| 技能與查核來源 | 原先 | 修正後 |
|---|---:|---:|
| [阿璃 W](https://wiki.leagueoflegends.com/en-us/Ahri) 三發全中 | 40 + 16 + 16 | 20 + 8 + 8 |
| [阿璃 R](https://wiki.leagueoflegends.com/en-us/Ahri) 一次衝刺 | 75 | 37.5 |
| [雷歐娜 W](https://wiki.leagueoflegends.com/en-us/Leona) 引爆 | 55 | 27.5 |
| [魔甘娜 R](https://wiki.leagueoflegends.com/en-us/Template%3AData_Morgana/Soul_Shackles) 連線維持至第二段 | 200 + 200 | 100 + 100 |

本次可讀取上述 Wiki 的搜尋索引摘要，未逐筆取得資料表記載的歷史修訂原文。尚未驗證所有英雄各級數值和正式遊戲逐刻一致。

### 時間與公式

- 艾希強化緩速使用 `AmplifySlow.multiplier` 和定義的持續時間。1 秒取整為 31 Tick，改用剩餘 Tick 占比衰減。目標基礎移速 400、緩速 20%、倍率 2 時，首刻從 238.16 修正為 240。一般命中刷新基礎時間時保留原有的強化截止點。多個緩速同時存在時重新比較當刻強度。
- 易大師 W 改由 `missing_hp_multiplier` 計算每跳的缺血加成。預設值 1。測試改成 0.4，半血時基礎 15 回復 18。完全移除該係數時只回復基礎值。
- 蓋倫 E 的可再次施放時間由指令檢查和觀測遮罩共讀 `stats.recast`。預設 1 秒。測試改為 330 ms，第 9 Tick 尚不可用，第 10 Tick 允許取消。
- [數值頁](../引擎數值.html) 的扇形傷害預覽與技能表共用新公式。Chrome 測試逐級核對五個基礎傷害和額外物攻係數。

### 如何區分重構與規則修正

用第一批的種子 7001、原陣容和原送單時間做一次性對照。首個傷害分歧發生在 Tick 6,807 的阿璃 W。於測試專用規則中，只把上述四招改回舊傷害類型，14,331 筆舊指令可全部重放，直到 Tick 42,893 的 48 個檢查點都與原版狀態摘要相同。這次對照在改變緩速快取和快照格式前完成。正式資料包保留魔法傷害和緩速修正，未提供繞過版本檢查的開關。

## 驗證與重現

| 驗證 | 結果 |
|---|---|
| [完整建置](../run.ps1) | Rust 308 項一般測試和 2 項額外長局測試通過。其中技能審查 102 項。格式、Clippy 和離線內容核對通過。 |
| [遷移測試](../sim-core/src/spells_test/skill_review/migration.rs) | 在各測試的私有資料表調整數值，覆蓋這批 40 個欄位的實際結算。將每份效果單獨改成錯誤事件皆遭拒絕。另驗證同名觸發的順序、100 魔防、控制與護盾期限及緩速還原。 |
| 主機與 PlayerAdapter | Host 批次、前台、安裝與單局共 16 項，PlayerAdapter 34 項通過。未修改訓練程式、Adapter 或控制器。 |
| 原生版與 WebAssembly | 143 筆請求結果一致。另以同一局的逐 Tick 摘要比較 58 個檢查點及終局。 |
| 無頭 Chrome | [數值頁](../tools/catalog_test.py)、[前搖](../tools/windup_view.py)、[普攻](../tools/attack_view.py)、[遊戲操作](../tools/smoke.py) 都通過。 |

完整回放使用種子 7001 和相同分路配對。藍方為艾希、蓋倫、易大師、拉克絲和魔甘娜。紅方為伊澤瑞爾、達瑞斯、菲艾、阿璃和雷歐娜。這局有 17,959 筆指令和 35,110 筆命中，藍方於第 51,900 Tick 摧毀主堡，模擬時間 28 分 32.7 秒。這場對局用來檢查可重播性，無法推論陣營勝率或平衡。

Chrome 以 16 倍速讀取完整回放，實測 15.97 倍，終局 Tick、勝方和狀態雜湊相符，遺失事件與頁面錯誤皆為 0。回放和驗證記錄只保留在本機 `reports/skill-review/7001-ca91dd64.rift` 和同名 `.json`。可從選角頁「載入回放」開啟。

- 規則雜湊為 `ca91dd640bb60f121d61f58cc2d3060a26da32a79e7c9251d2b87b40613ec3b6`。
- 終局雜湊為 `f3d447b09824b907e6a08444642999291d92bd7f1932508a752a6ff6046b261f`。
- 舊資料包和快照的格式已變更。回放容器仍為 V2，載入時必須符合建立該局的規則雜湊。

在引擎根目錄依[建置說明](../README.md#從-git-建置)備妥工具後，可執行以下命令。後三個命令會產生一份新的本機回放、原生驗證記錄與瀏覽器結果。

```powershell
.\run.ps1 release
.\.venv\Scripts\python.exe -B python/test_single_match.py
.\.venv\Scripts\python.exe -B tools/catalog_test.py
New-Item -ItemType Directory -Force -Path reports/skill-review | Out-Null
node.exe reference/controller.cjs 3600 -1 reports/skill-review/match.json 7001 reports/skill-review/match.rift --paired
.\play\sim-host.exe audit 1 reports/skill-review/match.rift > reports/skill-review/native.json
.\.venv\Scripts\python.exe -B tools/play_recording.py reports/skill-review/match.rift --speed 16 --out reports/skill-review/ui.json
```
