# 召喚峽谷技能審查與效果重構

> 本文保留第一批的檢查基準、數字與版本。後續已完成其餘 40 個欄位，請見[完整遷移報告](EFFECT_MIGRATION.md)。本頁舊回放需配對當時的規則。

基準為 Engine `703cd56`。本次先寫獨立測例，再修改 Rust 和內容表。範圍涵蓋現有十位英雄各自的被動與 Q、W、E、R，共 50 個技能欄位。以召喚峽谷規則為準，不採用競技場、極地大亂鬥或手遊的調整。

## 結論

- 基準版通過 50 項主要行為測試。額外 20 個交互與邊界案例中，4 項通過、16 項失敗。失敗集中於 6 位英雄、13 個主要技能欄位。同一技能可以有多個失敗案例。
- 重構後同一組 70 項全部通過，新增的 9 項資料驅動、重疊區域與還原測試也通過。16 項原失敗案例均已納入正常測試，沒有跳過或改成預期失敗。
- 這是針對明確行為的抽樣驗證。主案例通過不代表每個階級、裝備、角色組合或逐幀碰撞都與正式伺服器相同。改變規則後舊回放雜湊會失效，舊存檔不能直接沿用。

## 判定方法

[測試本體](../sim-core/src/spells_test/skill_review.rs) 用單一 World 控制英雄等級、抗性、距離及資源。主要測試使用獨立數字和算式斷言，不從受測 JSON 再讀一次同一個預期值。場景內直接施法、一般攻擊命中或注入指定傷害以隔離變因。涉及施法先後的蓋倫 R 對易大師 Q 案例走正式指令佇列。傷害優先讀每刻結算紀錄，避免自然回血掩蓋差異。

技能行為以表中連結的英文 LoL Wiki 為參考，改版數值優先採 Riot。部分 Wiki 頁面僅有搜尋索引可讀，未能逐筆核對設定檔中的固定 revision。舊索引的易大師 Q 和達瑞斯被動比例有版本差異，故以下兩項特別核對。

- [Riot 26.23](https://www.leagueoflegends.com/en-us/news/game-updates/league-of-legends-patch-26-23-notes/) 調整易大師 Q 至 60% 總物攻，並改動伊澤瑞爾 W、R。測試採用更新後的係數。
- [Riot 26.24](https://www.leagueoflegends.com/en-us/news/game-updates/league-of-legends-patch-26-24-notes/) 將達瑞斯被動每層完整持續時間的額外物攻係數改為 25%。四跳每跳 6.25%，保留原設定。

## 50 個欄位各自測了什麼

下表每格對應一個重構前後均通過的主要案例。姓名連到規則參考，「測試」連到對應 Rust 模組。粗體代號指向後面的額外失敗案例。其餘欄位表示本次抽測沒有找到差異。

| 英雄 | P 被動 | Q | W | E | R |
|---|---|---|---|---|---|
| [艾希](https://wiki.leagueoflegends.com/en-us/Ashe) · [測試](../sim-core/src/spells_test/skill_review.rs#L57) | 等級 1、18 緩速及刷新 | 四層啟用，五箭只附傷一次 | 五階箭數、同一人只扣一次 | 暫時視野、消耗充能、無傷害 | 穿過小兵，只有主目標暈眩，旁人緩速 |
| [蓋倫](https://wiki.leagueoflegends.com/en-us/Garen) · [測試](../sim-core/src/spells_test/skill_review.rs#L139) | 小兵與英雄打斷差異 **G1** | 啟動重置普攻，出手才沉默 | 短盾及韌性、較長減傷 | 最近目標加成，第六次降防 **G2、G3** | 三階已損生命真傷 **G4** |
| [易大師](https://wiki.leagueoflegends.com/en-us/Master_Yi) · [測試](../sim-core/src/spells_test/skill_review.rs#L219) | 第四擊後僅一次半額追擊 | 單人四段及不可指定 **Y3** | 初段與後段減傷、治療及疊層 | 真傷穿過物防，到期移除 | 擊殺減少基礎技能剩餘冷卻 **Y1、Y2** |
| [阿璃](https://wiki.leagueoflegends.com/en-us/Ahri) · [測試](../sim-core/src/spells_test/skill_review.rs#L292) | 第九兵回血並清零 | 去程魔傷、回程真傷 | 單一目標三火，後兩枚各 40% | 首名目標受魅惑、走向施法者 | 每段最多三名不同目標、剩餘再施放次數 |
| [雷歐娜](https://wiki.leagueoflegends.com/en-us/Leona) · [測試](../sim-core/src/spells_test/skill_review.rs#L364) | 自己不能消耗，隊友只消耗一次 | 強化普攻傷害及暈眩 | 只有爆炸命中才延長防禦 | 穿過多人，只追最後一名英雄 | 中心暈眩，外圈緩速，範圍外無傷 |
| [伊澤瑞爾](https://wiki.leagueoflegends.com/en-us/Ezreal) · [測試](../sim-core/src/spells_test/skill_review.rs#L439) | 每個敵人一層、五層上限與到期 | 第一人受傷，四個技能退冷卻 | 掛印不扣血、普攻只引爆一次 | 優先追蹤有印記的敵人 | 穿過小兵，英雄與小兵各自使用傷害公式 |
| [達瑞斯](https://wiki.leagueoflegends.com/en-us/Darius) · [測試](../sim-core/src/spells_test/skill_review.rs#L513) | 四次流血、每層總倍率 | 內圈 35% 且不流血，外圈流血 **D1** | 強化一次，命中緩速 | 只拉正前方，無直接傷害 | 兩層增傷、無視雙防 **D2** |
| [菲艾](https://wiki.leagueoflegends.com/en-us/Vi) · [測試](../sim-core/src/spells_test/skill_review.rs#L584) | 最大生命 10% 護盾，破甲退冷卻 | 蓄滿撞第一名英雄後停下 | 每個目標獨立計三擊 | 正面錐形、身後排除、扣一層充能 **V2** | 路徑及主目標各命中一次 **V1** |
| [拉克絲](https://wiki.leagueoflegends.com/en-us/Lux) · [測試](../sim-core/src/spells_test/skill_review.rs#L666) | 過期印記不能被普攻引爆 | 前兩人依各自命中時間定身 | 來回各一盾、敵方不受益 **L1** | 飛行中再施放，到達落點才引爆一次 | 引爆印記後再掛印 **L2** |
| [魔甘娜](https://wiki.leagueoflegends.com/en-us/Morgana) · [測試](../sim-core/src/spells_test/skill_review.rs#L747) | 英雄用減傷後數值回血，近戰兵不觸發 **M1** | 五階傷害、定身及第一人攔截 | 每跳重查位置與當前生命缺口 **M2、M3** | 物理傷害穿盾，魔傷扣盾並阻擋控制 | 中斷後不能重新連上，存續目標受二段傷與暈眩 |

另有 [4 項原本就通過的交互](../sim-core/src/spells_test/skill_review.rs#L848)。艾希 Q 單次五箭可疊五層黑切，阿璃參與擊殺在 3 秒前後的回血和再施放不同，雷歐娜 W 的固定減傷先於物防且有半額上限，伊澤瑞爾 Q 引爆 W 會退還 Q 消耗並多回 60 魔力。


## 16 項原本失敗的回歸案例

[原始測試](../sim-core/src/spells_test/skill_review/regressions.rs) 中以相同代號標記。重構前的量測源自同一測試場景。下列為本模擬器修正後的預期，非官方伺服器的實測值。特別標示的時間和重疊政策仍需實機校準。

| 代號 | 情境與規則依據 | 修正前 | 修正後 |
|---|---|---|---|
| [G1](../sim-core/src/spells_test/skill_review/regressions.rs#L21) | [蓋倫 P](https://wiki.leagueoflegends.com/en-us/Template%3AData_Garen/Perseverance) 受到史詩野怪攻擊 | 模擬巴龍傷害後仍可回血 | 中斷 8 秒，該例截止刻度為 243 |
| [G2](../sim-core/src/spells_test/skill_review/regressions.rs#L36) | [蓋倫 E](https://wiki.leagueoflegends.com/en-us/Template%3AData_Garen/Judgment) 100% 暴擊、100 AD、最近目標 | 第一轉 55 | 第一轉 71.5，未暴擊仍為 55 |
| [G3](../sim-core/src/spells_test/skill_review/regressions.rs#L51) | 蓋倫 E 基礎 9 秒，10 [技能加速](https://wiki.leagueoflegends.com/en-us/Ability_haste) | 結束時重設成 273 Tick | 保留施放時算出的 248 Tick |
| [G4](../sim-core/src/spells_test/skill_review/regressions.rs#L63) | [蓋倫 R](https://wiki.leagueoflegends.com/en-us/Garen) 在 Tick 0 施放，易大師 Tick 2 用 Q 進入不可指定 | Tick 14 仍造成 125 真傷，進入完整冷卻 | 釋放時重查目標，取消且無完整冷卻 |
| [Y1](../sim-core/src/spells_test/skill_review/regressions.rs#L100) | [易大師 R](https://wiki.leagueoflegends.com/en-us/Template%3AData_Master_Yi/Highlander) 擊殺延長後的狀態 | Tick 244 時大絕仍應持續至 426，加速和免緩已歸零 | 同步延長 EffectSystem 的權威狀態和單位快取 |
| [Y2](../sim-core/src/spells_test/skill_review/regressions.rs#L121) | 易大師 R 參與擊殺減少 70% 剩餘冷卻 | 剩 100 Tick 卻變成 31 Tick | 精確剩 30 Tick，消除浮點誤差 |
| [Y3](../sim-core/src/spells_test/skill_review/regressions.rs#L279) | [易大師 Q](https://wiki.leagueoflegends.com/en-us/Template%3AData_Master_Yi/Alpha_Strike) 100% 暴擊，單一目標 4 段，數值採 26.23 | 總傷 140 | 總傷 280。額外命中附傷不隨技能本體一起翻倍 |
| [D1](../sim-core/src/spells_test/skill_review/regressions.rs#L132) | [達瑞斯 Q](https://wiki.leagueoflegends.com/en-us/Template%3AData_Darius/Decimate) 外圈命中一人，缺 1,000 HP 且有 [40% 重傷](https://wiki.leagueoflegends.com/en-us/Grievous_Wounds) | 回 170 | 回 102，無重傷仍回 170 |
| [D2](../sim-core/src/spells_test/skill_review/regressions.rs#L153) | [達瑞斯 R](https://wiki.leagueoflegends.com/en-us/Template%3AData_Darius/Noxian_Guillotine) 命中零層且存活的敵人 | 125 真傷後仍 0 層 | 先按原層數結算 125 真傷，其後加 1 層 |
| [V1](../sim-core/src/spells_test/skill_review/regressions.rs#L168) | [菲艾 R](https://wiki.leagueoflegends.com/en-us/Template%3AData_Vi/Cease_and_Desist) 前搖期間目標被隊友擊殺 | 消耗 100 魔力並進入完整冷卻 | 不衝刺，退回消耗並解除冷卻 |
| [V2](../sim-core/src/spells_test/skill_review/regressions.rs#L291) | [菲艾 E](https://wiki.leagueoflegends.com/en-us/Template%3AData_Vi/Relentless_Force) 在強化期最後一刻起手 | 前搖跨過到期時點，後方敵人未受傷 | 已經開始的強化普攻保留到出手 |
| [L1](../sim-core/src/spells_test/skill_review/regressions.rs#L191) | [拉克絲 W](https://wiki.leagueoflegends.com/en-us/Template%3AData_Lux/Prismatic_Barrier) 來回都穿過同一隊友 | 第一段原期限後只剩 40 盾 | 仍有 80 盾。只延長同一枚飛行物留下的未耗盡護盾 |
| [L2](../sim-core/src/spells_test/skill_review/regressions.rs#L214) | [拉克絲 P 與 R](https://wiki.leagueoflegends.com/en-us/Lux) 開始詠唱時印記剩餘不到一秒 | 光束 300，舊印記在前搖間消失 | 保留符合距離條件的短印記，300 + 130，命中後重新上標 |
| [M1](../sim-core/src/spells_test/skill_review/regressions.rs#L229) | [魔甘娜 P](https://wiki.leagueoflegends.com/en-us/Morgana) 造成 80 實際傷害，自己受重傷 | 回 14.4 | 回 8.64，無重傷仍回 14.4 |
| [M2](../sim-core/src/spells_test/skill_review/regressions.rs#L254) | [魔甘娜 W](https://wiki.leagueoflegends.com/en-us/Template%3AData_Morgana/Tormented_Shadow) 五個英雄提供回復觸發及冷卻返還，正常施放第二個 W | Tick 130 對同一人結算兩次約 9.118 | 只結算一次。錯相位、邊緣及不同施法者另有案例 |
| [M3](../sim-core/src/spells_test/skill_review/regressions.rs#L316) | 魔甘娜 W 有 20 加速，總冷卻 10 秒。按[總冷卻的 5%](https://wiki.leagueoflegends.com/en-us/Template%3AData_Morgana/Tormented_Shadow)解讀 | 每次按未減免的 12 秒退 18 Tick | 依施放時有效冷卻退 15 Tick，採最近刻度。測試允許 15 或 16，精確進位待校準 |

## 重構結果與適用範圍

採用方案 A。地板負責脈衝，單位效果負責自身跳傷。`Once` 表示一次事件結算一次，不限制整個技能只能命中一次。區域和單位效果共用毫秒排程，不複製計時器。

| 結構 | 實作位置與用途 |
|---|---|
| SpellDefinition、ItemDefinition | [catalog.rs](../sim-core/src/catalog.rs) 保存來源、行為旗標與完整的效果清單，保留原本 Ability、Item 型別別名。 |
| EffectDefinition、BasicEffect | [definitions.rs](../sim-core/src/definitions.rs) 用有型別的觸發、作用目標、時間和基本效果建立資料。驗證定義鍵、層數、時間、引用及各情境支援的組合。 |
| EffectInstance | [effects.rs](../sim-core/src/effects.rs) 仍依每個 World 分型保存限時狀態、印記和週期效果。護盾可追溯同一枚飛行物，藥水計時已由 Hero 移到 EffectSystem。 |
| Area | [spellbook.rs](../sim-core/src/spellbook.rs) 在該跳查詢 Spatial Grid，處理當下範圍、重疊及單次命中。[settle.rs](../sim-core/src/settle.rs) 和 [resolution.rs](../sim-core/src/resolution.rs) 仍負責統一結算。 |

[技能表](../content/abilities.json) 已遷移蓋倫 E 降防、達瑞斯被動、阿璃 E、雷歐娜 E、伊澤瑞爾 Q 與 R、拉克絲 Q 與 E、魔甘娜 Q 與 W，共 10 個欄位的部分或全部效果。[裝備表](../content/items.json) 已遷移生命藥水、黑切、黎安卓和命定灰燼的相關效果。資料包版本為 LDB6，快照為 LSS3。時鐘及玩家 API 維持 V2。

[9 項重構測試](../sim-core/src/spells_test/skill_review/definitions_test.rs) 另驗證錯誤設定遭拒、藥水與地面公式改值、控制與傷害分離、重疊區域及存檔、不同施法者、緩速殘留與同刻引爆、護盾來源隔離和血怒快照順序。範例中將藥水改成 132 ms 間隔、每跳 7 HP、持續 396 ms，實際在第 4、8、12 Tick 回復，總計 21 HP。只改測試專用資料表。

## 設計比較與限制

- [納瑟斯 E](https://wiki.leagueoflegends.com/en-us/Nasus) 同時需要初次傷害、地面跳傷及離開後殘留的降防。[維克特 R](https://wiki.leagueoflegends.com/en-us/Template%3AData_Viktor/Arcane_Storm) 還需要區域移動。這支持將幾何和計時分開，第一期仍以現有固定圓形區域為限。
- [布蘭德被動](https://wiki.leagueoflegends.com/en-us/Brand) 在單位上的層數可再引出延遲範圍效果。未來可由專屬處理器發出新事件，無須讓每個流血效果都負責查詢地圖。以上英雄僅作比較，未加入遊戲。
- 魔甘娜重疊 W 不應重複造成傷害。當兩個區域相位不同時，暫定同一施法者採最早仍覆蓋目標的區域，其他區域時鐘持續。兩名施法者彼此獨立是模擬器的自訂陣容政策。這些相位與同角色情境未經正式服逐刻驗證。
- 施法中失去指定目標的處理目前涵蓋蓋倫 R、菲艾 R 的釋放時驗證。未推定所有技能都採用同一種取消和退款規則，也未加入缺乏數據的超距中止門檻。
- 仍有專屬 Rust 分支，包含黑切疊層資格與去重、流血和血怒的順序、蓋倫旋轉次數、菲艾抓取和易大師連跳。未遷移的數值、路徑、暴擊平滑和命中時間估算仍需獨立驗證。本次沒有變更 PlayerAdapter 的觀測欄位或訓練程式。


## 驗證與重現

| 項目 | 結果 |
|---|---|
| `run.ps1 release` | Rust 285 項預設測試加 2 項顯式單局長測，合計 287 項通過。格式與 Clippy 通過。 |
| Host / PlayerAdapter | Host 批次、前台、安裝及單局共 16 項，PlayerAdapter 34 項通過。 |
| Native / WASM | 143 次相同請求比對通過。 |
| Chrome | 隔離無頭 Chrome 通過數值目錄、技能前搖、普攻、尾兵、鍵鼠與完整回放。未以此估算長時間渲染效能。 |
| 單局 5v5 | 種子 7001，同路隨機分隊，內建規則控制器。藍方推掉主堡，42,893 Tick，遊戲時間 23 分 35.469 秒。 |
| 逐刻交叉驗證 | 14,331 筆指令，48 個檢查點，30,027 筆戰鬥接觸。原生主機從中途存檔還原後另比對 28,347 Tick，兩端紀錄一致。 |
| Chrome 回放 | 設為 16 倍速，實測 15.96 倍，88.62 秒播完，遺漏事件 0，終局雜湊一致。 |

規則雜湊為 `757fa0bd3e71fb33ced337b84c1674c6bd462b0ac793ca012bd88672d9f097b0`。終局雜湊為 `e72aac701862bdb605721a061f314aa45b25a549046b46309230a1fbee670875`。本機回放存放於 `reports/skill-review/7001-757fa0bd.rift`，可在選角頁「載入回放」開啟。回放不隨原始碼提交。

在 Engine 倉庫根目錄執行下列命令。首行設定本機 Cargo 快取。第一個測試指令會跑完整技能審查，當時有 79 項，第二個指令只跑最初失敗的 16 項。完整建置環境見[建置說明](../README.md#從-git-建置)。

```powershell
$env:CARGO_HOME = (Resolve-Path .cargo-cache).Path
cargo test --locked --offline -p sim-core --lib spells_test::skill_review -- --test-threads=1
cargo test --locked --offline -p sim-core --lib spells_test::skill_review::regressions -- --test-threads=1
.\run.ps1 release
.\.venv\Scripts\python.exe -B python/test_single_match.py
```

未主張這一場的勝負或時長可以證明陣營平衡。跨版本有刻意修正的傷害、護盾與冷卻，應以相同條件下的個別測例比較。上述完整重播驗證的是新版內部的一致性。
