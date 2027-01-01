# P3.3 整套驗收與候選名單

**納瑟斯、阿姆姆、卡薩丁、布里茨、維迦已通過 P3.3 共同預驗，尚未正式登錄。** 目前 5 位達到引擎預驗標準，距離目標還差 5 位。其他 8 位暫緩登錄，詳見下方逐人紀錄。

本輪以 `92f873a` 為起點。原本的 10 位、10 席、33 ms、正式技能表、PlayerAdapter、AI、Client 特效及共用 `play/` 均不在修改範圍。沒有發行新版本。引擎預驗是在臨時名錄中驗證遊戲邏輯和回放，GUI、模型、換席、電腦接手及正式協定仍屬 P3.4。

## 1. 如何判定

- [P3.3 提案](P3_3_BATCH_READINESS_PROPOSAL.md)的 Ready 採整位英雄計數。[V3 支援矩陣](V3_SUPPORT.md)的「已發行」只計正式包，所有候選在矩陣中均維持未發行。
- 預驗包將五套完整技能從候選副本移到正式載入路徑，依序追加臨時 ID 10–14。建置使用原本的 `build.rs`、資料檢查、規則包與事件索引。一般 Rust 程式庫不依賴測試英雄注入。建置後將實際五欄與來源逐一序列化比對。這些 ID 不會寫回正式名錄。
- [52 個具名場景](../tools/p3_preview/cases.json)分別在候選和預驗包執行，每位兩方都有可比較的行為摘要。精確的血量、時序和目標由可控場景驗證。局面測試可直接布置位置、血量與等級。
- [完整 5v5](../tools/p3_preview/match.rs)則透過正常席位送單。每場固定種子 9921，在出生區買裝、學技能、施放有合法目標的技能，觀測扣費，存檔並逐 Tick 比較還原後的 90 Tick。之後全場十席依固定時間送攻擊移動，要求有勝方和建築推進，逾時失敗。產生的錄製資料必須通過 Rust 原生重播及 [WASM 重播](../tools/p3_preview/replay.cjs)。
- 每次進行時保留提交時間和預定執行時間，約每 15 秒比對一次回放摘要，並比對結束 Tick、勝方與最終摘要。另測規則指紋錯誤、摘要錯誤、刪單與版本不符。世界狀態與回放摘要只各自同類比較。
- 測試用固定腳本刻意讓兩隊走不同路線以確保推進。藍紅互換代表被驗英雄換邊。這些勝負不能用來評估強度或地圖平衡。

## 2. 五位共同預驗

| 英雄 | 契約 | 規則 | 操作數 | 實際覆蓋與修正 |
|---|---:|---:|---:|---|
| 納瑟斯 | 5/5 | 13/13 | 18 | 驗證疊層和擊殺歸因、暴擊、吸血、W 兩條曲線、E 隱藏目標和黑切共存、R 五項屬性及 Q 冷卻、兩個區域的獨立時鐘、死亡和復活 |
| 阿姆姆 | 5/5 | 18/18 | 19 | Q 超距後停止追蹤並走完最後目標點。W 開啟立即首跳，後續延用原相位。驗證詛咒刷新、E 減傷及退款、R 擊落與暈眩 |
| 卡薩丁 | 5/5 | 15/15 | 17 | 出生即有穿兵能力，與一般英雄做碰撞對照。Q 在命中時打斷可受控的引導，不追加沉默。W 普通與強化附傷互斥，測試 E 近距施法退冷卻和 R 疊層消耗、定身限制 |
| 布里茨 | 5/5 | 18/18 | 20 | 被動護盾、Q 末端與拉人揭露、W 自然到期緩速、E 強化消耗、R 破盾與沉默、逐目標累積並消耗落雷層數，重複上層保留原始跳傷時間 |
| 維迦 | 5/5 | 14/14 | 14 | Q 雙擊殺與永久魔攻、W 起手視野與疊層冷卻、E 圈線暈眩和擊落、R 加速與命中時損血倍率 |

[新增回歸測試](../sim-core/src/spells_test/p33.rs)和既有單局案例共同支撐上表。操作數按原稿的陣列元素計算，同一規則的多個屬性操作各自計數。「規則」欄代表有具名正例，包含此前保留的局部案例，不表示每一種排列都在長局中發生。

### 維迦 W 的時間與範圍

依[玩家實測與本輪指定](P3_FIELD_OBSERVATIONS.md)，[候選設定](../content/reserve/abilities.json)的 `telegraph_vision` 與 `impact_point` 都在 `OnCast` 接收同一個落點，施法距離上限為 950。兩條規則分別控制視野與傷害，半徑都設為 240。視野為一般揭露，按目標中心距離判定，不會給予真視。

| 相對施法 Tick | 預警視野 | 落雷 |
|---:|---|---|
| 0 | 起手即生效，含距離 240，排除 241 | 預定在起手後 1,200 ms 結算 |
| 8 | 前搖結束，不重建視野也不延長期限 | 仍維持原定落點與時間 |
| 37 | 到 1,221 ms 已失效 | 結算一次。視野消失不會讓草內敵人免傷 |

[維迦測試](../sim-core/src/spells_test/p33/veigar.rs)涵蓋草內外、隊伍隔離、隱形、超距瞄準、魔力不足、冷卻拒絕、施法者死亡、兩次施法重疊與落雷前還原。缺少半徑的舊情況以反例保留。R 的[技能數據](https://raw.communitydragon.org/16.24/game/data/characters/veigar/veigar.bin.json)採初速 500、加速度 4,000、上限 4,000。

### 五位完整對局

| 預驗配置 | 藍方席位 1 起始的結果 | 紅方席位 6 起始的結果 |
|---|---|---|
| 納瑟斯 | 藍勝，53,305 Tick | 藍勝，93,380 Tick |
| 阿姆姆 | 藍勝，52,049 Tick | 藍勝，93,379 Tick |
| 卡薩丁 | 藍勝，36,427 Tick | 紅勝，101,200 Tick |
| 布里茨 | 藍勝，50,171 Tick | 紅勝，87,501 Tick |
| 維迦 | 藍勝，97,086 Tick | 藍勝，103,590 Tick |
| 五位混編，納瑟斯為起始席位 | 藍勝，52,754 Tick | 藍勝，63,238 Tick |

混編時納瑟斯、卡薩丁和維迦同隊，阿姆姆和布里茨同隊，兩場交換陣營。維迦出場的四場都在開局學習並施放 W，預警中存檔並跨越落雷比對還原結果。四位舊候選的八場單獨驗收，勝方、結束 Tick 和送單數均與首批結果一致。

12 場全部正常終局，合計 884,080 Tick、19,520 筆送單。原生與 WASM 的 1,948 次回放摘要比對均相符，其中包含每場的終局。52 個場景在兩種名錄各執行一次，另有 10 份藍紅方行為摘要逐一相符。

| 驗收項目 | 最後結果 |
|---|---|
| 五位共同預驗包 | 25 個技能欄位、78 條規則、88 個操作，全部有具名證據。正式可選名錄仍有 10 位 |
| 全部候選 | 單欄通過數從 P3.3 開始時的 9/60 增至首批 24/60，本輪為 25/60。具有單局正例的欄位為 54/60 |
| 正式名錄回歸 | 50/50 正式技能、36/36 裝備及夥伴規則。原生 Host 與 WASM 對照 144 筆請求一致 |
| 自動化測試 | 749 項 Rust 測試含另跑的 2 項長測、14 項支援矩陣測試、8 項技能圖測試及 3 項預驗工具測試通過。Rust 格式與 Clippy 檢查通過 |

本輪五位預驗包規則指紋為 `d92b0ca9f2b45af6382226ed8762b37e17d148c6edc371e17e892c3452c6d5ef`。首批四位結果保留在 `reports/preview-nasus-amumu-kassadin-blitzcrank.json`。兩份預驗包與正式包各自驗證回放，不能互換。

### 資料與建模決定

- [阿姆姆技能資料](https://wiki.leagueoflegends.com/en-us/Amumu)支持 Q 的 2,000 單位追蹤界線及 W 刷新既有詛咒。邊界測試取 1,999、2,000、2,100。W 立即首跳依[玩家實測](P3_FIELD_OBSERVATIONS.md)，只設定此技能的 `first_pulse_ms`。未指定的其他效果仍等待第一個間隔。
- [卡薩丁技能資料](https://wiki.leagueoflegends.com/en-us/Kassadin)與原稿用於核對穿兵、魔法盾、引導中斷與攻擊分支。普通附傷在有效命中後結算，強化消耗當次排除普通附傷。
- [布里茨技能資料](https://wiki.leagueoflegends.com/en-us/Blitzcrank)及[欄位說明](https://wiki.lolmath.net/champions/blitzcrank)用於核對命中後 250 ms 行動鎖、飛行長度、末端窄矩形和大體型判定。採原稿的飛行 1,080、矩形寬 60、終點 1,115 與另一個邊界 1,020。實作依文字與資料欄位做幾何判斷，尚未逐幀對照遊戲客戶端。R 新增層數需要技能就緒，既有層數按原相位結算。這項順序已由測試固定。
- 納瑟斯 Q 的前搖沿用引擎普攻，E 的傷害半徑和視野半徑分別為 400、200。依據與限制見 [P3.2b](P3_2B_REVIEW.md) 及 [P3.2c](P3_2C_REVIEW.md)。

## 3. 尚待補齊的八位

以原稿和[玩家實測](P3_FIELD_OBSERVATIONS.md)為起點，查閱電腦版 Wiki、[Riot Data Dragon 16.24.1](https://ddragon.leagueoflegends.com/api/versions.json) 與 CommunityDragon 同版的數值資料。沒有從特效外觀、瞄準指示器或其他英雄的技能推算缺值。各列的「未確認」指本輪可核對的來源仍不足。

| 英雄 | 已確認或已實作 | 仍會影響結果的缺口 |
|---|---|---|
| 墨菲特 | [技能數據](https://raw.communitydragon.org/16.24/game/data/characters/malphite/malphite.bin.json)的 `Obduracy.ThunderClapSplashRange` 確認 W 濺射距離 400，已加入候選設定和缺值測試 | [W 說明](https://wiki.leagueoflegends.com/en-us/Malphite)缺可核實的錐角，尚需驗證後續命中及護甲體型上限 |
| 索拉卡 | [技能數據](https://raw.communitydragon.org/16.24/game/data/characters/soraka/soraka.bin.json)的 `SorakaQReturnMissile` 速度為 1,400。局部測試改走實際回程飛行，驗證受攔截後不回血、正常抵達後 12 跳恢復及中途讀檔 | [Q 說明](https://wiki.leagueoflegends.com/en-us/Soraka)無法確認視野半徑及每跳精確權重。施法選取欄位 325 不做視野半徑使用 |
| 崔絲塔娜 | [W 說明](https://wiki.leagueoflegends.com/en-us/Template%3AData_Tristana/Rocket_Jump)提供參考速度，並提及距離差異 | [技能數據](https://raw.communitydragon.org/16.24/game/data/characters/tristana/tristana.bin.json)未釐清跳躍距離與地形的完整函式，另缺擊殺重置及炸彈交互驗收 |
| 古拉格斯 | [技能數據](https://raw.communitydragon.org/16.24/game/data/characters/gragas/gragas.bin.json)可核對 R 擊退距離 900。[技能說明](https://wiki.leagueoflegends.com/en-us/Gragas)提及 Q、R 視野 | Q、R 的視野半徑與 R 視野起算點、E 次要目標推距、R 擊退速度仍待確認。保留玩家對草內外差異的紀錄 |
| 趙信 | [技能說明](https://wiki.leagueoflegends.com/en-us/Xin_Zhao)及[技能數據](https://raw.communitydragon.org/16.24/game/data/characters/xinzhao/xinzhao.bin.json)可核對 W 四段間隔及 R 最遠 700、750 ms | R 速度曲線與 W 暴露自身的判定半徑不明，仍需區分普通攻擊與命中計數 |
| 賈克斯 | [技能數據](https://raw.communitydragon.org/16.24/game/data/characters/jax/jax.bin.json)可核對 Q 的 700 施法距離 | [技能說明](https://wiki.leagueoflegends.com/en-us/Jax)無法確定 Q 跳躍速度和落地傷害距離。不能將飛彈速度 0 當成瞬移，P 的隨機分布也未確認 |
| 科加斯 | [飛彈資料](https://raw.communitydragon.org/16.24/game/data/characters/chogath/chogath.bin.json)與[技能說明](https://wiki.leagueoflegends.com/en-us/Template%3AData_Cho%27Gath/Vorpal_Spikes)能對照 E 的多種寬度 | 原稿最後兩個體型區間的容差重疊。沒有證據決定同時匹配時用哪個寬度，Q、W 和 R 仍缺完整交互證據 |
| 卡瑪 | 在[候選清單](../content/reserve/manifest.json)有名稱及基礎資料 | 未收到完整五欄技能原稿，保留未登錄狀態 |

## 4. 如何重跑

在 Engine 根目錄使用已備妥的 Rust 工具鏈、WASM 目標、Node、Python 及離線 Cargo 快取。

```powershell
$env:CARGO_HOME = (Resolve-Path .cargo-cache).Path
python -B tools/p3_preview/test_preview.py
python -B tools/p3_preview/run.py nasus
python -B tools/p3_preview/run.py nasus amumu kassadin blitzcrank veigar
cargo test --offline --locked --workspace
cargo test --offline --locked -p sim-core --test rift -- --ignored
python -B tools/v3_support.py --check
python -B tools/test_v3_support.py
python -B tools/test_skill_graphs.py
```

[隔離驗收工具](../tools/p3_preview/run.py)會建立臨時建置，結束時清理副本。結果寫到 `reports/preview-nasus-amumu-kassadin-blitzcrank-veigar.json`，包含案例名稱、兩邊的行為摘要、每場陣容、規則指紋、指令數、終局與回放摘要。缺少任何一方或混編結果時驗收失敗。若 WASM 回放失敗，在本機 `reports/` 保存該場輸入與預期摘要供重現。

## 5. Review 決定

五位均停在 P3.3。若後續全部核准，正式可選名錄將從 10 變成 15，單局仍為 10 席。正式 ID、協定和發行版本到下一階段才定案。
