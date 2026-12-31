# 遊戲數值與技能設定

[本機數值查閱](../引擎數值.html) 可依英雄和技能階級查看目前資料包，包含艾希 W 的扇形角度圖。調整後重新建置才會影響後續新局。

## 編輯來源

| 檔案 | 使用方式 | 單位與查核點 |
| --- | --- | --- |
| [champions.json](champions.json) | 以 `key` 識別的英雄基礎數值，筆數獨立於對局席位數 | HP、魔力、防禦、普攻傷害、每 5 秒回復。ms 是每秒地圖移動距離，base_as 是每秒攻擊次數，windup 是攻擊週期的比例 |
| [abilities.json](abilities.json) | 各英雄依被動、Q、W、E、R 儲存。同層的 `effects[]` 描述事件、動作與作用對象 | cost 為魔力，cd 和 cast 為秒，width 是全寬，radius 是半徑，angle 為度，速度為每秒地圖單位。ad、bonus_ad、ap 分別乘總物攻、額外物攻、魔攻 |
| [items.json](items.json) | 道具 ID、價格、售價、直接材料、互斥群組、數值 | 金錢保留小數。遞迴折抵較低階材料。屬性百分比 0.1 代表 10% |
| [general.json](general.json) | 升級、回城、被動收益、擊殺、復活與泉水 | `passive_from_ms`、`passive_every_ms`、`recall_ms`、`kill_window_ms` 用毫秒。`death` 與 `homeguard` 內的時間用秒 |
| [lane.json](lane.json) | 兵種、排程、升級和建物基準，塔皮、推線、結晶、溫泉雷射 | 小兵 HP、物攻為首次出兵值。塔擊比例使用減傷前最大生命值。建物依外、內、兵營塔、兵營、主堡塔、主堡排列 |
| [jungle.json](jungle.json) | 22 種野怪或形態，各 18 級資料，重生、牽引、守衛和召喚師技能 | 初生和重生為秒。按出生時計算全場平均等級並套用最低級別。provisional 另記估算欄位 |
| [objectives.json](objectives.json) | 大型資源、召喚物、紅藍增益與龍魂 | 數值依效果名稱使用。基礎傷害或治療量後接額外物攻、魔攻、額外生命值三個係數 |
| [geometry.json](geometry.json) | 由 [geometry.py](geometry.py) 從 [本機布局](../client/assets/maps/rift-layout.json) 和 [營地表](../client/assets/maps/rift-camps.json) 重建 | X 向右，Y 向下，地圖中心為 0。地形高度另讀原導航資料。座標和模型來源與平衡資料分離 |
| [coverage.json](coverage.json) | 技能實作範圍和已知差異 | 供查閱各技能的簡化項目，技能數值請改 abilities.json |

原始數值採用英文 [LoL Wiki](https://wiki.leagueoflegends.com/en-us/Ashe) 的 PC 召喚峽谷資料。來源欄位保留 URL、頁面 ID、修訂、擷取日、模式與區段。建置產生的 `play/version.json` 彙整頁面修訂與每份 JSON 的 SHA-256。跨頁修訂並非 Riot 單一伺服器版本。模型、地形的版本號只代表素材。

## 英雄資料庫與陣容

| 內容 | 來源 | 數量與用途 |
| --- | --- | --- |
| 英雄數值資料 | [champions.json](champions.json) | 可變長度，包含尚未完成技能的英雄。Rust 可用 `shared_rules().champion_by_key(key)` 查閱。 |
| 可玩英雄 | [roster.rs](../sim-core/src/roster.rs) 的 `Champion::ALL`、[schema.json](../protocol/schema.json) 的 `champions`、[abilities.json](abilities.json) | 每個登錄 ID 需要一列數值和完整的 P、Q、W、E、R。英雄和技能依 `key` 配對，可以使用不同順序。 |
| 預設陣容 | [roster.rs](../sim-core/src/roster.rs) 的 `DEFAULT_ROSTER` | 十個英雄選擇，藍紅各五席。`paired` 只會互換同分路的預設席位。 |
| 單局陣容 | `Config.roster` | 固定 `[Champion; SEATS]`。可用同一英雄填多個席位。陣容位置決定隊伍，英雄 ID 決定數值與技能。 |

### 英文 LoL Wiki 基礎數值快照

2026-12-22 以 [PC 英雄清單](https://wiki.leagueoflegends.com/en-us/List_of_champions) 核對 173 位已推出的英雄。資料取自 [ChampionData 全域數值，修訂 4100521](https://wiki.leagueoflegends.com/en-us/Module%3AChampionData/data?oldid=4100521)，不套用 ARAM 等模式覆寫。逐欄核對[基礎數值表](https://wiki.leagueoflegends.com/en-us/List_of_champions/Base_statistics)、[攻速表](https://wiki.leagueoflegends.com/en-us/List_of_champions/Attack_speed)與[普攻表](https://wiki.leagueoflegends.com/en-us/List_of_champions/Basic_attacks)。原有十筆數值核對相同，保留原紀錄及來源修訂。新增 163 筆各自保存英雄頁的 `page_id`、`revision` 和擷取日。英雄頁引用共用資料模組，所以追溯這次匯入時也要看上述模組修訂。

- `key` 取 Wiki 的 `apiname` 轉小寫。例如悟空為 `monkeyking`，努努與威朗普為 `nunu`，睿娜妲為 `renata`。同一英雄只列一次。[克雷德](https://wiki.leagueoflegends.com/en-us/Kled)取騎乘狀態，成長生命為 `84 + 1000 / 17`。[吶兒](https://wiki.leagueoflegends.com/en-us/Gnar)取一般型態，`range_up` 保留射程成長。沒有加入變身邏輯。
- Wiki 的 MP 欄代表副資源。145 位使用魔力，按 `mana`、`mana_up`、`mp5`、`mp5_up` 讀取。23 位有其他資源，以上四欄填 0，另以 `other_resource` 保留 `kind`、`base`、`growth`、`regen5`、`regen5_up`。另 5 位沒有副資源。非魔力資源僅保存數值。
- `as_up` 由百分比除以 100。`as_ratio` 與 `windup_mod` 依資訊框保留三位小數，未調整的[前搖倍率](https://wiki.leagueoflegends.com/en-us/Attack_speed)為 1。`windup` 依 [Wiki 計算規則](https://wiki.leagueoflegends.com/en-us/Module%3AChampionData/getter?oldid=4042309)優先使用 `attack_cast_time / attack_total_time`，否則使用 `0.3 + attack_delay_offset`，沒有偏移時取 0.3。比例保留五位小數。遊戲判定半徑預設 65，選取及尋路半徑依資訊框取整。
- `missile` 保留 Wiki 提供的彈速。明列無投射物及無彈速的近戰普攻為 0。遠程普攻表未列單一值的 `aphelios`、`jayce`、`jinx` 以 `null` 表示未提供，沒有代入某一武器的速度。可玩名錄內的英雄須有確定值。

### 先收錄數值

把完整的 `ChampionDef` 資料列加入 [champions.json](champions.json)，使用唯一、小寫英數或底線組成的 `key`，並附上現有格式要求的來源。執行 `.\run.ps1 release` 後，這筆資料會進入共用的 LDB17 規則包。尚未登錄的資料列不要求技能或模型，也不會出現在可選陣容和瀏覽器的可玩英雄表。新增數值仍會改變規則雜湊，舊回放須使用原本的規則版本。

### 開放上場

1. 在 `champions!` 和協定 `champions` 的末尾加入同一英雄。既有順序固定，原生通訊以一個位元組表示可玩 ID。協定名稱去除底線後須與 Rust 名稱相同，轉小寫後須與數值表的 `key` 相同。例如 `Master_Yi`、`MasterYi`、`masteryi`。
2. 補上技能組、被動與必要的 Rust 行為和驗證，再補齊該英雄的選取高度、模型、顯示設定、圖示、技能文字及覆蓋說明。建置會核對可玩名錄和技能表、拒絕重複或缺少的綁定。
3. 在 [分路清單](../client/roster.js) 和 [控制器策略表](../rule_based_ai/champions/index.js) 登記英雄。每路至少保留兩位，確保雙方選角不重複。重建原生版與 WebAssembly。只有調整預設十人時才修改 `DEFAULT_ROSTER`。Host 的自訂十人名單仍可使用任何已登錄英雄。

## 效果定義

[技能圖與執行順序](../docs/EFFECT_SYSTEM_V3.md) · [候選技能](reserve/abilities.json) · [待核欄位](reserve/manifest.json)

LDB17 將 [SpellDefinition、ItemDefinition](../sim-core/src/catalog.rs) 與 [EffectDefinition、BasicEffect](../sim-core/src/definitions.rs) 編入同一份資料包。可在 [abilities.json](abilities.json) 搜尋 `Tormented Shadow`、`Light Binding`、`Hemorrhage`，或在 [items.json](items.json) 搜尋 `2003`、`3071`、`6653`。編輯後執行 `.\run.ps1 release`，舊快照與舊規則回放不沿用。

| 參數 | 意義 |
|---|---|
| `effects[]` | 每條規則有本技能內唯一的 `key`、事件、`target`、`timing` 與 `basic_effects`。相同鍵可出現在其他技能。 |
| `triggers[]` | 必填非空陣列。一個事件也使用陣列，任一事件符合即可。同一接觸符合多個標籤時，每條規則只執行一次。 |
| `from` | 動作產生的事件填入同一技能內的生產者鍵，施法入口省略此欄。例如 `OnProjectileArrival` 由發射規則產生。 |
| `target.ref` | 操作已建立的實例，例如 `OnRecast` 觸發 `EndArea` 時指定 `{"ref":"field"}`。 |
| `recast` | 計次窗口包含 `window_ms`、`period_ms`、`initial_recasts`、`max_recasts`。重施效果綁定 `OnRecast`。 |
| `conditions[]` | 所列條件必須全符合。現有命中後條件包含 `Hero`、`Minion`、`Monster` 與 `HealthLost`。未列條件仍受目標、免疫和格擋規則約束。 |
| `ammo` | 選用。`max` 為可持有次數，`recharge` 依等級指定每次恢復的秒數。`static_cd` 讓兩次施放之間的最短間隔固定，充能另計。不要與既有的專用充能欄位混用。 |
| `SendProjectile` | `trajectory` 選擇 `Linear` 或 `Homing`。一般速度沿用 `stats.speed`，地點彈與多目標追蹤彈可直接讀取 `SendProjectile.speed`。指定落點的 `Ground` 也可改用固定 `travel_ms`，二者互斥。 |
| `CreateArea` | 半徑是世界單位。`duration_ms` 為存活時間，週期區域另指定 `interval_ms` 與 `first_pulse_ms`。`OldestPerCaster` 在交集只允許同一施法者同技能最早的有效區域命中。 |
| `QueryArea` | 單次查詢可在 `OnRelease` 後等 `delay_ms`，或於 `OnCast` 設 `delay_from` 為 `CastStart`。`can_move_during_cast` 只開放走路及停止，不改變完成時間。 |
| `Once` | 每次符合條件的事件執行一次。地面週期傷害由 `OnAreaPulse` 驅動，不加第二份間隔。 |
| `Duration` | 使用 `duration_ms` 或逐階控制時間 `duration_by_rank_ms`。狀態消失後移除對應的修正。 |
| `Periodic` | 單位效果用毫秒記錄首跳、間隔和持續時間。每跳取原始數值，治療仍經過重傷及生命上限。 |
| `stacking` | `scope` 決定共用目標、區分施加者或獨立生效。`max` 是層數上限，`on_reapply` 決定刷新、加層或延長。 |
| `basic_effects[]` | 每一項使用單一有型別的名稱，例如 `Damage`、`Control`、`Heal`、`ModifyStat`、`ApplyMaxStacks`。名稱對應 Rust enum，減少不適用的欄位。 |

新公式以 `by_rank` 或 `by_level` 提供基礎值，係數 `ad`、`bonus_ad`、`ap` 分別乘總物攻、額外物攻及魔攻。魔甘娜 W 使用釋放時的魔攻，每跳重新讀取目標生命缺口。達瑞斯流血在施加或刷新時計算快照，血怒和滿層套用共用血怒的持續時間。`effect_ref` 必須解析到同一來源內的流血定義。

[英雄技能表](abilities.json) 的 50 個欄位共 134 份效果（含 24 個世界動作）。[裝備表](items.json) 的 35 件特殊裝備有 56 份效果。[野區設定](jungle.json) 的 `companion_effects` 另有 4 份打野夥伴共用規則。其餘 41 件維持一般屬性或常駐修正。參閱[裝備效果與測試](../docs/ITEM_EFFECTS.md)和[技能效果遷移報告](../docs/EFFECT_MIGRATION.md)。

### 修改裝備

用 `id` 找到裝備，依 `triggers` 和 `target` 找到作用階段，例如黑切的 `OnPhysicalDamage` 對 `EnemyHero` 疊降防，對 `Owner` 提供加速。`key` 在該裝備內唯一。`cooldown_ms` 是冷卻，`radius` 是範圍半徑，`duration_ms` 是狀態期限。各段的計算係數、傷害種類和額外條件由 `basic_effects` 提供。不同效果可以交換排列，單一效果中的操作組合與順序須符合 [Rust 檢查](../sim-core/src/item_contracts.rs)。

調整裝備屬性仍編輯 `stats`。特殊數值僅保留在效果定義中，例如 `kraken_low`、`kraken_high`、`overheal_low`、`overheal_high`、`hp5` 及兩件增傷裝的 `power`。重複放回 `stats` 會使資料包驗證失敗。

### 修改一個技能

1. 依英雄 `key` 和技能欄位定位。P、Q、W、E、R 對應陣列索引 0 至 4。`stats` 保存射程、速度、角度、特殊段數等參數。`cast`、`cd` 和 `stats` 內的時間為秒。帶 `_ms` 的欄位為毫秒。
2. 在 `effects` 找到觸發時機和作用對象，接著選擇 `basic_effects` 的操作。例如 `Volley` 使用 `OnProjectileHit`，編輯 `Damage.amount.by_rank` 調整各級基礎值，`bonus_ad` 為額外物攻係數。傷害類型只讀取 `Damage.damage_type`，不要再填 `program.school`。同名觸發事件可以有不同操作，`key` 在同一技能內唯一。
3. [驗證程式](../sim-core/src/spell_contracts.rs)會在建置和讀取資料包時檢查。`valid_route` 對應目標與傳遞，`valid_parameters` 檢查幾何和時序，`formula_inputs` 限定各處理器能讀取的數值。新增傳遞機制或效果類型時，須同步加入 Rust 實作、驗證與測試。
4. 一般直線彈可同時有傷害、定身與暈眩。魔甘娜 W 的頻率僅取自 `CreateArea`，每跳觸發一次 `OnAreaPulse`。附身週期效果如流血則由 `Periodic` 計時，兩者各自只有一個計時來源。

## 滑鼠點選範圍

戰鬥距離與技能碰撞使用 `radius`，單位碰撞與尋路使用 `path_radius`。Chrome 另讀選取半徑及高度，單位都是地圖距離。相關概念見 [LoL Wiki 的單位數值說明](https://wiki.leagueoflegends.com/en-us/Champion_statistics)。

| 物件 | 選取半徑 | 選取高度 |
| --- | ---: | ---: |
| [近戰兵](https://raw.communitydragon.org/16.24/game/data/characters/sru_orderminionmelee/sru_orderminionmelee.bin.json) | 115 | 藍 75、[紅 68](https://raw.communitydragon.org/16.24/game/data/characters/sru_chaosminionmelee/sru_chaosminionmelee.bin.json) |
| [遠程兵](https://raw.communitydragon.org/16.24/game/data/characters/sru_orderminionranged/sru_orderminionranged.bin.json) | 115 | 75 |
| [砲車](https://raw.communitydragon.org/16.24/game/data/characters/sru_orderminionsiege/sru_orderminionsiege.bin.json) | 140 | 95 |
| [超級兵](https://raw.communitydragon.org/16.24/game/data/characters/sru_orderminionsuper/sru_orderminionsuper.bin.json) | 145 | 110 |
| [防禦塔](https://raw.communitydragon.org/16.24/game/data/characters/turret/turret.bin.json) | 130 | 200 |
| [達瑞斯](https://raw.communitydragon.org/16.24/game/data/characters/darius/darius.bin.json) | 120 | 155 |

[selection.json](selection.json) 的 `units` 和 `champion_heights` 取自 CommunityDragon 16.24.8469498 的角色資料。英雄按角色名稱讀取 [champions.json](champions.json) 的 `selection_radius`。打包時 selection.json 進入瀏覽器的 `play/data.js`，不影響 Rust 的時間、傷害、彈道、尋路、觀測格式或存檔。

[玩家端](../client/view.js) 以鏡頭射線與直立圓柱相交近似選取體積。圓柱底部跟著畫面上單位腳下的地形高度。多個合格目標重疊時，選螢幕上圓柱中心最靠近游標者。野怪、召喚物、守衛、兵營及主堡沿用原有螢幕橢圓。這些判定屬於本專案的實作。

## 指定技的目標

在 [abilities.json](abilities.json) 的技能根層設定 `target_type`，可選 `Passive`、`Self`、`Direction`、`Ground` 或 `Unit`。使用 `Unit` 時再設定 `target_filter.team` 和 `target_filter.kinds`。滑鼠點選先篩掉不合格的物件，再比較點擊位置。Rust 執行指令時會重新判定。

| 技能 | target_filter.team | target_filter.kinds |
| --- | --- | --- |
| 魔甘娜 E | Ally | Hero |
| 蓋倫 R、達瑞斯 R、菲艾 R | Enemy | Hero |
| 易大師 Q | Enemy | Hero、Minion、Monster、Summon |

`Ally` 包含自己。`Enemy` 表示非己方，只有清單包含 `Monster` 時才能指定中立野怪。`Any` 允許任一陣營。這三種指定技都需要非空的類型清單和正值的 `stats.range`，其他技能省略清單。

一般規則請使用分組。`Minion` 包含 Melee、Caster、Siege、Super，`Structure` 包含 Turret、Inhibitor、Nexus。要限縮到特定物件時可以直接寫子類。例如 `["Siege", "Structure"]` 只涵蓋砲車與所有建築。各項取聯集。

在 [catalog.rs](../sim-core/src/catalog.rs) 的 `unit_kinds!` 為每種物件指定一個分組。新增成員後，使用該分組的技能會自動納入它，單獨列舉子類的規則則維持原範圍。建置會核對 [通訊協定](../protocol/schema.json) 的類型順序，並匯出相同的分組給前端。LDB17 儲存展開後的子類清單，載入時轉成位元遮罩。

清單只管施法時點選的主要目標。投射物碰撞、範圍效果、彈跳及普攻各自保留原有判定。重建資料包後才會套用這份清單。

## 同一招能命中幾次

在 [abilities.json](abilities.json) 的 `effects[]` 選擇投射方式與命中限制。以下是艾希 W 的發射規則。

```json
{
  "key": "launch",
  "triggers": ["OnRelease"],
  "target": "Owner",
  "timing": "Once",
  "basic_effects": [
    {
      "SendProjectile": {
        "trajectory": "Linear",
        "mode": "Fan",
        "once_per_cast": true
      }
    }
  ]
}
```

技能命中單位用 `OnProjectileHit`。投射物飛抵落點用 `OnProjectileArrival`，例如拉克絲 E 建區與艾希 E 終點視野。英雄突進或瞬移完成用 `OnArrival`，例如阿璃 R 或 EZ E 在實際落點選人發射。重施透過 `OnRecast` 結束所屬施法建立的區域。

| 設定 | 影響 |
| --- | --- |
| `Fan` | 依 `count` 和 `angle` 發射扇形彈道，每支在第一個合格目標處停止。`width` 是單支全寬，`origin` 和 `origin_width` 決定起始位置 |
| `Direct` | 每枚沿途命中的投射物對同一目標只接觸一次。`contacts` 限制這枚投射物能碰到幾個不同目標 |
| `Return` | 去程、回程各有一次命中機會。返程時清空這一段的目標紀錄 |
| `once_per_cast` | 可加在上述三種傷害投射物上，同一次施法對每個目標只結算一次。單顆彈的沿途順序由碰撞判定處理，同 Tick 的多顆彈依穩定仲裁順序取得命中資格。即使第一次被格擋，後續碰撞也不會再次扣盾、扣血或觸發控制 |

同一發扇形攻擊可命中多個不同目標。即使前排已受過傷，後續箭矢仍會被它擋下。移除 `once_per_cast` 後，各支箭獨立結算。持續傷害區域依 `CreateArea.interval_ms` 觸發，護盾依去回程套用，兩者都不使用此傷害限制。

命中紀錄隨 World 存檔。引擎以施法序號和目標的完整 `(slot, generation)` 區分命中，最後一枚投射物消失且該刻結算完成後即清除。詳見 [命中紀錄](../sim-core/src/hit_history.rs)、[投射物](../sim-core/src/spellbook.rs) 和 [傷害結算](../sim-core/src/settle.rs)。

## 多位持有者共用的疊層

[黑色切割者](https://wiki.leagueoflegends.com/en-us/Black_Cleaver) 的 Carve 設定在 [items.json](items.json) 的 3071。建置時會檢查`effects` 內的層數上限 `stacking.max`、持續毫秒 `duration_ms` 和每層降防比例 `basic_effects[0].ModifyStat.values[0]`。目前為 5 層、6 秒、每層 0.06。每次符合規則的命中都會刷新整份狀態，包括已滿層時。

兩名持有者各打一次同一名英雄，物防 100 會降為 88。第三名沒買黑切的隊友也享有降防，但他的攻擊無法增加層數或延長時間。非普攻物理傷害以引擎的一個 tick 模擬一次觸發窗口，按持有者和目標分別計數。這項限制只影響疊層，所有合法傷害仍會結算。

新增同類機制時，由 [觸發端](../sim-core/src/equipment.rs) 篩選命中並呼叫 [EffectSystem::stack_on_target](../sim-core/src/effects.rs)。共用鍵包含目標 EntityId、生命輪次和效果種類。需要分開疊的狀態使用不同種類。達瑞斯的流血仍按來源區分。

## 編輯與打包

1. 核對資料頁、公式提示和模式，更新對應欄位與 source。沒有明確值時，使用有說明的估算欄或暫不提供該機制。
2. 調整技能效果時先查看 `effects` 中的事件與動作。直線、去回、光束、區域、定時圓形、護盾、強化普攻及瞬移可沿用既有處理。被動、特殊狀態、位移和指定英雄特例可能需要新增 Rust 程式。
3. 在引擎倉庫根目錄執行 `.\run.ps1 release`。資料編譯器會拒絕不合法的 ID、修訂、配方、超出階級數量和多種必要效果欄位缺漏。它不會自動上網更改數值。

目前 `play/rules.ldb` 使用 LDB17。起始 4 bytes 為 `LDB\0`，後接版本號 17、tick_ms、payloadBytes 三個小端序 u32，再接 32 bytes 的內容 SHA-256。負載使用 [Rust 型別定義](../sim-core/src/catalog.rs) 經 bincode 1 的固定寬度小端序格式儲存。主機啟動時只反序列化一次並建立索引。英雄、技能和野怪用陣列，道具用有序索引。沒有把 Rust 指標或 struct padding 寫入檔案。較早的 [LDB1 艾希樣本](ashe.ldb) 仍有讀取驗證，正式 W 的數值來自 LDB17。

## 明確差異

- **蓋倫 Q** 啟動後的 `window` 為強化普攻待命秒數，`duration` 為移速加成秒數。強化攻擊在起手時記錄技能等級。參考所附 Web-LOL 的 `garen-attack-timing.ts` 估算攻擊週期，以 `attack_period` 減去 `attack_speed_reduction` 乘當前攻速，再乘 `windup_ratio` 得出前搖秒數。這組係數未經正式客戶端逐幀校準。普通攻擊的前搖仍由英雄基本資料決定。

- **首波兵仇恨** 依 [Minion 行為說明](https://wiki.leagueoflegends.com/en-us/Minion) 將穿越單位與選敵分開。穿越碰撞維持中路 18 秒、上下路 28 秒。資料沒有給出首波主動鎖定英雄的確切近距離門檻，首次接敵前採近戰兵射程加雙方半徑估算。已接受的求援可直接生效。各兵首次接敵後改用一般選敵規則。
- **地圖** 使用提供的基本地圖、導航和高度網格。資料夾沒有每一種元素峽谷的替換碰撞網格，故沒有依龍種增刪牆體、地形、傳送門或植物。戰爭迷霧的畫面邊緣為漸層，能否看見和指定單位由引擎另行判定。
- **計時與路徑** 每刻 33 ms。[時鐘](../sim-core/src/clock.rs) 在技能加速等修正後向上取整，週期事件從預定的毫秒時間換算，不累加已進位的刻數。每個週期效果每 Tick 最多觸發一次，資料表的週期不得短於 33 ms。一般普攻進入出手前最後 33 ms 後，移動不再取消該次出手。小兵、野怪仇恨、局部避讓、泉水加速邊界、部分投射物起點、碰撞與脫戰耐心是近似。暴擊採每百次不放回抽取，沒有聲稱使用官方未公開的演算法。
- **裝備與資源** 收錄 76 件裝備和材料，並非完整商店。存在被動、每次施法去重、治療／護盾、符文、任務、賞金和成長曲線的簡化。限時護盾分別追蹤餘額。拉克絲 W 回程只刷新同一發飛行物的未耗盡護盾。部分首領特殊攻擊、野區夥伴、預示者乘騎和龍魂連鎖細節沒有完整還原。
- **顯示** 使用提供的 37 個 GLB 和本機圖示。伊澤瑞爾、達瑞斯、菲艾、魔甘娜原檔為簡化骨架與圖示。找不到個別道具圖示時顯示縮寫。動作混合、技能特效、鏡頭外特效、命中回饋和音效選片屬本機顯示近似。沒有替換正式客戶端，也沒有連線到 Riot 服務。
- **控制** 內建電腦玩家和玩家 Adapter 都使用 2D 座標動作。預設每 4 Tick 推進一次，規則控制器依角色、分路和當前可見資訊決定行為。先前對局統計使用不同的控制器。

## 兵線與建築規則

- [地圖布局](../client/assets/maps/rift-layout.json) 的 `lanes[].spawns` 指定主堡旁的出兵石板。[匯入程式](geometry.py) 依藍、紅兩隊和上、中、下三路排列成 `minion_spawns[team][lane]`。出兵後先走向己方兵營旁的路點，藍方從 `paths[lane]` 的第一點開始，紅方從最後一點反向行進。根層 `spawns` 仍是英雄的泉水位置。

生成間隔、兵種成長與建築傷害係數集中在 [lane.json](lane.json)。[傷害結算](../sim-core/src/settle.rs) 收集同批求援，[小兵邏輯](../sim-core/src/lanes.rs) 分別處理選敵與回線，[建築邏輯](../sim-core/src/forts.rs) 處理防禦塔鎖定。詳見[小兵仇恨、追擊與回線](../docs/MINION_AGGRO.md)。

- [Minion，修訂 4094439](https://wiki.leagueoflegends.com/en-us/Minion) 於 14:00 和 30:00 改變兵線階段。判斷下一波間隔與當前波兵種組成分開。29:50 的波仍含三名遠程兵，下一波 30:10 才減為兩名。
- [Super minion，修訂 4068820](https://wiki.leagueoflegends.com/en-us/Super_minion) 使用頁面標為估算的每 5 秒回血曲線。前八個升級階段為 67.5，其後每階增加 0.775，依資料表至第 25 階為止。兵種升級欄位從首波第一階起算。
- [Turret，修訂 4080007](https://wiki.leagueoflegends.com/en-us/Turret)、[Inhibitor，修訂 4070357](https://wiki.leagueoflegends.com/en-us/Inhibitor) 和 [Nexus，修訂 4070358](https://wiki.leagueoflegends.com/en-us/Nexus) 的一般建築普攻先加總物理攻擊與 60% 魔法攻擊，傷害類型再依額外物攻和魔攻貢獻判定。相等時沿用物理傷害，這項平手選擇是引擎假設。
- [小兵目標優先順序與求援](https://wiki.leagueoflegends.com/en-us/Minion)使用出手中的攻擊、尚未恢復的攻擊以及當前的同陣營受擊者。攻擊間隔才重評，現有目標同順位時不切換。一般波正在攻擊敵塔時忽略求援。求援需要受擊友方英雄在 1,000 內且攻擊來源在索敵距離和視野內。技能的例外、第一波分散以及非攻擊中建物與召喚物順位仍屬近似。
