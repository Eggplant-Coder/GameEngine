# P3.2c 提案｜Sight Module、True Sight 與 LineOfSight

**提案已確認，實作與差異見 [P3.2c 驗收紀錄](P3_2C_REVIEW.md)。** 下列 BEFORE 以 [P3.2b](P3_2B_REVIEW.md) 工作區為基準，33 ms / Tick。李星與酒桶 R 範例保留原稿缺口。

**建議保留 `World::visible(team, unit)` 作為同步查詢入口。** 將分散的可見性規則集中到既有的 `sight.rs`。地形判定繼續呼叫 `Rift::sight(origin, target)`。沿用原有空間索引、事件順序及觀測流程，不增加獨立執行緒、訊息佇列或每 Tick 全地圖掃描。

## 1. 四招先看差異

| 技能 | BEFORE　工作區現況 | AFTER　提案 | 尚待確認 |
|---|---|---|---|
| 阿姆姆 Q | `Control.RevealDuringDash`，位移中直接判為可見 | `HitTarget` ＋ `Standard`，綁定本次追蹤衝刺 | 補測隱形目標、隔牆命中與中斷 |
| 李星 Q1 | 只有英雄基礎數值，無技能原稿 | `HitTarget` ＋ `TrueSight`，由本次印記控制期限 | 僅作規格對照，不新增角色或印記資料 |
| 納瑟斯 E | `Vision.radius = 200`，獨立於傷害區 | 原稿不變，預設 `Standard` ＋ `RadiusOnly` | 草叢兩側同距離回歸測試 |
| 古拉格斯 R（酒桶 R） | `OnImpact` 才提供視野，缺視野半徑 | 候選方案為落點提供 `Standard` ＋ `LineOfSight`，飛行與爆炸另計 | 提示何時出現、視野半徑、遮擋與消失時點 |

審閱時先決定三件事。

1. **模組邊界。** 是否同意保留單一同步查詢，讓 `VisionSystem` 繼續作為技能圖的分類名稱？建議同意。
2. **資料格式。** 是否同意沿用 `EffectDefinition.target`，只為 `Vision` 增加 `detection`、`occlusion` 兩個選填欄位？建議同意，來源期限沿用 `lifetime` 擴充。
3. **酒桶 R 的證據。** 是否同意先建立落點視線測試，保留草案缺值？建議先驗草叢，另驗牆壁。若結果只支持草叢遮擋，就不能直接套用完整的 `LineOfSight`。

## 2. 模組分工

### BEFORE　目前的呼叫關係

```text
World
├─ rebuild_index() → vision: Grid        找可能提供視野的友方單位
├─ visible(team, unit)                   world.rs
│  ├─ revealed_until / dash_reveals()    目前在隱形檢查前直接回傳可見
│  ├─ stealth_at → 控制守衛、防禦塔
│  ├─ 祭壇、臨時 Zone、友方單位
│  └─ 部分來源 → Rift::sight()          navigation.rs
├─ record_sight()                        sight.rs，記錄最後位置與裝備
└─ observe / validate_target / emit       依隊伍視野過濾資訊或驗證目標
```

[world.rs](../sim-core/src/world.rs) 的 `vision` 是空間索引。普通單位視野先找可能覆蓋目標的友方來源，再判斷距離與地形。`ZoneKind::Sight` 現在只看隊伍、期限和半徑。`ZoneKind::Reveal(Team)` 也有中心與半徑，用於攻擊暴露等區域效果，名稱裡的 Reveal 不代表真視。

目前主要風險在判定順序。`revealed_until` 或 [dash_reveals()](../sim-core/src/mobility.rs) 成立時，會提前略過 `stealth_at`。現有隱形狀態主要由[守衛](../sim-core/src/trinkets.rs)使用。完整的英雄偽裝和隱形行為仍待實作，不能把這個風險描述成已在正式英雄身上重現的錯誤。

### AFTER　由 World 同步呼叫 Sight Module

```text
技能圖 BasicEffect::Vision                    既有圖示分類 VisionSystem
     │
     ├─ 區域 → World 內現有 Zone 或所屬區域
     └─ 單體 → 已在運行的 Dash、Mark 或限時揭露
                         │
                         ▼
呼叫端 ───────→ World::visible(team, unit)       sight.rs
                         ├─ 查有效來源、隊伍、期限、目標身分
                         ├─ 區域距離與遮擋 ──→ navigation.rs
                         │                     Rift::sight(origin, target)
                         ├─ 逐一核對來源的偵測能力
                         └─ 回傳 true / false
                                   │
                  ┌────────────────┼────────────────┐
                  ▼                ▼                ▼
            validate_target     observe / emit   record_sight
            再驗指令合法性       過濾可見資訊      LastSeen、裝備
```

| 檔案 | 保留或調整 |
|---|---|
| [world.rs](../sim-core/src/world.rs) | 保留 World 狀態、索引重建、Tick 順序和現有呼叫端。移動 `visible` 的實作後，仍由 `impl World` 提供同名方法 |
| [sight.rs](../sim-core/src/sight.rs) | 集中可見性查詢和各來源的判定。沿用 `record_sight()`，即使該 Tick 沒有外部觀測也要更新記憶 |
| [navigation.rs](../sim-core/src/navigation.rs) | 保留網格射線、牆、透明格、草叢連通標籤與視野門。只回答兩點間是否被擋 |
| [state.rs](../sim-core/src/state.rs) | 每個 World 保存自己的區域、來源、期限和揭露狀態。靜態技能定義可共用 |
| [mobility.rs](../sim-core/src/mobility.rs)、[spellbook.rs](../sim-core/src/spellbook.rs) | 位移、印記和施法者繼續管理自身生命週期。Sight 查詢有效來源，不再建立平行倒數 |
| [graph.rs](../sim-core/src/graph.rs) | 保留 `System::Vision` 分類與 `EventIndex`，建置時解析來源和參數 |
| [Client](../client/view.js) | `FloorFog` 仍屬地板顯示。判定結果以引擎的隊伍觀測和指令驗證為準。本提案不改畫面 |

`LineOfSight` 是兩點之間的視線檢查。`origin` 指觀察的起點。對落點技能，起點取事件已解析、套用施法距離限制後的座標。移動施法者不得拖著固定落點走。`LastSeen` 只記錄曾經看過的內容，不會產生視野，也不負責呼叫地形判定。

## 3. 資料結構與判定順序

### 3.1 定義只寫一份

```text
EffectDefinition
├─ key / from / triggers[] / conditions[]
├─ target                         沿用 Ground、HitTarget、EnemyHero 等
├─ timing / duration_ms / stacking
└─ basic_effects[]
   └─ Vision
      ├─ radius                    既有，地面區域使用
      ├─ lifetime                  既有，增加 SourceDash、SourceMark 兩種候選值
      ├─ detection                 新增，Standard（預設）或 TrueSight
      └─ occlusion                 新增，RadiusOnly（區域預設）或 LineOfSight
```

| 問題 | 誰回答 | 規則 |
|---|---|---|
| 看哪裡、看誰 | `target` | `Ground` 決定區域中心，`HitTarget` 綁定這次命中者。不得在 Vision 再宣告一份 Area／Unit |
| 能看穿隱形嗎 | `detection` | `Standard` 不能單獨揭露仍在隱形的敵人。`TrueSight` 可以滿足隱形偵測需求，仍須通過該來源的其他條件 |
| 牆或草叢會擋嗎 | `occlusion` | 只適用於區域。`RadiusOnly` 只查距離。`LineOfSight` 先查距離，再查起點到目標的有向視線 |
| 何時開始 | `triggers[]` 與 `from` | 例如 `OnRelease`、`OnProjectileHit`。`from` 只指事件生產者 |
| 何時結束 | `timing` 或 `lifetime` | 固定時間沿用 Duration。綁定來源時用 Once 建立關係，由來源終止。不可同時提供兩份到期時間 |

單體揭露綁定已命中的單位，不檢查地面半徑，也不自動點亮周圍。一般單體揭露可以讓隊伍看到牆後或草內的普通敵人。真視只改變對隱形的偵測能力，不會讓不可指定的目標變得可指定。

**預設值只套用到明確的 Vision。** 現有 `Control.Reveal` 的來源需逐招分類，不能一律改成 Standard 或一律升為 TrueSight。既有裝備如控制守衛的 `PlaceWard + Vision` 仍交由放置守衛的流程處理，不能因為新增區域預設值就讓守衛穿牆。既有 `SourceArea` 和 `Impact` 期限保留。

### 3.2 查詢和儲存

1. 保留現行隊伍、存活、不可指定、特殊可見單位等入口規則。若日後需要可見卻不可指定的狀態，另案拆分。此次不擴大可指定範圍。
2. 按查詢隊伍逐一取有效來源。單體核對目標的 Slot、Generation、生命輪次與來源實例。區域核對所屬隊伍、起點、期限與距離。只對選用 `LineOfSight` 的區域加做地形檢查。
3. 同一個來源必須同時滿足覆蓋、遮擋和偵測條件。任一來源合格即可返回可見。不能把 A 的一般視野和 B 在牆後的真視拼成一次成功揭露。
4. 普通視野來源被隱形擋下時，繼續檢查其他來源。保留控制守衛、防禦塔各自的專屬偵測規則。未指定的新來源不得繞過隱形檢查。
5. `visible` 僅查詢。指令、戰鬥、事件、觀測與記憶共用同一結果。失去視野後，不能用 LastSeen 硬指定，也不能繼續更新隱藏敵人的即時位置或裝備。

**來源要能分開撤銷。** 區域沿用 `Zone`，攜帶解析後的兩個模式。可提早消耗的衝刺或印記直接查宿主，固定期限的一般揭露與真視按隊伍分開計時。若同類來源也可獨立撤銷，按來源實例保存，不能只存一個最大截止時間。任何快取都必須能回到仍存活的來源。

例如 T0 一般揭露到 T90，T10 加上一份到 T40 的真視，T25 印記提前消耗。T25 起隱形敵人消失，普通敵人仍可見至 T90。不能讓真視延續到 T90，也不能提前清掉普通揭露。

沿用 `World.vision` 的候選搜尋，先做廉價篩選，再視需要走射線。維持現有 Tick 排程與區域集合，第一版不新增視野遮罩快取。若日後量測發現瓶頸，再評估區域索引或快取失效策略。

## 4. 四招 BEFORE / AFTER

BEFORE 取自[候選技能原稿](../content/reserve/abilities.json)及目前的執行路徑。AFTER 是提議的視野規則片段。未列出的傷害、控制與位移維持原規則。缺原稿或數值的地方保留缺口。

### 4.1 阿姆姆 Q｜單體普通揭露

**BEFORE**　原稿將揭露寫在 Control。執行端在 `follow_contact` 記下追蹤目標，[dash_reveals](../sim-core/src/mobility.rs) 查本次衝刺及目標生命。現行 `visible` 在隱形檢查前直接採用該結果。

```json
{
  "key": "reveal",
  "from": "bandage",
  "triggers": ["OnProjectileHit"],
  "target": "HitTarget",
  "timing": "Once",
  "basic_effects": [
    {"Control": {"kind": "RevealDuringDash"}}
  ]
}
```

**AFTER**　[Wiki 視野分類](https://wiki.leagueoflegends.com/en-us/Sight)將此招列為一般單體視野。[阿姆姆技能頁](https://wiki.leagueoflegends.com/en-us/Amumu)將揭露期間綁在追蹤位移。建議沿用命中事件，僅更換操作。

```json
{
  "key": "reveal",
  "from": "bandage",
  "triggers": ["OnProjectileHit"],
  "target": "HitTarget",
  "timing": "Once",
  "basic_effects": [
    {"Vision": {"detection": "Standard", "lifetime": "SourceDash"}}
  ]
}
```

```text
BEFORE   OnProjectileHit → Control.RevealDuringDash → dash_reveals → 直接可見

AFTER    bandage → OnProjectileHit
                    ├─ dash_to_target → MovementSystem → 本次衝刺
                    └─ reveal → Vision(Standard) ──────┘
                                      ↓
                           Sight 查本次衝刺的有效目標
```

- `from` 維持 `bandage`。建置時由同一事件找出唯一的追蹤衝刺 `dash_to_target` 並綁定其規則索引。兩條規則的 JSON 先後順序不影響結果。若有多個可能的衝刺，拒絕有歧義的設定。
- 執行時只認同一 World、施法者、生命輪次、施法序號、來源規則和命中者。衝刺成功建立才開始揭露，不因命中就單獨寫入一份計時器。飛行物被攔截、衝刺未啟動或提前中斷，都不應留下揭露。
- 目前[驗證器](../sim-core/src/spell_contracts.rs)明確要求 `Control.RevealDuringDash`。遷移時同步調整規則驗證與執行綁定，確保同一事件不走兩次。

### 4.2 李星 Q1｜單體真視

**BEFORE**　[基礎數值表](../content/champions.json)含 `leesin`，但[正式技能表](../content/abilities.json)和候選技能表都沒有李星技能。沒有舊 JSON 可以逐欄搬移，本節僅作真視案例。

**AFTER**　[Wiki 真視清單](https://wiki.leagueoflegends.com/en-us/Fog_of_War)及 [Riot 11.24 公告](https://www.leagueoflegends.com/en-au/news/game-updates/patch-11-24-notes/)均指出 Q1 具備真視。[李星技能頁](https://wiki.leagueoflegends.com/en-us/Lee_Sin)說明命中會留下最長 3 秒的印記，Q2 抵達才消耗。以下只列印記成功建立後所需的視野欄位，不虛構技能 key、彈體來源或完整設定。

```json
{
  "target": "HitTarget",
  "timing": "Once",
  "basic_effects": [
    {"Vision": {"detection": "TrueSight", "lifetime": "SourceMark"}}
  ]
}
```

```text
BEFORE   僅有基礎數值，無可執行的 Q

AFTER    Q1 命中 → EffectSystem 成功建立該次印記
                    └─ Vision(TrueSight) → Sight 查印記是否有效
                                            ├─ 目標隱形 → 仍可見
                                            └─ 印記被消耗、移除或到期 → 撤銷這份真視
```

3 秒由印記擁有，Vision 不重填 `duration_ms`。只有命中者受影響，不揭露旁邊單位。若 Q2 已出手但還沒抵達，以實際印記狀態為準。第一階段先測共用印記生命週期，等收到完整原稿再做李星整招驗收。

### 4.3 納瑟斯 E｜區域普通視野，只看距離

**BEFORE**　[原稿](../content/reserve/abilities.json)及[玩家實測](P3_FIELD_OBSERVATIONS.md)將視野和傷害分開。[Wiki](https://wiki.leagueoflegends.com/en-us/Nasus)列出 2.5 秒視野與 0.264 秒延遲。專案視野半徑 200，傷害半徑 400。

```json
{
  "key": "vision",
  "triggers": ["OnRelease"],
  "target": "Ground",
  "timing": "Duration",
  "duration_ms": 2500,
  "stacking": {"scope": "SourceTarget", "max": 1, "on_reapply": "Refresh"},
  "basic_effects": [
    {"Vision": {"radius": 200}}
  ]
}
```

**AFTER**　原稿一字不改。下方是編譯後的等價語義展開，僅供審閱，不要求把預設值寫回 JSON。

```json
{
  "Vision": {
    "radius": 200,
    "detection": "Standard",
    "occlusion": "RadiusOnly"
  }
}
```

```text
BEFORE   OnRelease → Zone → 距離檢查

AFTER    T8 OnRelease ┬─ Vision(200) → Sight → T84 失效
                      └─ CreateArea(400) → T16 首擊 → T168 末跳
```

保留 [P3.2 草叢案例](../sim-core/src/spells_test/p3_e.rs)。無其他視野時，普通敵人距圓心 150 可見，距 300 不可見但仍吃到降防與六次傷害。距 200 的判定量到單位中心，傷害碰撞沿用既有規則。加測落點與目標分處草叢兩側且相距小於 200，防止把酒桶 R 的假設誤套到這招。

### 4.4 古拉格斯 R｜落點提供視野，遮擋規則待驗

**BEFORE**　原稿以 `QueryArea` 的 500 ms 延遲表達飛行，視野接在 `OnImpact`。現有欄位缺少視野半徑，擊退速度也未提供。[驗證矩陣](V3_SUPPORT.md)仍將完整技能標成缺資料。以下描述的是原稿宣告。

```json
{
  "key": "vision",
  "from": "cask_travel",
  "triggers": ["OnImpact"],
  "target": "Ground",
  "timing": "Duration",
  "duration_ms": 1000,
  "stacking": {"scope": "SourceTarget", "max": 1, "on_reapply": "Refresh"},
  "basic_effects": [
    {"Vision": {}}
  ]
}
```

**AFTER 候選方案**　[玩家觀察](P3_FIELD_OBSERVATIONS.md)是提示圈出現時已有視野，落點在草外時看不到近處草內敵人。[Wiki 技能資料](https://wiki.leagueoflegends.com/en-us/Template%3AData_Gragas/Explosive_Cask)描述飛行 0.5 秒、視野 1 秒。尚無法從描述推定提示圈開始時刻，或確定 1 秒從哪裡起算。

```json
{
  "target": "Ground",
  "basic_effects": [
    {"Vision": {"radius": null, "detection": "Standard", "occlusion": "LineOfSight"}}
  ]
}
```

這段是**不可發行的候選片段**。`null` 表示未提供。傷害半徑 400 不可直接當成視野半徑。若確認是獨立的 `OnCast` 或 `OnRelease` 視野，就移除原本的 `from: cask_travel`，讓視野和爆炸各自擁有正確的事件來源。

```text
BEFORE   OnRelease → cask_travel → OnImpact ┬─ 傷害／擊退
                                            └─ Vision（缺半徑）

AFTER    提示圈事件待核 ─→ Vision → 落點到目標的距離
                                     └─ 需要時呼叫 Rift::sight(落點, 目標)
         OnRelease → cask_travel → OnImpact → 傷害／擊退
```

| 待驗項目 | 要區分的結果 |
|---|---|
| 起點 | 從按鍵算 T0，原稿前搖 250 ms，T8 釋放，T24 爆炸。分別比較起手、釋放與抵達前最後一幀。畫面預覽不應在送單前產生視野 |
| 期限 | 若 1 秒從起手、釋放或爆炸算，對應的失效 Tick 分別為 T31、T39、T55。這是互斥假設，不能把三段視野全加進去 |
| 草叢 | 固定敵人，維持相同近距離，依次把落點放在同片草、草外、另一片草。另測同片長草遠端，排除距離因素 |
| 牆壁 | 同一距離分別測空地、實牆及透明地形。現有 `Rift::sight` 同時檢查牆和草叢。若實測只擋草叢，先保留未決，另審是否需要更細的規則 |

不得由目測推定整片草無條件可見。建立落點視野不需要生成守衛實體，不應產生守衛的碰撞、血量、可攻擊性或獎勵。

## 5. 編譯、遷移與相容性

### 編譯時拒絕的情況

| 情況 | 建議結果 |
|---|---|
| `Ground` 缺半徑 | [missing_input](../sim-core/src/bindings.rs) 保留缺值診斷。草案可檢視，完整技能在扣魔、進冷卻及產生物件前拒絕 |
| 半徑為零、負值或非有限數字 | 驗證失敗，指出技能、規則 key、操作索引及 `Vision.radius` |
| 單體揭露無半徑 | 合法。改掉目前所有 `Vision` 都要求半徑的檢查。單體若帶半徑或遮擋選項則拒絕，避免無人讀取的欄位 |
| `HitTarget` 事件沒有目標，來源缺失、重複或跨技能 | 建置時拒絕。`SourceDash` 和 `SourceMark` 都必須在同一技能、同一事件路徑找到唯一相容來源 |
| 同時綁定來源期限與獨立倒數 | 拒絕。保留單一結束依據 |
| 移轉期間同一條揭露同時有舊 Control 與新 Vision | 拒絕重複綁定。不同來源的獨立揭露可同時有效 |

**驗證順序很重要。** 先由 `target` 判斷單體或區域，再套用預設值，最後驗證事件與期限。若一開始就把所有缺值填成 `RadiusOnly`，就無法辨識單體作者有沒有誤填遮擋欄位。沿用 [EventIndex](../sim-core/src/graph.rs) 的規則索引，遊戲執行時不比對英雄名稱或字串 key。

### 建議的實作次序

| 步驟 | 內容 | 通過條件 |
|---|---|---|
| 1　固定現況 | 先寫既有行為測試，將 `visible` 和相關查詢移到 `sight.rs` | 正式名錄、兩隊觀測、命令合法性和回放結果完全一致 |
| 2　補偵測層級 | 先測普通揭露誤穿隱形，再加入 Standard／TrueSight 判定。用受控的隱形狀態測試，不新增假英雄 | 相同目標、相同位置、相同時間，只替換偵測類型即可得到預期差異 |
| 3　補區域遮擋 | 讓區域來源能選擇 RadiusOnly／LineOfSight，保留普通守衛原有路徑 | 同一組草叢與牆壁座標在兩種模式得到不同且可解釋的結果。納瑟斯 E 的傷害時序不變 |
| 4　遷移既有揭露 | 阿姆姆 Q 先做。盤點正式技能、道具和 Rust 直接寫入 `revealed_until` 的路徑，逐一驗證後切換 | 阿姆姆 Q 原有正式單欄契約維持通過。未分類者保留明確的舊路徑和待辦紀錄 |
| 5　待資料補齊 | 李星等待完整來源。古拉格斯 R 等待半徑、時序與遮擋證據 | 不用臨時值拉高驗證通過數。視野設計可獨立驗證，不因此宣稱整位英雄完成 |

本輪不改 [P3.3 的納瑟斯整套驗收](EFFECT_SYSTEM_REFACTOR_PROPOSAL_P3.md)範圍。沒有證據顯示需要把李星或酒桶 R 的整招驗收列為納瑟斯的前置條件。

### 格式與版本

以[版本管理提案](VERSIONING_COMPATIBILITY_PROPOSAL.md)為準。此文件不分配新版本號。

- **LDB**　P3.2b 的新建置使用 LDB16。若 `Vision` 枚舉載荷增加序列化欄位，重審並提升規則表格式，重建原生與 WASM 資料表。不要把新版資料混入現有遊戲包。
- **Snapshot**　目前為 LS12。若新增需保存的偵測層級、區域遮擋或揭露來源資料，需更新快照格式或提供相容讀取器。只由宿主推導的資料應可重建。讀檔後立即比較兩隊視野。
- **Replay**　等價搬移先做同 R 回放驗證。若正式英雄的可見性、合法目標、事件或指令結果改變，依規則升 R，正式發行再分配 B。不得為沿用舊回放而忽略實際語義差異。
- **LSB 與 A**　預設沿用 `observe`、`visible` 與現有公開欄位。不額外輸出隱形狀態、未見單位 ID、視野來源或隱藏施法者。若後續需修改傳輸布局或玩家 API，另案審查。

## 6. 測試清單

測試時固定同一 World 的座標、Tick 與目標，排除友軍、守衛、攻擊暴露和其他視野來源。同步核對 `visible`、`observe`、可指定指令、事件與 LastSeen。前端地板亮度只作參考。

| ID | 場景 | 必須觀察到 |
|---|---|---|
| S01 | 阿姆姆 Q 命中草內或牆後的普通野怪 | 衝刺中僅命中者由此來源可見，旁邊另一隻隱藏怪物不隨之揭露 |
| S02 | 飛行物遭攔截、命中時不能位移、位移提前結束 | 沒有衝刺就不產生該次揭露。終止後立即撤銷，無額外一 Tick 殘留 |
| S03 | 一般與真視分別作用於同一隱形目標 | Standard 無法看見，TrueSight 可見。無其他限制時，只有後者能指定目標 |
| S04 | 印記提前消耗與自然到期 | 兩條路徑都只移除該次真視，印記消失後不等滿 3 秒 |
| S05 | 普通揭露比真視更久，另有第二個真視來源 | 一份真視消失時保留另一份。最後一份真視消失時重新判斷隱形，不清除普通來源 |
| S06 | 兩隊、同英雄多席、同 Tick 多次命中 | 只揭露給有權的隊伍，交換事件輸入順序後結果一致。相同 key 不得串到別人的施法 |
| S07 | 目標死亡、原槽位重用、英雄重生 | 舊 Generation 或舊生命的揭露不得移到新目標，舊印記與衝刺引用失效 |
| S08 | 納瑟斯 E 的 150、200、201、300、550 距離 | 普通目標的視野邊界含 200，201 起看不到。300 可受傷，550 不受傷。T84 視野失效不截斷後續跳傷 |
| S09 | 固定落點，交換草內外和牆的兩端 | LineOfSight 依起點方向判斷。RadiusOnly 不調用地形檢查。超出半徑即使在同一片草也不可見 |
| S10 | 真視在牆後，一般視野在目標旁 | 若真視來源要求視線且被擋，不能借用另一來源的普通視線看穿隱形 |
| S11 | 始終不可見但被範圍技命中 | 照常結算，不能用不可見單位的 ID 指定普攻。觀測與事件不得洩漏該單位的即時資料 |
| S12 | 讀檔、回放與效能 | 分別在衝刺中、印記消耗前、區域到期前還原，核對每 Tick 結果。量測同一場景的查詢次數、射線次數與耗時 |

S04 可先測共用的宿主期限，李星完整技能另驗。S09 與 S10 驗證規則組合，酒桶 R 的實際模式仍待資料確認。正式實作要先讓負例在舊版重現，再更新 [V3 支援矩陣](V3_SUPPORT.md)。本文件不構成已通過的測試證據。
