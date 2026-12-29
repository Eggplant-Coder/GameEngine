# V3 執行支援矩陣

由 [v3_support.py](../tools/v3_support.py) 產生。執行 `./run.ps1 support` 會重新驗證並輸出本機 [互動報告](../reports/v3-support.html) 和 [JSON](../reports/v3-support.json)。沒有產生報告時可直接閱讀下表。

## 判讀

- [Rust 探針](../sim-core/src/spells_test/v3_support.rs) 讀取目前的 Serde 列舉、正式規則包和原始候選包。技能逐條核對 EventIndex 及事件來源，裝備與打野夥伴另走 item_contracts。未使用的列舉只代表已宣告。
- 正式驗證直接呼叫 [SpellDefinition::valid](../sim-core/src/catalog.rs)，不刪除缺值操作。通過單欄驗證仍需英雄登錄、整套配置檢查與實戰驗收。正式名錄與選角不因報告而改變。
- 單局證據來自[人工對應表](../tools/v3_evidence.json)與當次通過的 Rust 測試。案例只支持所列路徑，不推論其他作用、其他參數或所有條件分支。未連結案例不代表功能一定不存在。公式、排程、結構與預期拒絕另列，不計正向單局。
- 「已發行」表示正式包的規則。「證據齊」要求已發行、內容指紋一致、每條規則均有正向單局對應、各操作均有關聯且無已記錄缺口。這是回歸證據門檻，不代表與外部遊戲完全一致。

| 群組 | 項目 | 規則 | 正式驗證 | 有單局正例 | 有拒絕案例 | 已發行 | 證據齊 |
|---|---:|---:|---:|---:|---:|---:|---:|
| 正式技能 | 50 | 142 | 50 | 50 | 0 | 50 | 50 |
| 候選技能 | 60 | 208 | 4 | 51 | 1 | 0 | 0 |
| 具效果的裝備與夥伴規則組 | 36 | 60 | 36 | 36 | 0 | 36 | 36 |

## 待補單局證據的能力

按型別計算。只要有一個使用位置連結正例就列為有案例，不代表所有使用方式均已驗證。沒有任何引用的宣告獨立列出，不算作執行缺口。

| 類別 | 宣告 | 有正例 | 已引用但未連結正例 | 未使用 |
|---|---:|---:|---:|---|
| BasicEffect | 39 | 38 | 1 | — |
| Condition | 43 | 25 | 16 | HealthLost, Minion |
| Trigger | 84 | 79 | 4 | OnToggleOff |

| 類別 | 未連結正例 | 引用位置 |
|---|---|---|
| BasicEffect | `RandomCatch` | jax.P |
| Condition | `AppliedControl` | chogath.Q |
| Condition | `AttackPhase` | jax.P |
| Condition | `Counter` | jax.R, xinzhao.P |
| Condition | `CounterReady` | jax.R |
| Condition | `CounterTiming` | xinzhao.P |
| Condition | `InRange` | jax.Q |
| Condition | `InRiver` | jax.P |
| Condition | `InactiveEffect` | kassadin.W |
| Condition | `KillingSpell` | chogath.R |
| Condition | `MinChampionsHit` | jax.R |
| Condition | `MinCount` | blitzcrank.R |
| Condition | `Monster` | chogath.E |
| Condition | `NearbyEnemyChampion` | xinzhao.W |
| Condition | `OutOfCombatWithChampions` | jax.P |
| Condition | `PerPhase` | xinzhao.P |
| Condition | `UnmarkedAtHit` | xinzhao.R |
| Trigger | `OnAreaResolved` | jax.R |
| Trigger | `OnCounterConsume` | jax.R |
| Trigger | `OnMarkPulse` | blitzcrank.R |
| Trigger | `WhileIdle` | jax.P |

## 候選欄位的正式驗證

以下檢查可同時失敗，不能直接加總。contract 一列只統計未命中其他診斷的拒絕。

| 診斷 | 欄位數 | 如何解讀 |
|---|---:|---|
| `incomplete` | 8 | 原圖標記參數或時序未齊，施法入口會拒絕。先查資料缺口。 |
| `plan` | 20 | validate_plan 未通過。檢查位移、發射、強化或重施參數的支援組合。 |
| `selector` | 28 | valid_selector 未通過。檢查多事件、條件、目標查詢的組合。 |
| `header` | 1 | 事件選擇通過，valid_header 未通過。核對持續時間、週期與疊層。 |
| `contract` | 15 | 其他正式驗證未通過。逐欄列出人工核對的路由或效果綁定差異，不假定只有單一原因。 |

已通過單欄正式驗證的候選項目為 veigar.P、veigar.Q、veigar.E、amumu.Q。
另有 47 欄具備局部單局正例，但仍未通過正式驗證。可從[正式路由與綁定](../sim-core/src/spell_contracts.rs)、[動作驗證](../sim-core/src/actions.rs)、[事件輸入](../sim-core/src/bindings.rs)及[原圖完整性](../sim-core/src/graph.rs)追查。

離線報告與命令列會顯示 Rust 正式驗證的第一個拒絕原因（binding_error）。修正這一項後，仍須重驗其他條件及操作。

## 逐欄診斷

單局欄顯示有正例關聯的規則數／總規則數。右欄只列對應缺口或缺正例的規則。其餘參數待核事項見[原稿備註](../content/reserve/manifest.json)。

### 候選技能

| 項目 | 正式驗證 | 單局 | 待驗證路徑 |
|---|---|---:|---|
| veigar.P | 通過 | 3/3 | — |
| veigar.Q | 通過 | 3/3 | — |
| veigar.W | incomplete | 2/3 | `telegraph_vision` 預警視野半徑未提供，舊案例只驗證起手至傷害。 |
| veigar.E | 通過 | 2/3 | `knockdown` |
| veigar.R | incomplete | 0/2 | `launch` 追蹤彈缺速度，原始技能在消耗前被拒絕。 · `damage` |
| malphite.P | contract | 2/3 | check_custom 尚無護盾重置與物防成長的被動組合。 · `size` 體型上限、物防來源排除與碰撞尚無對局驗證。 |
| malphite.Q | plan | 4/4 | 正式指定飛行物規格未接納 CastTarget 與顯式速度的組合。 |
| malphite.W | plan、selector (cone, cone_damage) | 3/6 | `cone_window` · `cone` 缺少錐形角度及距離，首擊通過不能證明後續錐傷。 · `cone_damage` |
| malphite.E | contract | 3/3 | Circle 的正式入口要求 Ground 與中心暈眩分支，這招是自身圓形傷害及降攻速。 |
| malphite.R | plan | 3/3 | 有速度和距離的單次位移與現有可重施位移的條件不同。 |
| amumu.P | selector (bonus_true_damage, curse, curse_from_ultimate, refresh_curse) | 3/4 | 需區分先上印記、傷害後上印記與刷新印記的時序。 · `refresh_curse` |
| amumu.Q | 通過 | 4/5 | `reveal` |
| amumu.W | contract | 2/2 | 引擎預設第一跳為一個間隔。以候選欄位原樣驗證開關、付款和傷害，正式名錄仍未啟用。 |
| amumu.E | contract | 2/4 | 自身範圍傷害與普攻受擊減傷、退冷卻在同一欄，未符合正式 Circle 綁定。 · `search` · `damage` |
| amumu.R | contract | 3/3 | 自身圓形查詢附帶擊落與暈眩，未符合正式 Circle 的 Ground 入口。 · `damage` (Control) |
| soraka.P | selector (salvation_speed) | 1/1 | — |
| soraka.Q | incomplete、plan | 4/6 | `travel` 缺少視野半徑，場景只保留落點查詢。 · `rejuvenation_return` 回程彈速度未提供，缺少攔截到回復的完整案例。 · `rejuvenation` · `rejuvenation_heal` 獨立回程事件後實測 12 跳。權重沿用原稿近似值。 |
| soraka.W | contract | 2/2 | 生命扣費、治療與複製在隔離單局驗證。待補正式友方治療契約與完整回程飛行。 |
| soraka.E | contract | 5/5 | Instant 地面區域未涵蓋沉默區與結束定身的組合。 |
| soraka.R | contract | 1/1 | Custom 未登錄全圖低血量增幅治療。 |
| kassadin.P | contract | 1/1 | check_custom 未登錄魔法減傷與幽靈化的被動組合。 · `void_stone` 減傷有案例，仍需幽靈化與碰撞案例。 |
| kassadin.Q | plan | 1/3 | 指定追蹤彈與施放時自身魔法盾共存，不能以一般直線碰撞彈處理。 · `launch` · `impact` 仍需命中並中斷引導的正例，目標生命輪次失效只驗證取消。 |
| kassadin.W | plan、selector (empowered_damage, mana_restore, passive_damage) | 3/4 | 強化普攻帶有額外使用限制，尚須處理被動與強化的互斥。 · `passive_damage` 需分開驗證普通附傷和強化時排除被動。 |
| kassadin.E | selector (nearby_cast_refund) | 4/4 | 附近施法的條件尚未納入正式選擇器，局部測試已驗證範圍與退冷卻。 |
| kassadin.R | contract | 3/3 | Blink 入口要求抵達後發射追蹤彈，這招是疊層耗魔與落點傷害。 |
| nasus.P | contract | 1/1 | check_custom 未登錄按等級增加吸血的被動組合。 |
| nasus.Q | plan、selector (kill_stacks) | 3/3 | 需支援強化普攻擊殺後依目標群組累加的條件。 |
| nasus.W | contract | 1/1 | 單體緩速與攻速降低隨時間增加，此 Custom 指定技不在正式路由。 |
| nasus.E | plan | 4/5 | 初始傷害與五次週期傷害分開驗證。正式路由仍限制區域延遲建立。 · `vision` |
| nasus.R | header (empower) | 3/3 | 引擎預設第一跳為一個間隔。實測 30 跳，最後一跳使用同次釋放的範圍。整套角色仍需正式執行契約。 |
| blitzcrank.P | selector (mana_barrier) | 1/1 | 需要一併處理傷害跨越生命門檻與冷卻就緒。 |
| blitzcrank.Q | selector (pull_reveal) | 4/5 | `launch` 需驗證末端矩形與大目標邊界。 · `damage` · `pull_reveal` (Control) |
| blitzcrank.W | contract | 3/3 | Custom 未登錄加攻速、移速衰減與結束後自我緩速。 |
| blitzcrank.E | plan、selector (knockup) | 2/3 | 擊飛免疫與強化消耗條件必須同時通過。 · `bonus_damage` |
| blitzcrank.R | selector (destroy_shields, lightning, lightning_stack) | 4/6 | `lightning_stack` · `lightning` 缺少被動落雷疊層、延時與消耗的完整案例。 |
| gragas.P | selector (happy_hour_heal) | 1/1 | 需處理技能啟動並且被動冷卻已結束的條件。 |
| gragas.Q | incomplete | 5/6 | `vision` 落地視野半徑未提供，測試移除此項。 |
| gragas.W | plan | 2/3 | 引導完成後產生的強化普攻帶有額外使用限制。 · `bonus_damage` |
| gragas.E | incomplete、plan | 4/4 | `collision_damage` 缺少擊退參數，碰撞傷害與退款的測試移除位移操作。 |
| gragas.R | incomplete | 2/3 | `explosion` 缺少擊退速度，固定飛行時間測試只驗傷害路徑。 · `vision` 爆炸視野半徑未提供。 |
| tristana.P | contract | 1/1 | check_custom 未登錄同時修改普攻與兩個技能射程的被動組合。 |
| tristana.Q | contract | 1/1 | Custom 未登錄保存施放等級的攻速增益。 |
| tristana.W | plan、selector (bomb_reset, takedown_reset) | 4/5 | `jump` 距離與地形對速度的影響尚未完整驗收。 · `takedown_reset` |
| tristana.E | plan、selector (bomb_stacks, passive_explosion) | 4/5 | 定向標記彈、擊殺濺射及普攻疊層仍需正式路由。 · `passive_explosion` 尚需驗證尾刀爆炸及建築目標分支。 |
| tristana.R | plan、selector (knockback) | 2/3 | 指定追蹤彈與周圍擊退分屬不同作用對象，尚須覆蓋控制免疫。 · `primary_damage` · `knockback` 擊退已有案例，仍需控制免疫與落地揭露驗證。 |
| chogath.P | selector (kill_sustain) | 1/1 | `kill_sustain` 已有小兵擊殺、依等級回魔與回血。其餘目標排除及溢補仍需逐項驗證。 |
| chogath.Q | selector (slow) | 0/5 | `impact` · `telegraph_vision` · `damage` · `knockup` · `slow` 需驗證擊飛免疫、淨化與落地緩速的區別。 |
| chogath.W | selector (silence) | 0/3 | `cone` · `damage` · `silence` 缺少英雄與河蟹以外目標不受沉默的案例。 |
| chogath.E | plan、selector (damage, monster_damage) | 0/5 | `spike_attacks` · `launch_spikes` 需驗證穿透彈與體型門檻，最後兩段容差重疊。 · `damage` · `monster_damage` · `slow` |
| chogath.R | selector (feast_stacks, non_champion_damage) | 0/4 | lethal_indicator 只讀可見英雄生命與傷害公式，確認提示不改寫護盾或世界。正式吞噬結算與堆疊仍需另驗。 · `champion_damage` · `non_champion_damage` · `feast_stacks` 需驗證有限來源共用六層及永久成長。 · `feast_stats` |
| xinzhao.P | selector (determination_damage, determination_from_w, determination_heal, determination_stacks) | 0/4 | `determination_stacks` 傷害與治療獨立計數，需驗證攻擊與命中的不同消耗時點。 · `determination_from_w` · `determination_damage` · `determination_heal` |
| xinzhao.Q | plan、selector (third_hit_knockup) | 3/4 | `attack_damage` |
| xinzhao.W | plan、selector (reveal_caster, thrust_challenge) | 6/8 | `thrust_slow` · `thrust_challenge` 已測同一直線的最遠英雄。大型野怪和同距離仲裁仍待驗。 · `reveal_caster` |
| xinzhao.E | plan、selector (damage, slow) | 2/4 | `damage` · `slow` |
| xinzhao.R | incomplete、selector (basic_attack_challenge, charge_challenge, displace) | 3/6 | `charge_challenge` 已測主要目標與丟失。主要目標為小兵時的最遠英雄分支仍須單獨驗收。 · `search` · `damage` · `displace` 擊退速度曲線未提供，原始動作被標記為不完整。 · `guard` 已驗證直接、間接來源與界線。跨多跳持續傷害仍待驗。 |
| jax.P | selector (angling, attack_speed_stacks) | 0/3 | `attack_speed_stacks` · `attack_speed` · `angling` 漁獲分布未提供，只有平均間隔。 |
| jax.Q | incomplete、plan、selector (attack_order, damage) | 1/3 | 僅測抵達後的攻擊意圖。原始跳躍因速度未提供仍在付款前拒絕，沒有補造軌跡。 · `leap` 缺少跳躍速度與落地命中距離。 · `damage` |
| jax.W | plan | 0/2 | `empower_attack_or_leap` 缺少普攻與跳躍同時符合時只消耗一次的案例。 · `bonus_damage` |
| jax.E | selector (counterattack, dodge_stacks) | 6/6 | — |
| jax.R | selector (attack_counter, empowered_windup, on_hit_damage, resistances) | 0/6 | `attack_counter` · `empowered_windup` · `on_hit_damage` · `search` · `active_damage` · `resistances` 需按實際命中英雄數量驗證雙防、觸發閾值與狀態還原。 |

### 正式技能

| 項目 | 正式驗證 | 單局 | 待驗證路徑 |
|---|---|---:|---|
| ashe.P | 通過 | 2/2 | — |
| ashe.Q | 通過 | 3/3 | — |
| ashe.W | 通過 | 2/2 | — |
| ashe.E | 通過 | 3/3 | — |
| ashe.R | 通過 | 4/4 | — |
| garen.P | 通過 | 1/1 | — |
| garen.Q | 通過 | 3/3 | — |
| garen.W | 通過 | 3/3 | — |
| garen.E | 通過 | 2/2 | — |
| garen.R | 通過 | 2/2 | — |
| masteryi.P | 通過 | 2/2 | — |
| masteryi.Q | 通過 | 2/2 | — |
| masteryi.W | 通過 | 2/2 | — |
| masteryi.E | 通過 | 1/1 | — |
| masteryi.R | 通過 | 2/2 | — |
| ahri.P | 通過 | 2/2 | — |
| ahri.Q | 通過 | 3/3 | — |
| ahri.W | 通過 | 3/3 | — |
| ahri.E | 通過 | 3/3 | — |
| ahri.R | 通過 | 4/4 | — |
| leona.P | 通過 | 1/1 | — |
| leona.Q | 通過 | 3/3 | — |
| leona.W | 通過 | 4/4 | — |
| leona.E | 通過 | 4/4 | — |
| leona.R | 通過 | 5/5 | — |
| ezreal.P | 通過 | 1/1 | — |
| ezreal.Q | 通過 | 3/3 | — |
| ezreal.W | 通過 | 3/3 | — |
| ezreal.E | 通過 | 4/4 | — |
| ezreal.R | 通過 | 4/4 | — |
| darius.P | 通過 | 2/2 | — |
| darius.Q | 通過 | 4/4 | — |
| darius.W | 通過 | 4/4 | — |
| darius.E | 通過 | 3/3 | — |
| darius.R | 通過 | 3/3 | — |
| vi.P | 通過 | 2/2 | — |
| vi.Q | 通過 | 5/5 | — |
| vi.W | 通過 | 4/4 | — |
| vi.E | 通過 | 2/2 | — |
| vi.R | 通過 | 4/4 | — |
| lux.P | 通過 | 2/2 | — |
| lux.Q | 通過 | 3/3 | — |
| lux.W | 通過 | 2/2 | — |
| lux.E | 通過 | 6/6 | — |
| lux.R | 通過 | 3/3 | — |
| morgana.P | 通過 | 1/1 | — |
| morgana.Q | 通過 | 3/3 | — |
| morgana.W | 通過 | 3/3 | — |
| morgana.E | 通過 | 1/1 | — |
| morgana.R | 通過 | 4/4 | — |

### 具效果的裝備與夥伴規則組

| 項目 | 正式驗證 | 單局 | 待驗證路徑 |
|---|---|---:|---|
| item.2003 | 通過 | 1/1 | — |
| item.1043 | 通過 | 1/1 | — |
| item.2055 | 通過 | 1/1 | — |
| item.1056 | 通過 | 2/2 | — |
| item.1054 | 通過 | 2/2 | — |
| item.3071 | 通過 | 2/2 | — |
| item.6631 | 通過 | 3/3 | — |
| item.3153 | 通過 | 3/3 | — |
| item.3075 | 通過 | 1/1 | — |
| item.3068 | 通過 | 1/1 | — |
| item.3157 | 通過 | 1/1 | — |
| item.6655 | 通過 | 1/1 | — |
| item.3190 | 通過 | 1/1 | — |
| item.3047 | 通過 | 1/1 | — |
| item.3072 | 通過 | 1/1 | — |
| item.6672 | 通過 | 2/2 | — |
| item.6692 | 通過 | 3/3 | — |
| item.3057 | 通過 | 1/1 | — |
| item.1102 | 通過 | 2/2 | — |
| item.1103 | 通過 | 2/2 | — |
| item.1101 | 通過 | 4/4 | — |
| item.3044 | 通過 | 1/1 | — |
| item.3077 | 通過 | 2/2 | — |
| item.3076 | 通過 | 1/1 | — |
| item.6660 | 通過 | 1/1 | — |
| item.2420 | 通過 | 1/1 | — |
| item.3145 | 通過 | 1/1 | — |
| item.3078 | 通過 | 2/2 | — |
| item.3036 | 通過 | 1/1 | — |
| item.3142 | 通過 | 2/2 | — |
| item.3053 | 通過 | 2/2 | — |
| item.6653 | 通過 | 2/2 | — |
| item.4401 | 通過 | 2/2 | — |
| item.3147 | 通過 | 1/1 | — |
| item.2508 | 通過 | 1/1 | — |
| companion | 通過 | 4/4 | — |

## 能力索引

下表按不同的規則鍵計數，同一條規則內重複操作只計一次。正式、候選兩欄是通過技能圖編譯的引用數，裝備欄為專用合約的引用數。「單局」含隔離案例，「已發行」只含正式技能與裝備。系統欄為 Trigger 擁有者或 BasicEffect 目的地，Condition 由各消費端判斷。

### BasicEffect（39）

| 型別 | 系統 | 正式 | 候選 | 裝備 | 單局 | 已發行 | 證據齊 |
|---|---|---:|---:|---:|---:|---:|---:|
| `BindCompanion` | EffectSystem | 0 | 0 | 3 | 3 | 3 | 3 |
| `Blink` | MovementSystem | 1 | 1 | 0 | 2 | 1 | 1 |
| `Bounce` | ProjectileSystem | 0 | 0 | 1 | 1 | 1 | 1 |
| `CampReward` | EffectSystem | 0 | 0 | 1 | 1 | 1 | 1 |
| `CompanionProgress` | EffectSystem | 0 | 0 | 1 | 1 | 1 | 1 |
| `CompanionStrike` | EffectSystem | 0 | 0 | 1 | 1 | 1 | 1 |
| `Control` | EffectSystem | 22 | 25 | 3 | 37 | 25 | 25 |
| `CooldownRefund` | SpellSystem | 6 | 6 | 0 | 11 | 6 | 6 |
| `CopyEffect` | EffectSystem | 0 | 1 | 0 | 1 | 0 | 0 |
| `CreateArea` | AreaSystem | 2 | 6 | 0 | 8 | 2 | 2 |
| `Damage` | DamageSystem | 39 | 54 | 21 | 89 | 60 | 60 |
| `Dash` | MovementSystem | 2 | 6 | 0 | 7 | 2 | 2 |
| `Displace` | MovementSystem | 0 | 5 | 0 | 2 | 0 | 0 |
| `Dodge` | DamageSystem | 0 | 1 | 0 | 1 | 0 | 0 |
| `EmpowerAttack` | SpellSystem | 3 | 8 | 0 | 9 | 3 | 3 |
| `EndArea` | AreaSystem | 1 | 1 | 0 | 2 | 1 | 1 |
| `EndEffect` | EffectSystem | 0 | 1 | 0 | 1 | 0 | 0 |
| `ExtendDuration` | EffectSystem, SpellSystem | 3 | 1 | 0 | 4 | 3 | 3 |
| `GrantRecast` | SpellSystem | 1 | 0 | 0 | 1 | 1 | 1 |
| `Heal` | EffectSystem | 5 | 6 | 1 | 11 | 6 | 6 |
| `IssueAttackOrder` | SpellSystem | 0 | 1 | 0 | 1 | 0 | 0 |
| `Lockout` | EffectSystem | 0 | 1 | 0 | 1 | 0 | 0 |
| `Mark` | EffectSystem | 1 | 8 | 0 | 7 | 1 | 1 |
| `ModifyStat` | EffectSystem | 27 | 32 | 20 | 70 | 47 | 47 |
| `NativeAction` | ProjectileSystem, AreaSystem, MovementSystem | 6 | 0 | 0 | 6 | 6 | 6 |
| `PlaceWard` | VisionSystem | 0 | 0 | 1 | 1 | 1 | 1 |
| `PreventDamage` | DamageSystem | 0 | 1 | 0 | 1 | 0 | 0 |
| `QueryArea` | AreaSystem | 2 | 15 | 0 | 11 | 2 | 2 |
| `RandomCatch` | EffectSystem | 0 | 1 | 0 | 0 | 0 | 0 |
| `ReduceDamage` | DamageSystem | 0 | 1 | 0 | 1 | 0 | 0 |
| `RemoveShields` | EffectSystem | 0 | 1 | 0 | 1 | 0 | 0 |
| `ResourceRegen` | EffectSystem | 0 | 0 | 2 | 2 | 2 | 2 |
| `RestartCooldown` | SpellSystem | 0 | 1 | 0 | 1 | 0 | 0 |
| `RestoreMana` | SpellSystem | 3 | 2 | 0 | 5 | 3 | 3 |
| `SendProjectile` | ProjectileSystem | 14 | 12 | 0 | 22 | 14 | 14 |
| `Shield` | EffectSystem | 4 | 3 | 5 | 12 | 9 | 9 |
| `SmiteUpgrade` | EffectSystem | 0 | 0 | 1 | 1 | 1 | 1 |
| `UpdateCounter` | EffectSystem, ItemSystem | 4 | 16 | 5 | 16 | 9 | 9 |
| `Vision` | VisionSystem | 7 | 6 | 1 | 8 | 8 | 8 |

### Condition（43）

| 型別 | 系統 | 正式 | 候選 | 裝備 | 單局 | 已發行 | 證據齊 |
|---|---|---:|---:|---:|---:|---:|---:|
| `AbilityActivation` | 依規則 | 0 | 1 | 0 | 1 | 0 | 0 |
| `ActiveEffect` | 依規則 | 0 | 3 | 0 | 1 | 0 | 0 |
| `AfterDamage` | 依規則 | 0 | 1 | 0 | 1 | 0 | 0 |
| `AppliedControl` | 依規則 | 0 | 1 | 0 | 0 | 0 | 0 |
| `AttackNumber` | 依規則 | 0 | 1 | 0 | 1 | 0 | 0 |
| `AttackPhase` | 依規則 | 0 | 1 | 0 | 0 | 0 | 0 |
| `BasicAttack` | 依規則 | 0 | 5 | 0 | 2 | 0 | 0 |
| `BeforeOnHit` | 依規則 | 0 | 1 | 0 | 1 | 0 | 0 |
| `CooldownReady` | 依規則 | 0 | 3 | 0 | 2 | 0 | 0 |
| `Counter` | 依規則 | 0 | 3 | 0 | 0 | 0 | 0 |
| `CounterReady` | 依規則 | 0 | 1 | 0 | 0 | 0 | 0 |
| `CounterTiming` | 依規則 | 0 | 1 | 0 | 0 | 0 | 0 |
| `CreditWithin` | 依規則 | 1 | 0 | 0 | 1 | 1 | 1 |
| `CrossesHealthThreshold` | 依規則 | 0 | 1 | 0 | 1 | 0 | 0 |
| `EndReasonIn` | 依規則 | 1 | 1 | 0 | 2 | 1 | 1 |
| `Enemy` | 依規則 | 0 | 4 | 0 | 2 | 0 | 0 |
| `ExactStacks` | 依規則 | 0 | 1 | 0 | 1 | 0 | 0 |
| `Exclude` | 依規則 | 0 | 8 | 0 | 6 | 0 | 0 |
| `FromSpell` | 依規則 | 0 | 5 | 0 | 3 | 0 | 0 |
| `HasMark` | 依規則 | 0 | 3 | 0 | 2 | 0 | 0 |
| `HealthLost` | 未使用 | 0 | 0 | 0 | 0 | 0 | 0 |
| `Hero` | 依規則 | 0 | 3 | 0 | 2 | 0 | 0 |
| `InRange` | 依規則 | 0 | 1 | 0 | 0 | 0 | 0 |
| `InRiver` | 依規則 | 0 | 1 | 0 | 0 | 0 | 0 |
| `InactiveEffect` | 依規則 | 0 | 1 | 0 | 0 | 0 | 0 |
| `KilledWith` | 依規則 | 0 | 2 | 0 | 1 | 0 | 0 |
| `KillingSpell` | 依規則 | 0 | 1 | 0 | 0 | 0 | 0 |
| `MinChampionsHit` | 依規則 | 0 | 1 | 0 | 0 | 0 | 0 |
| `MinCount` | 依規則 | 0 | 1 | 0 | 0 | 0 | 0 |
| `Minion` | 未使用 | 0 | 0 | 0 | 0 | 0 | 0 |
| `Monster` | 依規則 | 0 | 1 | 0 | 0 | 0 | 0 |
| `MovingTowardLowAlly` | 依規則 | 0 | 1 | 0 | 1 | 0 | 0 |
| `NearbyCast` | 依規則 | 0 | 1 | 0 | 1 | 0 | 0 |
| `NearbyEnemyChampion` | 依規則 | 0 | 1 | 0 | 0 | 0 | 0 |
| `OutOfCombatWithChampions` | 依規則 | 0 | 1 | 0 | 0 | 0 | 0 |
| `OwnerAlive` | 依規則 | 1 | 0 | 0 | 1 | 1 | 1 |
| `PerPhase` | 依規則 | 0 | 1 | 0 | 0 | 0 | 0 |
| `RecastWindowActive` | 依規則 | 1 | 0 | 0 | 1 | 1 | 1 |
| `Select` | 依規則 | 0 | 2 | 0 | 2 | 0 | 0 |
| `SpellLearned` | 依規則 | 0 | 3 | 0 | 2 | 0 | 0 |
| `TargetAlive` | 依規則 | 0 | 1 | 0 | 1 | 0 | 0 |
| `TargetKinds` | 依規則 | 0 | 2 | 0 | 1 | 0 | 0 |
| `UnmarkedAtHit` | 依規則 | 0 | 1 | 0 | 0 | 0 | 0 |

### Trigger（84）

| 型別 | 系統 | 正式 | 候選 | 裝備 | 單局 | 已發行 | 證據齊 |
|---|---|---:|---:|---:|---:|---:|---:|
| `BeforeDamage` | DamageSystem | 0 | 2 | 0 | 2 | 0 | 0 |
| `InBrush` | SpellSystem | 0 | 0 | 1 | 1 | 1 | 1 |
| `OnAbilityDamage` | DamageSystem | 1 | 2 | 3 | 5 | 4 | 4 |
| `OnAreaEnd` | AreaSystem | 1 | 4 | 0 | 5 | 1 | 1 |
| `OnAreaHit` | AreaSystem | 5 | 21 | 0 | 18 | 5 | 5 |
| `OnAreaPulse` | AreaSystem | 1 | 3 | 0 | 4 | 1 | 1 |
| `OnAreaResolved` | AreaSystem | 0 | 1 | 0 | 0 | 0 | 0 |
| `OnAreaStart` | AreaSystem | 1 | 3 | 0 | 3 | 1 | 1 |
| `OnArrival` | MovementSystem | 3 | 11 | 0 | 11 | 3 | 3 |
| `OnBasicAttack` | SpellSystem | 3 | 2 | 0 | 3 | 3 | 3 |
| `OnBeamCast` | SpellSystem | 1 | 0 | 0 | 1 | 1 | 1 |
| `OnBleedHit` | EffectSystem | 1 | 0 | 0 | 1 | 1 | 1 |
| `OnCampKill` | SpellSystem | 0 | 0 | 1 | 1 | 1 | 1 |
| `OnCast` | SpellSystem | 2 | 11 | 2 | 13 | 4 | 4 |
| `OnCenterHit` | AreaSystem | 1 | 0 | 0 | 1 | 1 | 1 |
| `OnChampionHit` | DamageSystem | 0 | 1 | 1 | 1 | 1 | 1 |
| `OnChannel` | SpellSystem | 2 | 1 | 0 | 3 | 2 | 2 |
| `OnChannelComplete` | SpellSystem | 0 | 1 | 0 | 1 | 0 | 0 |
| `OnChargedHit` | SpellSystem | 0 | 0 | 1 | 1 | 1 | 1 |
| `OnCombat` | SpellSystem | 0 | 0 | 2 | 2 | 2 | 2 |
| `OnCooldownReady` | SpellSystem | 0 | 1 | 0 | 1 | 0 | 0 |
| `OnCounterConsume` | EffectSystem | 0 | 1 | 0 | 0 | 0 | 0 |
| `OnCriticalHit` | DamageSystem | 1 | 0 | 0 | 1 | 1 | 1 |
| `OnDamage` | DamageSystem | 0 | 0 | 3 | 3 | 3 | 3 |
| `OnDamageReceived` | DamageSystem | 0 | 1 | 1 | 2 | 1 | 1 |
| `OnDashHit` | MovementSystem | 3 | 3 | 0 | 6 | 3 | 3 |
| `OnDodge` | DamageSystem | 0 | 1 | 0 | 1 | 0 | 0 |
| `OnEffectEnd` | EffectSystem | 0 | 3 | 0 | 2 | 0 | 0 |
| `OnEffectPulse` | EffectSystem | 0 | 1 | 0 | 1 | 0 | 0 |
| `OnEmpoweredAttack` | SpellSystem | 0 | 2 | 0 | 1 | 0 | 0 |
| `OnEmpoweredHit` | SpellSystem | 2 | 10 | 0 | 8 | 2 | 2 |
| `OnExecution` | DamageSystem | 1 | 0 | 0 | 1 | 1 | 1 |
| `OnFullBleedOrExecution` | EffectSystem | 1 | 0 | 0 | 1 | 1 | 1 |
| `OnHit` | DamageSystem | 4 | 8 | 10 | 17 | 14 | 14 |
| `OnHitReceived` | DamageSystem | 0 | 1 | 3 | 4 | 3 | 3 |
| `OnImpact` | AreaSystem | 1 | 7 | 0 | 5 | 1 | 1 |
| `OnIncomingMagicDamage` | DamageSystem | 0 | 1 | 0 | 1 | 0 | 0 |
| `OnInterrupted` | SpellSystem | 1 | 0 | 0 | 1 | 1 | 1 |
| `OnKill` | DamageSystem | 2 | 5 | 0 | 5 | 2 | 2 |
| `OnLastChampionHit` | ProjectileSystem | 2 | 0 | 0 | 2 | 2 | 2 |
| `OnLifesteal` | DamageSystem | 0 | 0 | 1 | 1 | 1 | 1 |
| `OnLowHealth` | DamageSystem | 0 | 0 | 1 | 1 | 1 | 1 |
| `OnMark` | EffectSystem | 3 | 0 | 0 | 3 | 3 | 3 |
| `OnMarkDetonate` | EffectSystem | 1 | 0 | 0 | 1 | 1 | 1 |
| `OnMarkPulse` | EffectSystem | 0 | 1 | 0 | 0 | 0 | 0 |
| `OnMaxStacks` | EffectSystem | 5 | 2 | 4 | 9 | 9 | 9 |
| `OnMinionOrMonsterKill` | DamageSystem | 1 | 0 | 0 | 1 | 1 | 1 |
| `OnMinorHit` | ProjectileSystem | 1 | 0 | 0 | 1 | 1 | 1 |
| `OnMonsterHit` | SpellSystem | 0 | 0 | 1 | 1 | 1 | 1 |
| `OnNextAttack` | SpellSystem | 4 | 0 | 0 | 4 | 4 | 4 |
| `OnOuterHit` | AreaSystem | 1 | 0 | 0 | 1 | 1 | 1 |
| `OnPathHit` | MovementSystem | 1 | 0 | 0 | 1 | 1 | 1 |
| `OnPhysicalDamage` | DamageSystem | 0 | 0 | 2 | 2 | 2 | 2 |
| `OnProc` | SpellSystem | 0 | 0 | 2 | 2 | 2 | 2 |
| `OnProjectileArrival` | ProjectileSystem | 2 | 1 | 0 | 3 | 2 | 2 |
| `OnProjectileEnd` | ProjectileSystem | 0 | 1 | 0 | 1 | 0 | 0 |
| `OnProjectileHit` | ProjectileSystem | 14 | 22 | 0 | 27 | 14 | 14 |
| `OnPull` | MovementSystem | 1 | 0 | 0 | 1 | 1 | 1 |
| `OnPurchase` | ItemSystem | 0 | 0 | 4 | 4 | 4 | 4 |
| `OnRecast` | SpellSystem | 2 | 2 | 0 | 4 | 2 | 2 |
| `OnRegenPulse` | EffectSystem | 1 | 0 | 3 | 4 | 4 | 4 |
| `OnRelease` | SpellSystem | 40 | 50 | 0 | 75 | 40 | 40 |
| `OnReturnHit` | ProjectileSystem | 1 | 1 | 0 | 1 | 1 | 1 |
| `OnShieldPass` | ProjectileSystem | 1 | 0 | 0 | 1 | 1 | 1 |
| `OnSiphon` | EffectSystem | 1 | 0 | 0 | 1 | 1 | 1 |
| `OnSmite` | SpellSystem | 0 | 0 | 1 | 1 | 1 | 1 |
| `OnSpellDetonate` | SpellSystem | 1 | 2 | 0 | 3 | 1 | 1 |
| `OnSpellHit` | DamageSystem | 9 | 4 | 0 | 12 | 9 | 9 |
| `OnSpinHit` | SpellSystem | 1 | 0 | 0 | 1 | 1 | 1 |
| `OnSpinThreshold` | SpellSystem | 1 | 0 | 0 | 1 | 1 | 1 |
| `OnStats` | StatSystem | 1 | 9 | 1 | 8 | 2 | 2 |
| `OnTakedown` | DamageSystem | 3 | 2 | 0 | 4 | 3 | 3 |
| `OnTetherEnd` | EffectSystem | 1 | 0 | 0 | 1 | 1 | 1 |
| `OnTetherHit` | EffectSystem | 1 | 0 | 0 | 1 | 1 | 1 |
| `OnToggleOff` | 未使用 | 0 | 0 | 0 | 0 | 0 | 0 |
| `OnToggleOn` | SpellSystem | 0 | 1 | 0 | 1 | 0 | 0 |
| `OnTrail` | ProjectileSystem | 2 | 0 | 0 | 2 | 2 | 2 |
| `OnUse` | ItemSystem | 0 | 0 | 8 | 8 | 8 | 8 |
| `OutOfCombat` | SpellSystem | 0 | 0 | 2 | 2 | 2 | 2 |
| `WhileChanneling` | SpellSystem | 1 | 0 | 0 | 1 | 1 | 1 |
| `WhileIdle` | SpellSystem | 0 | 1 | 0 | 0 | 0 | 0 |
| `WhileInCombat` | SpellSystem | 0 | 0 | 2 | 2 | 2 | 2 |
| `WhileInsideArea` | AreaSystem | 1 | 2 | 0 | 3 | 1 | 1 |
| `WhileTethered` | EffectSystem | 1 | 0 | 0 | 1 | 1 | 1 |

## 更新與驗證

在引擎根目錄執行以下命令。只需本機 Rust 與 Python 環境，工具不啟動正式對局或訓練程序。

```powershell
./run.ps1 support
.\.venv\Scripts\python.exe -B -X utf8 tools/v3_support.py --champion kassadin
.\.venv\Scripts\python.exe -B -X utf8 tools/v3_support.py --check
```

- `support` 會執行 sim-core 的單元測試、更新這份文件與離線報告。`--check` 會檢查快照和證據是否過期。`--strict` 可搭配 `--champion` 檢查該英雄是否已發行且證據齊全。
- 新增、移動或變更技能會更改內容指紋。舊的案例對應不會沿用。先逐條核對，再更新 `tools/v3_evidence.json` 對應項目的 `signature` 與測試名稱，重新產生報告。
- `world` 以完整 Rust 測試名稱對應規則鍵。若只驗證一部分操作，用 `規則鍵/操作名` 限縮。`checks` 記錄公式與結構驗證，`rejections` 記錄預期拒絕。`gaps` 與 `note` 是人工核對說明。只改指紋無法驗證測試斷言是否足夠。
