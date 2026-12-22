# 裝備效果與驗證

[裝備表](../content/items.json) · [夥伴共用規則](../content/jungle.json) · [編輯指南](../content/README.md#修改裝備) · [效果驗證](../sim-core/src/item_contracts.rs) · [單局測試](../sim-core/src/equipment_test/migration.rs)

## 完成範圍

76 件裝備及材料中，35 件有觸發效果，合計 56 份 `EffectDefinition`、77 個 `BasicEffect`。其餘 41 件使用普通屬性或常駐修正。三種打野夥伴另共用 4 份效果、6 個基本操作。每個技能與裝備都使用相同的 [Rust 定義](../sim-core/src/definitions.rs)。

先前只計算裝備被動和主動的大項，這次按實際事件分段。以殞落王者之劍為例，`OnHit + HitTarget` 計算目標當前生命值傷害，`OnHit + EnemyHero` 記錄同一敵人的連擊次數，`OnMaxStacks + EnemyHero` 施加緩速並開始冷卻。這三段可以各自調整。

### 到哪裡改數值

在 `items.json` 找 `id`，依 `trigger` 與 `target` 定位 `effects[]`。每個效果具有該裝備內唯一的 `key`。技能和裝備都不依效果陣列的位置辨認觸發事件。單一效果內的 `basic_effects` 有固定組合和順序，建置會檢查。`cooldown_ms`、`duration_ms`、`interval_ms`、`first_pulse_ms` 都使用毫秒。

這 7 個原本未被讀取的欄位保留原名，從 `stats` 移到 `effects[].basic_effects[]` 的操作中。只需調整一處。數值與試改結果均來自本機規則及測試。

| 裝備 | 效果與操作 | 參數及預設值 | 單獨修改後的實測 |
|---|---|---|---|
| 1054 多蘭盾 | `endure.HealthRegen` | `hp5 = 4` | 改成 15，未受傷時每秒回復 3，舊版仍回 0.8 |
| 3072 嗜血者 | `ichorshield.Overheal` | `overheal_low = 165` | 改成 87，8 級護盾上限變成 87 |
| 3072 嗜血者 | 同上 | `overheal_high = 315` | 改成 402，18 級護盾上限變成 402 |
| 6672 海妖殺手 | `kraken_strike.LevelDamage` | `kraken_low = 150` | 改成 76，測試中第三擊共 177.71，舊版為 253.375 |
| 6672 海妖殺手 | 同上 | `kraken_high = 200` | 改成 284，測試中第三擊共 390.39，舊版為 304.5 |
| 3147 幽魂面具 | `suffering.DamageRamp` | `power = 0.02` | 改成 0.04，交戰滿 1 秒時，100 點傷害變成 104 |
| 6653 黎安卓的折磨 | `suffering.DamageRamp` | `power = 0.02` | 改成 0.05，同樣條件下變成 105 |

海妖測試使用近戰英雄，目標生命值 10,000、物防 0。三次普攻各 100，第三次命中後目標已損失 3% 生命。額外傷害再乘上 `1 + 0.75 × 0.03`。兩個等級端點各用一個獨立測試。所有試改都在測試專用資料表內進行，正式資料保留原本數值。

## 裝備索引

| 裝備 ID | 在 `effects[]` 尋找的鍵 | 行為 |
|---|---|---|
| 1043 | `sting` | 反曲弓命中傷害 |
| 1054、1056 | `helping_hand`，另有 `endure` 或 `drain` | 小兵傷害、受傷後回復及戰鬥中回魔 |
| 1101、1102、1103 | `companion`，另有 `embers`、`scorch`、`scorch_slow`、`gust` 或 `courage` | 打野夥伴綁定和各自的進化能力 |
| 2003、2055 | `regeneration`、`place_ward` | 藥水延長與控制守衛放置、視野、恢復及賞金 |
| 2420、3157 | `stasis` | 單次或可重複使用的凝滯 |
| 2508、6653 | `inflame`、`torment` | 法術命中後灼燒，兩件同時持有時採用 6653 |
| 3036、3047 | `giant_slayer`、`plating` | 依額外生命增傷、普通攻擊減傷 |
| 3044、3071、3078 | `rage` | 命中或造成物理傷害後的短暫移速 |
| 3053 | `claws`、`lifeline` | 依基礎物攻加成、低生命護盾 |
| 3057、3078 | `spellblade` | 施法後強化普攻、命中後冷卻 |
| 3068、6660 | `immolate` | 戰鬥中每秒灼燒周圍敵人，對小兵、野怪各有倍率 |
| 3071 | `carve` | 多位持有者共用的降防疊層 |
| 3072 | `ichorshield` | 溢補護盾上限隨等級成長 |
| 3075、3076 | `thorns` | 反傷與減療，分別設定傷害公式、強度及期限 |
| 3077、6631 | `cleave`，另有 `crescent` 或 `breaking_shockwave`、`breaking_haste` | 普攻濺射、主動範圍效果及命中英雄加速 |
| 3142 | `haunt`、`wraith_step` | 脫戰移速、主動加速與穿透單位 |
| 3145、6655 | `revved`、`echo` | 額外傷害、次要目標選取和延遲命中 |
| 3147、6653 | `suffering` | 戰鬥中按時間增傷，兩件同時持有時採用 6653 |
| 3153 | `mist`、`claw`、`claw_slow` | 當前生命傷害、指定目標計數與緩速 |
| 3190 | `devotion` | 依受益者等級給予範圍衰減護盾 |
| 4401 | `absorb`、`dissipate` | 魔法傷害和控制分別加層，滿層增加魔防與移速 |
| 6672 | `bring_it_down`、`kraken_strike` | 持有者累積命中數，達標後依等級與目標已損生命造成傷害 |
| 6692 | `ever_rising_moon`、`moon_damage`、`moon_shield` | 同一目標連擊觸發額外傷害和自身護盾 |

三種夥伴共用 [jungle.json](../content/jungle.json) 中的 `companion_effects`。`treats` 定義餵食門檻與獎勵，`hunting` 定義攻擊、回血及對野怪的倍率，`meal` 定義擊殺營地的回復和經驗，`smite_upgrade` 定義重擊升級。進化移除背包中的裝備後，世界仍保留初始夥伴 ID 和累積進度。

## 哪些流程仍在 Rust

- [裝備驗證](../sim-core/src/item_contracts.rs)會檢查每種道具需要的觸發、作用對象、時間、公式輸入、層數與基本操作。遺漏必要效果、重複綁定、舊效果數值放回 `stats`、零長度冷卻或不合法的週期會在建置或讀取時被拒絕。
- [屬性重算](../sim-core/src/economy.rs)在購買、出售、升級和狀態改變時更新命中、反傷和減傷等快取。[裝備處理](../sim-core/src/equipment.rs)仍判斷事件資格與目標，並保留物品 ID 對應及同類效果的優先順序。[傷害結算](../sim-core/src/settle.rs)處理護盾吸收、致死與冷卻提交。
- 關於同一敵人的連擊，殞落和星蝕共用計數函式，換目標或到達期限就重算。海妖依持有者計數。黑切仍會依來源、目標生命輪次與時間去重。日炎與巴米採全局秒鐘脈衝，受擊或攻擊只刷新生效期。重創選用當刻最強的有效來源，該來源結束後可回到較弱的效果。
- [每局狀態](../sim-core/src/effects.rs)保存限時效果、藥水與週期事件。個別裝備的充能、冷卻、連擊和打野進度仍在該英雄的 `Gear`。商店的購買資格、背包上限、配方折抵、守衛實體和打野進化流程保留專屬 Rust 判斷。
- `stats` 仍管理攻擊力、攻速、生命、物防等一般屬性和常駐修正。新增既有操作以外的行為，需要同時擴充 Rust 型別、執行與驗證。這份清單只涵蓋本專案已實作的效果，沒有額外還原正式遊戲未實作的被動。

## 驗證紀錄

以 Git `ea55941` 為起點。先在原版執行裝備測試，36 項通過，8 項失敗。失敗分別是上述 7 個讀值測試及 35 件覆蓋率檢查。保留這些案例並新增其他交互、異常設定與精度測試。

- [裝備測試](../sim-core/src/equipment_test.rs)共 59 項，其中 [41 項新測試](../sim-core/src/equipment_test/migration.rs)涵蓋改值、共享規則、計時、異常資料及強弱效果重疊。[參數測試](../sim-core/src/equipment_test/migration/parameters.rs)包含連擊換目標、範圍、進化、控制守衛和時鐘案例。
- 隔離比對使用舊版和新版引擎，兩邊讀入種子 7001 的相同陣容和 17,959 筆原始指令。直接比較每個 Tick 的命中和雙方事件位元組。首輪在第 38,659 和 41,298 Tick 發現兩筆星蝕遠程傷害有末位差異。先合成遠程百分比再乘生命後，51,900 Tick 逐刻比對全部一致。這項比較不包含規則版本和快照本身，兩者會隨建置不同。

- `.\run.ps1 release` 通過 349 項一般 Rust 測試與 2 項單局長測、格式、Clippy、離線內容驗證、原生版與 WebAssembly 的 143 筆請求比對。Host 的批次、前台、安裝及單局共 16 項，PlayerAdapter 34 項通過。無頭 Chrome 已走訪 76 件裝備和 50 個技能欄位，並驗證玩家輸入及畫面更新。
- 新版重新進行同一種子、配對和輸入來源的完整對局，17,959 筆指令與原版一致。原生版再次核對 35,110 次命中的內容摘要，結果與舊版相同。新原生版與 WebAssembly 的逐刻摘要共 58 個檢查點一致，主堡摧毀時是第 51,900 Tick。這一局只能驗證該組輸入，不能涵蓋所有裝備組合。

無頭 Chrome 以 16 倍速播放新版回放，實測 15.99 倍。終局時間、勝方和狀態雜湊均通過驗證，遺失事件和頁面錯誤皆為 0。

### 版本與重播

本次使用 `LDB8` 規則包和 `LSS5` 世界快照。玩家輸入、觀測、33 ms 時鐘和 V2 回放容器不變。舊快照的欄位布局不同，舊回放也必須匹配原規則雜湊。這次的逐刻比對在分開編譯的新舊測試環境中執行，正常載入回放仍會驗證版本。

- 本機回放位於 `reports/item-review/7001-5e70d53a.rift`，可從選角頁「載入回放」開啟。和瀏覽器驗證結果一同保留在本機，未納入 Git。
- 規則雜湊為 `5e70d53a70c0670ccdf3d0da9ee1cc3e942632d6b001d7b7dca1979e89c25194`。
- 終局狀態雜湊為 `fce68f4800fec8cc1dfbfea5da334ffbc826221cca84df178744c6a9d1f95302`。

在引擎根目錄依[建置說明](../README.md#從-git-建置)備妥工具後，可用下列指令重新執行測試。第二行只跑裝備測試。

```powershell
$env:CARGO_HOME = (Resolve-Path .cargo-cache).Path
cargo test --locked --offline -p sim-core --lib equipment_test:: -- --test-threads=1
.\run.ps1 release
.\.venv\Scripts\python.exe -B python/test_single_match.py
.\.venv\Scripts\python.exe -B tools/catalog_test.py
.\.venv\Scripts\python.exe -B tools/smoke.py
```
