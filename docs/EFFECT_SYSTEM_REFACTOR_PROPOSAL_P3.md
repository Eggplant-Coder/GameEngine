# P3 重構提案｜讓納瑟斯成為第 11 位正式英雄

**狀態　已實作 P3.2c，待 P3.3 整套驗收**　｜　**開發版　R003.A001.B0003**　｜　33 ms / Tick，5v5，固定 10 席

[P3.2c 視野驗收紀錄](P3_2C_REVIEW.md)記錄一般揭露、真視和區域遮擋。R002.A001.B0002 仍為既有正式版本。

[P3.2b 冷卻與前搖驗收](P3_2B_REVIEW.md)記錄新實測、技能時序與 8 個延遲冷卻欄位。

[第一輪驗收紀錄](P3_0_1_REVIEW.md)記錄 W、P 的遷移。[P3.2 驗收紀錄](P3_2_REVIEW.md)記錄 E、R、Q 的實際結果與來源。下文保留提案時的 BEFORE 與 AFTER 供比較。既有範例的 Q 暴擊規則依本輪確認更新。

> P3 的首位英雄是納瑟斯。完成標準是從選角畫面選他，進入正常對局，完整使用 P、Q、W、E、R，存檔與回放都能重現。

**第一輪先做兩件事。** 用未刪減的納瑟斯原稿跑完整對局測試（P3.0），再以 W、P 示範如何讓驗證器認出已支援的效果組合（P3.1）。這一輪不開放選角。六個既有函式逐步調整，先保留有效的安全檢查。

快速審閱可按第 1 節（分工）→ 第 2 節（六個函式）→ 第 4.3 節（W 完整範例）→ 第 5 節（決策）閱讀。第 4 節涵蓋 P、Q、W、E、R。文中 BEFORE 來自目前的程式及候選原稿，AFTER 是設計建議。數值引用專案內的原稿，不代表已重新查證外部版本。

## 1. 先分清楚三個問題

| 問題 | 誰回答 | 納瑟斯 E 的例子 |
|---|---|---|
| 真的能運作嗎？ | **P3.0 單局測試**。用完整原稿在 World 中施放，觀察事件和狀態 | 已有測試看到首擊與五跳。還要證明視野何時開始、何時消失 |
| 這份設定能放進正式包嗎？ | **P3.1 正式技能契約**。在建置時驗證設定與執行程式能否對上 | 目前 `validate_plan()` 直接拒絕正值的 `CreateArea.delay_ms`，即使候選路徑已能延遲建區 |
| 玩家能選到嗎？ | **P3.3～P3.4 整套驗收與發行**。名錄、規則包、素材、席位與操作介面須一致 | 五欄通過之後還要登錄英雄、建置模型與 HUD、打通選角和回放 |

**正式技能契約**是引擎在打包前對一份技能設定做的檢查。例如 JSON 宣告「只有強化普攻的直接擊殺才加層」，Rust 就要能分辨這次擊殺來自強化普攻、一般普攻或附加傷害，而且真的會使用這項條件。欄位能讀進記憶體，只回答了格式問題。

### P3.0 和 P3.1 怎麼配合？

```text
                    同一份完整候選技能 JSON
                               │
             ┌─────────────────┴─────────────────┐
             ▼                                   ▼
 P3.0  測試用名錄與實戰案例            P3.1  建置時檢查與執行綁定
             │                                   │
 用正常指令、完整五欄進入 World         逐項核對事件、條件、目標、時間與操作
             │                                   │
 輸出每 Tick 的實際結果、缺口            輸出每條規則的執行入口、拒絕原因
             └─────────────────┬─────────────────┘
                               ▼
                  P3.2  有缺口就補共用能力
                               ▼
                 P3.3  原稿與正式路徑結果比對
                               ▼
                  P3.4  正式名錄、選角、發行
```

兩邊可以獨立失敗。**能跑但被拒**，先檢查是不是驗證規則太窄。**能編譯但行為不對**，修執行器或資料。**缺資料**，明列缺口，保留拒絕。測試通過不會自動加入正式名錄。

## 2. 正式技能契約的六個函式（處理方向已確認）

**六個函式都保留。** 部分驗證邏輯已跟不上 P1、P2 的執行能力。P3 以 `valid_route()` 為主要重構對象，讓共用技能組合依實際處理能力通過驗證，逐步減少對 `check_custom()` 英雄專屬分支的依賴。

六個都是 R002 仍在使用的 Rust 函式。它們在建置與載入規則時檢查設定。玩家按 W 時，World 另外檢查當前目標、施法距離、魔力及冷卻。這兩個階段的職責不同。

```text
BEFORE　建置正式技能
build.rs
└─ SpellDefinition::validate → validate_slot
   ├─ 施放目標、充能與基礎設定
   ├─ EventIndex::compile_spell
   │  └─ 事件來源、輸入、引用、循環、必要參數
   ├─ validate_plan()                     技能動作與參數
   ├─ check_handlers()                    正式執行器限制
   ├─ 名稱、消耗、冷卻、等級表
   └─ spell_contracts::validate_spell
      ├─ 多發射入口另有拆分驗證
      ├─ 每條效果規則
      │  ├─ valid_selector()              事件、條件與目標
      │  ├─ valid_header()                也會呼叫 valid_selector()
      │  └─ 其他觸發限制、疊層與重套
      ├─ valid_route()                    舊分類與施放方式是否相容
      ├─ validate_parameters()            參數名稱、數量與用途
      └─ 按 Route 核對操作及未使用規則
         └─ 只有 Route::Custom 才進 check_custom()
```

[建置入口](../sim-core/build.rs) · [技能驗證入口](../sim-core/src/catalog.rs) · [事件圖](../sim-core/src/graph.rs) · [正式契約](../sim-core/src/spell_contracts.rs)

| 函式 | 目前職責 | P3 已確認決策 | 遷移時要保留的檢查 |
|---|---|---|---|
| [`validate_plan()`](../sim-core/src/actions.rs) | 技能動作、位移、發射與重施 | 🟡 重構 | 保留數值與時序檢查。由動作處理器宣告支援的參數組合，涵蓋 Q 的強化普攻權限與 E 的延遲建區 |
| [`valid_selector()`](../sim-core/src/actions.rs) | Trigger、Condition、Target | 🟡 重構 | 每個觸發入口都須提供條件需要的資訊，執行時也要實際判斷，例如 Q 的擊殺來源 |
| [`valid_header()`](../sim-core/src/definitions.rs) | 持續時間、週期、疊層 | 🟢 保留並擴充 | 支援 R 繼承技能期限，拒絕缺少期限或多重期限。保留裝備共用的驗證 |
| [`check_handlers()`](../sim-core/src/bindings.rs) | 確認有對應執行器 | 🟡 更新過時限制 | 逐項確認 R 的跟隨區域、變身及期限都有處理器，再解除對這類組合的限制 |
| [`valid_route()`](../sim-core/src/spell_contracts.rs) | 整招技能的執行路徑 | 🔴 主要重構對象 | 普通組合依動作、目標及事件決定路徑。保留尚未遷移的路徑與專屬 Rust 處理器檢查 |
| [`check_custom()`](../sim-core/src/spell_contracts.rs) | 按 `(champ, slot)` 檢查英雄專屬組合 | 🔴 減少依賴 | P 的等級吸血和 W 的雙曲線改走共用驗證，只有真正需要專屬行為時才保留個別分支 |

另有一個不能漏掉的 `validate_parameters()`。納瑟斯 P 的**第一個拒絕點**就在這裡，甚至還沒走到 `check_custom()`。刪掉未使用參數檢查會讓拼錯的數值悄悄失效。

`Route` 是 Rust 從動作推導的分類。例如 `CreateArea` 通常歸為 `Instant`；`Custom` 也可能只代表分類器沒有找到更特定的分類。它們不是技能作者要補回 V3 JSON 的根層 `Delivery`，也不等於實際的觸發時間。

## 3. P3.0 先建立能信任的測試，P3.1 再讓正式驗證讀懂組合

### P3.0　完整候選英雄測試環境

**BEFORE**　[現有隔離測試](../sim-core/src/spells_test/v3_scenarios.rs) 能載入一套候選技能，但 [Rules](../sim-core/src/rules.rs) 的測試欄位 `isolated` 只有一組五欄。不同候選英雄會共用這個查找位置。部分案例會先移除缺半徑的視野或缺速度的位移，再測其餘路徑。這對驗證局部行為有用，無法證明完整原稿可發行。

**AFTER**　增加僅供測試的候選名錄，依英雄鍵與槽位解析技能。沿用 World、指令、計時、碰撞與傷害程式；測試環境只改變載入哪一份定義。正式名錄和通訊 ID 保持不變。

```text
BEFORE    讀取任一候選英雄的 W  →  isolated[2]，只有一套
AFTER     讀取納瑟斯 W           →  候選名錄[nasus][W]  →  Wither
          讀取阿姆姆 W           →  候選名錄[amumu][W]  →  Despair
          兩名納瑟斯             →  共用定義，各自保存施法與層數
```

圖中的名字用來說明查找關係，建置時可先解析成索引。測試環境不需要替候選英雄發行永久 ID，也不需要另寫一套模擬器。

| 先寫的測試 | 通過條件 |
|---|---|
| 原稿完整性 | 保存五欄原稿指紋及操作數，檢查載入前後未刪除、替換或補造操作。缺參數的案例保留為明確拒絕 |
| 不同候選英雄同場 | 納瑟斯與阿姆姆各自讀到自己的五欄、數值及冷卻。交換隊伍與席位後仍正確 |
| 同一英雄多席 | 兩名納瑟斯共用唯讀定義，各自持有層數、增益、施法序號和冷卻。死亡、換生命或還原不互相污染 |
| 正常操作入口 | 主案例從技能升級、施放、移動、普攻指令開始。直接呼叫命中函式的測試保留為單元測試，另行計數 |
| 負例 | 使用現有缺參數的候選原稿，確認在扣魔、進 CD、產生投射物之前拒絕，不得取得完整驗收標記 |

候選環境的快照沿用同一份測試規則與對應的原稿指紋，禁止把候選資料冒充正式 R002 快照。正式公開回放留到整套登錄後驗收。

### P3.1　按組合驗證正式技能

**AFTER**　沿用 [EventIndex](../sim-core/src/graph.rs) 的 `key`、`from`、事件索引與循環檢查。額外記錄每條規則各個操作的執行入口、必要輸入及時間來源。這一份編譯結果供驗證與執行共用，避免兩邊各猜一次。

```text
套件內的技能定義
  ├─ 技能層    可選目標、消耗、施放階段、冷卻
  ├─ 規則層    from → triggers[] → conditions[] → target
  ├─ 操作層    basic_effects[0..n] → 各自的處理器與參數
  ├─ 時間層    誰保存期限、誰發出週期事件、何時終止
  └─ 整套英雄  跨技能冷卻、計數器、引用唯一性
                  │
                  ▼
     編譯結果（IR）＝ 事件索引 + 已驗證的操作綁定
                  │
                  ├─ 完整且有唯一處理路徑 → 可進入正式驗收
                  └─ 缺少、重複或有歧義 → 指出欄位和原因
```

- `triggers[]` 任一符合即可，`conditions[]` 全部都須成立。若多個事件都能觸發，每個事件都要提供必要輸入。`from` 限定同一技能內的來源規則，`target.ref` 指向操作對象。
- 每個可執行操作都要有明確處理方式。允許同一處理器一次讀取多項操作，例如 W 的兩條曲線；不得只驗證第一項就把整條規則標為完成。
- 每個有行為意義的參數須有讀取者。重複資料先檢查一致性，再移除多餘來源。保留數值範圍、等級表、觸發預算及同 Tick 仲裁。
- 例如 E 的 `stats.sight` 和 `Vision.radius` 都寫 200，R 的 `stats.range_bonus` 和 `ModifyStat(AttackRange)` 都寫 50。先核對 Rust、HUD 和靜態資料表各自讀取的位置。若只是顯示用副本，改由正式定義匯出。**Q 與 R 各自增加的 50 是不同效果**，不能跨技能去重。
- 建置時解析為既有 ID、enum 或索引。沿用原生與 WASM 共用的 Rust 路徑，不需要每 Tick 解析 JSON、以英雄名字查表，或把所有技能轉成通用腳本。
- 先並行產生舊驗證與新驗證的差異，單次只切換已有正反案例的組合。每次施放只走一條執行路徑。舊驗證通過、新驗證拒絕時先調查；新驗證通過、舊驗證拒絕時必須附上實際執行與反例證據，禁止用「任一通過即可」放行。

## 4. 納瑟斯 BEFORE / AFTER

[候選技能原稿](../content/reserve/abilities.json) · [原稿待核項目](../content/reserve/manifest.json) · [正式驗證結果](V3_SUPPORT.md) · [測試與規則對應](../tools/v3_evidence.json)

目前五欄各有單局正例，13 條效果規則中 12 條有測試對應。只有 E 的 `vision` 沒有正向單局對應。**正式契約 0/5。** 兩項數字衡量不同的事，不能把 12/13 當成英雄完成度。

| 槽 | 現在分類 | 規則有正例 | 第一個拒絕點 | AFTER 要驗證的組合 |
|---|---|---:|---|---|
| P | Custom | 1/1 | `stats.level_steps: unused by Custom` | 英雄等級 → 屬性重算 → 生命偷取 |
| Q | Empower | 3/3 | `EmpowerAttack.permissions: unsupported attack policy` | 強化普攻 → 命中 → 直接擊殺歸因 → 永久計數器 |
| W | Custom | 1/1 | `no Custom execution route for Enemy` | 敵方英雄 → 兩個隨時間變化的屬性 |
| E | Instant | 4/5 | `CreateArea.delay_ms: delayed creation unsupported` | 指定地點 → 延遲建區、視野、首擊、五跳及降防 |
| R | Instant | 3/3 | `missing live duration, query or presentation contract` | 一個期限 → 變身、跟隨區域、修改 Q 冷卻 |

現行驗證遇到第一個錯誤就停止。上表列第一個拒絕點，以下也列出從其他檢查或執行程式看到的問題。AFTER 的箭頭表示擬議的綁定關係，並非新增的 JSON 語法。

### 4.1 P　Soul Eater｜重複參數要找出真正使用者

**BEFORE · 原稿完整單欄**

```json
{
  "name": "Soul Eater",
  "target_type": "Passive",
  "cast": 0, "cost": [0], "cd": [0],
  "stats": {"level_steps":[1,7,13]},
  "effects": [{
    "key": "life_steal", "triggers": ["OnStats"],
    "target": "Owner", "timing": "Once",
    "basic_effects": [{"ModifyStat": {
      "stat": "LifeSteal", "values": [0.1,0.15,0.2],
      "scaling": {"levels":[1,7,13]}
    }}]
  }]
}
```

[屬性重算](../sim-core/src/economy.rs) 已讀取 `ModifyStat.scaling.levels`，用英雄等級挑選 `values`。`stats.level_steps` 又寫了一份相同門檻，正式參數檢查找不到使用者。即使刪掉這份重複資料，仍需確認正式綁定和執行入口。

**AFTER · 建議的單欄資料，僅移除重複門檻**

```json
{
  "name": "Soul Eater",
  "target_type": "Passive",
  "cast": 0, "cost": [0], "cd": [0],
  "stats": {},
  "effects": [{
    "key": "life_steal", "triggers": ["OnStats"],
    "target": "Owner", "timing": "Once",
    "basic_effects": [{"ModifyStat": {
      "stat": "LifeSteal", "values": [0.1,0.15,0.2],
      "scaling": {"levels":[1,7,13]}
    }}]
  }]
}
```

```text
OnStats → life_steal → ModifyStat(LifeSteal) → StatSystem
                      讀取英雄等級與唯一一份 levels
                      從裝備與基礎屬性重新計算總值
```

P3.0 先原樣跑 BEFORE，並驗證兩份門檻一致。P3.1 確認資料匯出和介面均不需要舊欄位後才遷移。兩份不一致時直接報錯。只刪欄位仍不算完成，必須確認升級及多次重算都生效。

**驗收**　等級 1、6、7、12、13、18 的被動貢獻依序為 10%、10%、15%、15%、20%、20%。連續重算、買賣裝備不累加第二次。再用正常普攻核對回復量。缺門檻、門檻未遞增或數量不符都應拒絕。

### 4.2 Q　Siphoning Strike｜能加層，不代表每個條件都有執行

**BEFORE**　原稿有三條規則。`validate_plan()` 先擋下 `permissions`，`kill_stacks` 另有 selector 問題。現有 `Route::Empower` 也會按英雄核對既有招式清單。只把納瑟斯加到名單，仍無法證明前搖、暴擊和排除條件都在正確時點執行。

[現有擊殺測試](../sim-core/src/spells_test/v3_scenarios.rs) 由 `enhanced_basic` 和 `settle` 驗證一般小兵與砲車的加層。測試中直接建立命中，沒有走完移動、進入射程、開始前搖及取消指令。

| 原稿要求 | 現行路徑 | AFTER |
|---|---|---|
| `permissions.bonus_range = 50` | [攻擊距離](../sim-core/src/mobility.rs) 讀取 `stats.range_bonus`，兩處都寫 50 | 規劃以 permissions 為主，舊欄位先驗一致，所有讀取者切換後才移除。R 增加的射程獨立處理 |
| `uncancellable_windup = true` | 舊版使用固定 0.167 秒估值 | P3.2b 移除估值。Q 在開始出手時讀取普通攻擊前搖，是否可取消另由 permissions 決定 |
| `crit_applies_to_base_only = true` | 舊版[強化普攻](../sim-core/src/mobility.rs)合併同學派傷害後，[暴擊結算](../sim-core/src/settle.rs)也會放大疊層傷害 | P3.2 依[電腦版 Wiki](https://wiki.leagueoflegends.com/en-us/Nasus)和本輪確認，暴擊基數為普攻本體加 Q 技能等級的固定值。疊層及道具附傷不乘暴擊倍率，整次仍只觸發一次普攻相關效果 |
| `KilledWith`、`Exclude`、永久計數器 | [擊殺處理](../sim-core/src/spell_effects.rs) 已有致死、普攻、目標種類等分支；仍須核對每個宣告條件 | 由結算結果提供擊殺來源、目標群組和是否次要傷害，再套用條件。缺少必要資訊時拒絕該組合 |

**AFTER · 一次攻擊的因果關係**

```text
OnRelease → empower_attack → EmpowerAttack → 普攻系統
                                  │
                       OnEmpoweredHit（from = empower_attack）
                                  ▼
                            bonus_damage
                     （普攻本體 + Q 固定值）× 暴擊倍率 + 疊層
                                  ▼
                         DamageSystem 結算
                                  │
                      致死結果 → OnKill（原稿無 from）
                                  ▼
                      kill_stacks → 條件全數符合
                                  ▼
                      UpdateCounter(SiphoningStrike)
```

`kill_stacks` 是擊殺結果上的條件判斷。不能只因 Q 正在生效，就把同 Tick 的裝備、其他技能或隊友擊殺算給 Q。原稿的 `OnKill` 不需硬補 `from`。

**驗收**　Q1 的加成為 30 加既有永久層數。普通小兵 +4，接著砲車 +10，總計 14。未擊殺、普通普攻、次要傷害與排除目標不加層。另測英雄、大型野怪、塔與非塔建築的分別判定。測試消耗、未使用到期、死亡、R 期間與中途讀檔的 CD 和永久層數。不可只測最終 HP。

### 4.3 W　Wither｜最適合先做的契約範例

**BEFORE · 同一份資料可以執行，卻被分類擋下。** 原稿指定敵方英雄，範圍 700，前搖 0.25 秒。`wither` 是一條規則，內含兩個 `ModifyStat`。分類器找不到投射物或其他主要動作，回傳 `Custom`。`valid_route()` 未允許這個敵方指定組合。

[spellbook.rs](../sim-core/src/spellbook.rs) 已能辨識有曲線的敵方指定效果，[apply_ramp](../sim-core/src/timelines.rs) 也會逐項套用。正式驗證與實際執行在這裡產生落差。

**AFTER · 保留 W 的原始 JSON，改變編譯器的判斷方式。**

**把 W 放進兩種驗證流程。** 同一份原稿的兩個操作都在 `wither` 下，這是今天的完整 W，AFTER 不增加設定欄位。

```json
{
  "name": "Wither", "target_type": "Unit",
  "target_filter": {"team":"Enemy","kinds":["Hero"]},
  "cast": 0.25, "cost": [80], "cd": [15,14,13,12,11],
  "stats": {"range":[700]},
  "effects": [{
    "key": "wither", "triggers": ["OnRelease"], "target": "EnemyHero",
    "timing": "Duration", "duration_ms": 5000,
    "stacking": {"scope":"SourceTarget","max":1,"on_reapply":"Refresh"},
    "basic_effects": [
      {"ModifyStat": {
        "stat":"Slow", "values":[0.35],
        "scaling":{
          "ramp_per_second_by_rank":[0.03,0.06,0.09,0.12,0.15],
          "max_by_rank":[0.47,0.59,0.71,0.83,0.95],
          "max_at_modified_duration_end":true
        }
      }},
      {"ModifyStat": {
        "stat":"AttackSpeedReduction", "values":[0.2625],
        "scaling":{
          "ramp_per_second_by_rank":[0.0225,0.045,0.0675,0.09,0.1125],
          "max_by_rank":[0.3525,0.4425,0.5325,0.6225,0.7125],
          "max_at_modified_duration_end":true,
          "blocked_by_slow_immunity":true
        }
      }}
    ]
  }]
}
```

```text
BEFORE　按目前的分類判斷（簡化）
    route(W) 得到 Custom
    valid_route(W, 英雄名, 技能槽) 找不到相符入口
    → 拒絕，即使候選路徑已有 apply_ramp

AFTER　編譯器應產生的綁定摘要（示意）
    來源      OnRelease，已選取的單位及其生命輪次
    目標      EnemyHero，由 target_filter 限定
    期限      5000 ms，依控制修正，共用該次生效起點
    操作 0    Slow                 → Status::Slow
    操作 1    AttackSpeedReduction → Status::Cripple
    執行入口  apply_ramp，單次呼叫處理兩項
    覆蓋檢查  2 / 2，無未使用的行為參數才可接受
```

若使用既有 `apply_ramp`，不能又讓通用派發器對兩個操作各執行一次同一個迴圈。若日後改成逐項派發，舊入口必須同步退出。這項限制應以執行次數測試，因為重複套用 Refresh 後的最終數值可能看起來完全相同。

| 編譯檢查 | 執行檢查 |
|---|---|
| 施法入口能提供目標，篩選器只允許敵方英雄 | 收件與施放依現行可見性和合法性規則，釋放時重驗目標身分與生命輪次，不改選其他人 |
| 兩段操作各自有曲線、五級增幅與上限，且處理器讀取相應參數 | 各自計算強度，按控制規則處理韌性與免疫，結束後恢復當下正確屬性 |
| 期限 5000 ms、`SourceTarget`、`Refresh` | 同來源重套和不同來源並存分開驗證，不能解除其他來源 |

**驗收**　以 W1 原稿為例，移速緩速由 35% 至上限 47%，攻速降低由 26.25% 至上限 35.25%。驗證起點、變化中、上限、到期與中途換生命。故意讓第二條曲線少一級，應明確指出 `wither.basic_effects[1]`，不能因第一項合法就通過整條。

W 是第一個建議遷移的欄位。它能用既有處理器證明按組合驗證的價值，並能檢查一條規則內是否真的執行了多個操作。

### 4.4 E　Spirit Fire｜延遲建區和視野有不同的時間起點

**BEFORE**　[動作檢查](../sim-core/src/actions.rs) 拒絕 `CreateArea.delay_ms > 0`。即使解除這一條，現有 `Instant` 地面區域契約還會要求其他既有技能的固定效果組合。候選路徑已測出首擊、五跳與降防，視野仍缺獨立證據。

下表分開列出五條原稿規則。`field` 與 `vision` 都監聽釋放，後三條才有 `from: field`。

| key | Trigger | from | 目前資料 |
|---|---|---|---|
| `field` | OnRelease | 無 | 地面圓形，半徑 400，延遲 264 ms，存在 5000 ms |
| `vision` | OnRelease | 無 | 半徑 200，持續 2500 ms |
| `initial_damage` | OnAreaStart | field | 一次魔法傷害 |
| `burn` | OnAreaPulse | field | 每次脈衝一次魔法傷害，間隔由區域提供 |
| `armor_reduction` | WhileInsideArea | field | 在區域內刷新降防，原稿持續 1000 ms |

**AFTER · 按每條規則自己的時間與對象綁定**

```text
OnRelease
  ├─ field  → CreateArea → AreaSystem 等到 start
  │                         ├─ OnAreaStart    → initial_damage  → DamageSystem
  │                         ├─ OnAreaPulse    → burn            → DamageSystem
  │                         └─ WhileInsideArea→ armor_reduction → EffectSystem
  └─ vision → Vision → VisionSystem（起算點須和選用的 Trigger 一致）
```

區域持有自己的 `start` 與 `PulseSchedule`，不再另排第二份計時工作。視野也不應因本招另有一個區域就自動套用它的延遲。

**33 ms 時序對照。** 假定 T0 開始、沒有中斷、沿用原稿「從釋放後再延遲 264 ms」。以下是依目前程式推算的處理 Tick，不能直接當作外部遊戲的確認數據。

| 階段 | 推算 |
|---|---|
| 釋放 | `ceil(250 / 33) = 8`，即 T8 |
| 建區及首擊 | `8 + ceil(264 / 33) = 16`，即 T16 |
| 五次脈衝 | `16 + ceil(n × 1000 / 33)`，即 T47、T77、T107、T138、T168 |
| 自然到期 | T168 仍提交最後一跳，不另外發出第七筆傷害 |
| E1 零 AP 的原始傷害 | 目標全程留在區內時，首擊 50 加五次 10，共 100，尚未計入抗性等判定 |

**發現一個時間差。** [release_actions](../sim-core/src/spellbook.rs) 在釋放時加入視野，卻把到期設成 `area.start + 視野期限`。[可見性檢查](../sim-core/src/world.rs) 查區域的 `until`，沒有等待建區的視野起點。按此推算，T8 就可能取得視野，到 T92 才失效，多算了建區前的 8 Tick。這是靜態發現，先用沒有其他視野來源的場景重現。

| 選擇 | 宣告 | 視野有效區間 | 建議 |
|---|---|---|---|
| 目前程式推算 | 釋放即建立，截止從建區算 | `[T8, T92)` | 保留為 BEFORE 測試，不自動認定正確 |
| 由釋放開始 | `OnRelease`，無 `from` | `[T8, T84)` | **暫按原稿驗證**，持續 `ceil(2500 / 33) = 76` Tick |
| 由建區開始 | `OnAreaStart`，`from: field` | `[T16, T92)` | 若來源確認此時序才改綁定，並讓處理器使用視野自己的期限 |

`[T8, T84)` 表示含 T8、不含 T84。驗收前要確認傷害延遲的起算點及視野時長。若來源確認該版本根本沒有此效果，就應回到資料審查，不能猜一個半徑或靜默移除。

**驗收**　先測 T7、T8、T15、T16、T83、T84、T91、T92 的視野（處理 Tick，觀測時另核對已完成的 Tick）。分別置入視野圈內及傷害圈內但視野圈外的目標，排除英雄自身視野的干擾。再測離區、重入、多施法者、降防殘留與末跳前還原。現有 [E 單局案例](../sim-core/src/spells_test/v3_scenarios.rs) 核對了相對脈衝時間，尚須增加絕對起點斷言。

### 4.5 R　Fury of the Sands｜一個技能期限，三種使用方式

**BEFORE**　[`check_handlers()`](../sim-core/src/bindings.rs) 在技能層看到 `duration_ms != 0` 就回報未有正式契約。[`valid_header()`](../sim-core/src/definitions.rs) 單獨看 `empower` 的 Duration 規則時，又找不到本地期限。支援矩陣列出 `header (empower)`，與建置時先收到的錯誤並不矛盾。

**R 原稿關鍵欄位節錄**，僅展示相關欄位，沒有添加新語法。

```json
{
  "duration_ms": 15000,
  "cooldown_modifier": {"spell":"Siphoning Strike","multiplier":0.5,"apply_to_running":true},
  "effects": [
    {"key":"aura","basic_effects":[{"CreateArea":{
      "radius":400, "radius_per_bonus_size_percent":0.8, "interval_ms":500,
      "anchor":"FollowOwner", "lifetime":"Duration",
      "shape":"Circle", "overlap":"Independent"
    }}]},
    {"key":"empower","timing":"Duration","inherit_duration":true},
    {"key":"aura_damage","from":"aura","triggers":["OnAreaPulse"]}
  ]
}
```

**AFTER · 保留原稿唯一的 15000 ms，建置時解析其使用者**

```text
OnRelease → 取得同一次變身的截止 Tick
   ├─ empower → Form → 生命、物防、魔防、體型、普攻距離
   ├─ aura → CreateArea(FollowOwner) → 每 500 ms 取樣
   │              └─ OnAreaPulse（from = aura）→ aura_damage
   └─ cooldown_modifier → 套件內唯一的 Q → 啟動時縮減剩餘 CD，變身中開始的 CD 乘 0.5
```

- 技能層擁有期限。`empower` 明列 `inherit_duration`，`aura` 的 Duration 型區域在沒有獨立時長時沿用技能期限。編譯時解析兩者，不能要求在三處重填數值。現有 [AreaDefinition::life_ms](../sim-core/src/definitions.rs) 與 [跟隨區域](../sim-core/src/fields.rs) 可沿用。
- `Siphoning Strike` 建置時在同一套技能內解析為 Q，找不到或重名即拒絕。執行時使用槽位識別。`apply_to_running = true` 在變身開始時只縮短已開始的剩餘冷卻一次。
- [冷卻處理](../sim-core/src/spell_timers.rs)在強化普攻消耗或到期時才讀取技能加速與變身倍率。施放時先扣魔，暫停再次施放。R 到期不延長已開始的冷卻。

**驗收**　T0 開始，前搖 200 ms，按現行引擎規則 T7 釋放，T23 首跳，T462 第 30 跳。R1 範圍 `400 + 30 × 0.8 = 424`，每秒上限 240 對應每 500 ms 上限 120。末跳沿用同一次釋放的尺寸。驗證高血量目標、同 Tick 到期、死亡、復活、兩人各開 R、順序交換、舊冷卻不受影響及還原後不多打一跳。已有 [P1 區域測試](../sim-core/src/spells_test/p1_area.rs) 可作起點。

### 4.6 編譯失敗時，開發者應該看到什麼？

以下是提議的診斷畫面，尚未實作。驗證器可收集彼此獨立的錯誤；若缺了必要來源，後續相依項標示為「尚無法檢查」，避免產生大量誤報。

```text
nasus.Q
  empower_attack  → permissions.uncancellable_windup
                    尚未證明取消判定會讀取此欄位
  bonus_damage    → policy.crit_applies_to_base_only
                    同學派合併後缺少可暴擊基數的驗收
  kill_stacks     → OnKill / KilledWith
                    需要能識別強化普攻直接擊殺的已結算結果

nasus.R
  empower         → inherit_duration
                    預期由同一招的 duration_ms 提供期限
  cooldown_modifier.spell
                    預期只解析到一個本英雄技能槽
```

建置工具能檢查欄位與處理器是否綁定。數值是否與來源一致、同 Tick 的行為是否正確，仍由資料審查與單局測試證明。工具輸出要分開列出這三類結果。

## 5. 已確認的六項設計決策

| 項目 | 已確認的做法 | 最容易漏掉的風險 |
|---|---|---|
| P3.0 先測到哪裡 | 納瑟斯全套加一個不同候選對手，另測雙納瑟斯。第二位只用來驗證隔離 | 同一套測試資料被兩位英雄共用，測試結果看似正確 |
| 新舊驗證如何交接 | 新舊並行比對，按組合逐步切換，先 W，再 P、E、R、Q | 只放寬舊規則會把沒有處理器的欄位一起放行 |
| Q 前搖與暴擊 | 前搖跟隨攻速。普攻和 Q 固定值可暴擊，疊層不放大 | 目前採用普通攻擊的前搖公式，精確攻速曲線仍可另測 |
| E 視野 | P3.2 已重現舊版 `[T8, T92)`，依原稿修正為 `[T8, T84)`。傷害區從 T16 開始 | 已分別測試草內可見、不可見但受傷、範圍外不受傷 |
| R 修改 Q 冷卻 | 強化消耗或到期才決定倍率。R 釋放時將 Q 已開始的剩餘冷卻減半，結束時不回調 | 同 Tick 打出 Q 並進入 R 時只能減半一次 |
| 第一版選角 | 先讓玩家在自己的席位選納瑟斯，保留預設十人和原本分隊方式。內建電腦接手前須另驗 | 新英雄缺少出裝或加點表時，切換席位可能讓電腦玩家報錯 |

**資料依據**　Q、R 的跨界冷卻採玩家實測。E 的 2.5 秒視野與 0.264 秒延遲有[電腦版 Wiki](https://wiki.leagueoflegends.com/en-us/Nasus)說明。以 OnRelease 為時間起點及 33 ms 對齊方式依本專案原稿與引擎規則處理。

任何變更都需要明確標示是資料修正、執行修正，還是純驗證器遷移。

## 6. 執行順序與完成標準

| 階段 | 第一個交付成果 | 如何判定完成 |
|---|---|---|
| P3.0　完整候選測試 | 測試用英雄名錄、完整原稿模式、現況對照 | 兩種候選同場與同英雄多席互不污染；缺少必要資料的技能仍會拒絕；不新增正式 ID |
| P3.1　正式契約 | 首先讓 W 依組合驗證，P 用來處理重複參數 | W 走正常指定技入口，兩個操作都能驗證。P 等級門檻有唯一來源。新舊結果可解釋，既有 50 個正式欄位和 36 組裝備／夥伴維持通過 |
| P3.2　補執行缺口 | 依序處理 E 的延遲與視野、R 的共用期限與 Q 冷卻、Q 的普攻和擊殺歸因 | 每個新支援的欄位至少有一個會因改錯設定而失敗的測試。把相同組合套到另一個適用候選欄位，確認可重用 |
| P3.3　整套驗收 | 在隔離的預發行名錄中加入完整納瑟斯，用正式載入器建置 | P/Q/W/E/R 全通過，13 條現有規則的每個操作都有正向證據，無未解決資料缺口。按正常操作驗證 5v5、裝備、同 Tick、死亡復活、快照與回放 |
| P3.4　正式登錄與 GUI | 正式 ID、玩家可選名錄、模型、HUD、內建控制器相容性、同版建置 | 從乾淨建置進入 Chrome，能在原 10 席中選第 11 位英雄、操作、重播、回到選角。原生 Host 與打包 Worker 結算一致 |
| P3.5　分批擴充 | 在後續候選重用已驗證的能力，逐位審查 | 逐位保留原始資料、已知缺口、正式契約、實戰證據、視覺資源與名錄狀態。未過關者繼續留在 Reserve |

P3.0 與 P3.1 都先寫會失敗的測試，再改實作。P3.3 使用臨時的完整正式配置，可先驗證登錄與包的正確性；P3.4 才把這個配置變成給使用者的預設正式包。兩個階段避免在同一份配置重複登錄同一英雄。

### 正式名錄和遊戲席位怎麼分？

```text
基礎數值資料庫             173 位
   ├─ 正式可選名錄          10 → 11 → 最終目標 23 位
   └─ 未登錄數值            不直接開放選角

一場對局的 Roster         10 個英雄 ID，藍 5 + 紅 5
   ├─ 玩家選角              替換指定席位所使用的英雄 ID
   └─ 預設分隊              仍可沿用既有十席配置
```

- [Rust 名錄](../sim-core/src/roster.rs) 已分開 `Champion::COUNT` 與 `SEATS`。保留舊 ID 0～9。若納瑟斯第一個加入則追加英雄 ID 10，席位編號仍為 0～9。
- [規則表](../sim-core/src/rules.rs)、[正式技能](../content/abilities.json)、[候選驗證](../sim-core/src/reserve.rs)、[通訊名錄](../protocol/schema.json)及[打包工具](../tools/package.py) 需同步。升格時調整 Reserve 的資料、標籤、備註和測試清單，依新名錄重建證據，不能把候選的通過標記直接搬到正式包。
- [現有選角](../client/app.js) 是選擇已分配英雄的席位。[分隊](../client/roster.js) 只交換同位置的兩個人。新增英雄須增加「替換該席英雄」的選擇，開局、TAB、換席與回放都應使用實際名單。
- [模型打包](../tools/package.py) 會按正式名錄開啟對應的 GLB。[內容驗證](../tools/verify_content.py) 要求模型顯示設定和正式名錄一致。目前 `engine/client` 未備妥這 13 位的正式模型及顯示設定。納瑟斯的肖像、圖示、技能名稱、說明、動畫與指示器也須一起驗收。可先做引擎驗收，不能把測試名錄當作已可遊玩。
- 目前 [內建控制器](../client/controller.js) 直接存取 `builds[m.champion]` 與 `skills[m.champion]`。第一版若限定玩家操作，就要處理換席後原席交給電腦的情境。完整開放前，必須有可驗證的內建操作支援，或明確限制該入口。AI 訓練和模型均不在本提案範圍。

### 整套驗收不能只相加

1. **Q × R × 裝備**　驗證暴擊與附加傷害、擊殺歸因、冷卻倍率、吸血和疊層。死亡後只保留應保留的永久層數。
2. **W × E × 其他來源**　驗證減速免疫、韌性、護盾、離區殘留、同 Tick 多來源與其他降防共存。不能由一次解除清掉不相關狀態。
3. **跨時間重現**　在 Q 已強化未命中、E 已釋放未建區、R 末跳前各存一次。還原後比較事件順序、狀態、目標生命與剩餘工作。錄製真實送單及預定執行時間，用原生與 WASM 重播。
4. **驗證器回歸**　改錯 `from`、目標、Rank 表、期限或擊殺條件應拒絕。對舊的正式案例保留通過與拒絕兩側，不以刪除條件、空處理器或忽略未知欄位換取通過。

## 7. 13 位候選的建議次序

[現行矩陣](V3_SUPPORT.md)與[候選清單](../content/reserve/manifest.json)顯示，13 位都有基礎數值，12 位有技能原稿，共 60 欄、208 條規則。53 欄至少有一項單局正例，9 欄通過正式單欄驗證，0 位已正式登錄。通過的是維迦 P、Q、E、阿姆姆 Q 及納瑟斯全部五欄。P3.2c 已補阿姆姆 Q 的揭露測試，維迦 E 的擊落仍待補。

| 建議批次 | 英雄 | 主要工作 |
|---|---|---|
| 第一位 | 納瑟斯 | 用一套五欄驗證屬性、指定技、地面區域、跟隨變身、強化普攻和永久層數 |
| 第二批 | 阿姆姆、維迦、卡薩丁 | 自身區域、開關、追蹤彈、層數耗魔。維迦 W 的視野與 R 的彈速須先核對 |
| 第三批 | 索拉卡、墨菲特、布里茨、崔絲塔娜、古拉格斯 | 友方治療、視野、盾與體型、碰撞及位移、延遲落雷與附著引爆 |
| 後續交互 | 趙信、賈克斯、科加斯 | 攻擊和命中的不同計數時點、分段攻擊、防禦與多目標反應、體型與永久成長 |
| 待補原稿 | 卡瑪 | 尚無完整 P/Q/W/E/R，收到來源後再評估 |

目前被標記 `incomplete` 的八欄是維迦 W、R，索拉卡 Q，古拉格斯 Q、E、R，趙信 R，賈克斯 Q。沒有被標記缺值，也可能有估算或語義未確認。批次是建議順序，可以依可信資料與素材供應調整。

## 8. 版本與範圍

P3.2c 的開發版為 **`R003.A001.B0003`**，正式名錄仍有十位英雄。此版變更正式視野判定，尚未發行。後續新增英雄的版本依[版本提案](VERSIONING_COMPATIBILITY_PROPOSAL.md)和[發行檢查](../tools/versioning.py)判定。

| 介面 | 處理原則 |
|---|---|
| R、B | 只做測試或等價驗證器重構不自動升 R。正式加入英雄或改變正式判定時升 R，正式發行才增加 B |
| A | 保持 `observe(seat=i)`、`step(...)`、單位、資料遮蔽和批次語義。驗證舊呼叫端可處理新英雄識別值後才維持 A001 |
| LSB | 十席的 `u8` 欄位足夠。新增英雄仍會改變 schema 摘要。建議在 P3.4 評估 2.2，前提是只追加枚舉且維持既有布局與語義；Python 與 Rust Host 同步發行，維持嚴格配對 |
| LDB、LS | P3.2c 開發版使用 LDB17 和 LS13。正式 R002 套件仍使用 LDB15 和 LS12。跨 R 的回放及快照不混用 |
| Replay | 現為 JSON V3、LRP3、ReplayDigest v2。輸入格式與摘要規格分別審查。即使外層編碼不變，R003 也拒絕 R002 精確重播及快照 |

**目前進度到 P3.2c。** 納瑟斯的五個欄位都通過驗證。P3.3 將在隔離的正式名錄中驗收整套角色，P3.4 才開放選角。
