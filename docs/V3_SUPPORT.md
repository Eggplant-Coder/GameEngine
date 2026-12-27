# V3 執行支援矩陣

由 [v3_support.py](../tools/v3_support.py) 產生。執行 `./run.ps1 support` 會重新驗證並輸出本機 [互動報告](../reports/v3-support.html) 和 [JSON](../reports/v3-support.json)。沒有產生報告時可直接閱讀下表。

## 判讀

- [Rust 探針](../sim-core/src/spells_test/v3_support.rs) 讀取目前的 Serde 列舉、正式規則包和原始候選包。技能逐條核對 EventIndex 及事件來源，裝備與打野夥伴另走 item_contracts。未使用的列舉只代表已宣告。
- 正式驗證直接呼叫 [SpellDefinition::valid](../sim-core/src/catalog.rs)，不刪除缺值操作。通過單欄驗證仍需英雄登錄、整套配置檢查與實戰驗收。正式名錄與選角不因報告而改變。
- 單局證據來自[人工對應表](../tools/v3_evidence.json)與當次通過的 Rust 測試。案例只支持所列路徑，不推論其他作用、其他參數或所有條件分支。未連結案例不代表功能一定不存在。公式、排程、結構與預期拒絕另列，不計正向單局。
- 「已發行」表示正式包的規則。「證據齊」要求已發行、內容指紋一致、每條規則均有正向單局對應、各操作均有關聯且無已記錄缺口。這是回歸證據門檻，不代表與外部遊戲完全一致。

| 群組 | 項目 | 規則 | 正式驗證 | 有單局正例 | 有拒絕案例 | 已發行 | 證據齊 |
|---|---:|---:|---:|---:|---:|---:|---:|
| 正式技能 | 50 | 142 | 50 | 50 | 0 | 50 | 37 |
| 候選技能 | 60 | 216 | 4 | 42 | 3 | 0 | 0 |
| 具效果的裝備與夥伴規則組 | 36 | 60 | 36 | 36 | 0 | 36 | 36 |

## 待補單局證據的能力

按型別計算。只要有一個使用位置連結正例就列為有案例，不代表所有使用方式均已驗證。沒有任何引用的宣告獨立列出，不算作執行缺口。

| 類別 | 宣告 | 有正例 | 已引用但未連結正例 | 未使用 |
|---|---:|---:|---:|---|
| BasicEffect | 89 | 72 | 17 | — |
| Condition | 43 | 19 | 22 | HealthLost, Minion |
| Trigger | 83 | 74 | 9 | — |

| 類別 | 未連結正例 | 引用位置 |
|---|---|---|
| BasicEffect | `Aura` | nasus.R |
| BasicEffect | `CopyEffect` | soraka.W |
| BasicEffect | `Dodge` | jax.E |
| BasicEffect | `EnableEffect` | malphite.W, soraka.Q |
| BasicEffect | `EndEffect` | jax.E |
| BasicEffect | `ExtendByCastTime` | xinzhao.W |
| BasicEffect | `IssueAttackOrder` | jax.Q |
| BasicEffect | `LethalIndicator` | chogath.R |
| BasicEffect | `ModifyCooldown` | nasus.R |
| BasicEffect | `PreventDamage` | xinzhao.R |
| BasicEffect | `QuerySequence` | xinzhao.W |
| BasicEffect | `RandomCatch` | jax.P |
| BasicEffect | `RefundOtherCooldowns` | xinzhao.Q |
| BasicEffect | `RestoreManaByLevel` | chogath.P |
| BasicEffect | `ReturnEffect` | soraka.Q |
| BasicEffect | `SetExclusiveMark` | xinzhao.R, xinzhao.W |
| BasicEffect | `Toggle` | amumu.W |
| Condition | `ActiveEffect` | jax.E, malphite.W |
| Condition | `AppliedControl` | chogath.Q |
| Condition | `AttackNumber` | xinzhao.Q |
| Condition | `AttackPhase` | jax.P |
| Condition | `Counter` | jax.R, xinzhao.P |
| Condition | `CounterReady` | jax.R |
| Condition | `CounterTiming` | xinzhao.P |
| Condition | `Enemy` | chogath.P, jax.Q, tristana.W |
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
| Condition | `Select` | xinzhao.R, xinzhao.W |
| Condition | `SpellLearned` | jax.R, xinzhao.R |
| Condition | `TargetKinds` | chogath.W, xinzhao.W |
| Condition | `UnmarkedAtHit` | xinzhao.R |
| Trigger | `OnAreaResolved` | jax.R |
| Trigger | `OnCounterConsume` | jax.R |
| Trigger | `OnDodge` | jax.E |
| Trigger | `OnEffectPulse` | soraka.Q |
| Trigger | `OnEmpoweredAttack` | chogath.E, xinzhao.Q |
| Trigger | `OnMarkPulse` | blitzcrank.R |
| Trigger | `OnProjectileEnd` | xinzhao.W |
| Trigger | `WhileIdle` | jax.P |
| Trigger | `WhileToggled` | amumu.W |

## 候選欄位的正式驗證

以下檢查可同時失敗，不能直接加總。contract 一列只統計未命中其他診斷的拒絕。

| 診斷 | 欄位數 | 如何解讀 |
|---|---:|---|
| `incomplete` | 10 | 原圖標記參數或時序未齊，施法入口會拒絕。先查資料缺口。 |
| `plan` | 20 | valid_plan 未通過。檢查位移、發射、強化或重施參數的支援組合。 |
| `selector` | 28 | valid_selector 未通過。檢查多事件、條件、目標查詢的組合。 |
| `header` | 2 | 事件選擇通過，valid_header 未通過。核對持續時間、週期與疊層。 |
| `contract` | 14 | 其他正式驗證未通過。逐欄列出人工核對的路由或效果綁定差異，不假定只有單一原因。 |

已通過單欄正式驗證的候選項目為 veigar.P、veigar.Q、veigar.E、amumu.Q。
另有 38 欄具備局部單局正例，但仍未通過正式驗證。可從[正式路由與綁定](../sim-core/src/spell_contracts.rs)、[動作與條件驗證](../sim-core/src/actions.rs)及[原圖完整性](../sim-core/src/graph.rs)追查。

## 逐欄診斷

單局欄顯示有正例關聯的規則數／總規則數。右欄只列對應缺口或缺正例的規則。其餘參數待核事項見[原稿備註](../content/reserve/manifest.json)。

### 候選技能

| 項目 | 正式驗證 | 單局 | 待驗證路徑 |
|---|---|---:|---|
| veigar.P | 通過 | 3/3 | — |
| veigar.Q | 通過 | 3/3 | — |
| veigar.W | incomplete | 3/4 | `telegraph_vision` 預警視野半徑未提供，舊案例只驗證起手至傷害。 |
| veigar.E | 通過 | 2/3 | `knockdown` |
| veigar.R | incomplete | 0/2 | `launch` 追蹤彈缺速度，原始技能在消耗前被拒絕。 · `damage` |
| malphite.P | contract | 2/3 | check_custom 尚無護盾重置與物防成長的被動組合。 · `size` 體型上限、物防來源排除與碰撞尚無對局驗證。 |
| malphite.Q | plan | 4/4 | 正式指定飛行物規格未接納 CastTarget 與顯式速度的組合。 |
| malphite.W | plan、selector (cone, cone_damage) | 3/6 | `cone_window` · `cone` 缺少錐形角度及距離，首擊通過不能證明後續錐傷。 · `cone_damage` |
| malphite.E | contract | 3/3 | Circle 的正式入口要求 Ground 與中心暈眩分支，這招是自身圓形傷害及降攻速。 |
| malphite.R | plan | 3/3 | 有速度和距離的單次位移與現有可重施位移的條件不同。 |
| amumu.P | selector (bonus_true_damage, curse, curse_from_ultimate, refresh_curse) | 3/4 | 需區分先上印記、傷害後上印記與刷新印記的時序。 · `refresh_curse` |
| amumu.Q | 通過 | 4/5 | `reveal` |
| amumu.W | incomplete、header (despair_damage) | 0/2 | `toggle` 需要實際開關、持續扣魔及耗盡關閉的單局證據。 · `despair_damage` 首跳時點未核定，公式測試不等於週期執行。 |
| amumu.E | contract | 2/4 | 自身範圍傷害與普攻受擊減傷、退冷卻在同一欄，未符合正式 Circle 綁定。 · `search` · `damage` |
| amumu.R | contract | 3/3 | 自身圓形查詢附帶擊落與暈眩，未符合正式 Circle 的 Ground 入口。 · `damage` (Control) |
| soraka.P | selector (salvation_speed) | 1/1 | — |
| soraka.Q | incomplete、plan、header (rejuvenation_heal) | 3/6 | `travel` 缺少視野半徑，場景只保留落點查詢。 · `rejuvenation_return` 回程彈速度未提供，缺少攔截到回復的完整案例。 · `rejuvenation` · `rejuvenation_heal` 已核對權重總和，尚未驗證回程後的首跳與完整 12 跳。 |
| soraka.W | contract | 2/3 | 友方指定被分類為 Barrier，正式綁定只接受魔法盾與免控，尚未涵蓋支付生命與治療。 · `transfer_rejuvenation` 必須驗證回春來源、複製條件與到期時間。 |
| soraka.E | contract | 4/5 | Instant 地面區域未涵蓋沉默區與結束定身的組合。 · `initial_damage` |
| soraka.R | contract | 1/1 | Custom 未登錄全圖低血量增幅治療。 |
| kassadin.P | contract | 1/1 | check_custom 未登錄魔法減傷與幽靈化的被動組合。 · `void_stone` 減傷有案例，仍需幽靈化與碰撞案例。 |
| kassadin.Q | plan | 1/3 | 指定追蹤彈與施放時自身魔法盾共存，不能以一般直線碰撞彈處理。 · `launch` · `impact` 仍需命中並中斷引導的正例，目標生命輪次失效只驗證取消。 |
| kassadin.W | plan、selector (empowered_damage, mana_restore, passive_damage) | 3/4 | 強化普攻帶有額外使用限制，尚須處理被動與強化的互斥。 · `passive_damage` 需分開驗證普通附傷和強化時排除被動。 |
| kassadin.E | selector (nearby_cast_refund) | 4/4 | 附近施法的條件尚未納入正式選擇器，局部測試已驗證範圍與退冷卻。 |
| kassadin.R | contract | 3/4 | Blink 入口要求抵達後發射追蹤彈，這招是疊層耗魔與落點傷害。 · `damage` 需驗證施放前層數的傷害以及疊層上限。 |
| nasus.P | contract | 1/1 | check_custom 未登錄按等級增加吸血的被動組合。 |
| nasus.Q | plan、selector (kill_stacks) | 3/3 | 需支援強化普攻擊殺後依目標群組累加的條件。 |
| nasus.W | contract | 1/1 | 單體緩速與攻速降低隨時間增加，此 Custom 指定技不在正式路由。 |
| nasus.E | plan | 5/6 | 正式區域參數驗證不接受延遲建立。現有測試已隔離首擊與末跳。 · `vision` |
| nasus.R | incomplete | 0/3 | `aura` 首跳時點未核定，尚未通過施放驗證。 · `empower` 需驗證光環存在期間的冷卻倍率及到期還原。 · `aura_damage` |
| blitzcrank.P | selector (mana_barrier) | 1/1 | 需要一併處理傷害跨越生命門檻與冷卻就緒。 |
| blitzcrank.Q | selector (pull_reveal) | 3/5 | `launch` 需驗證末端矩形與大目標邊界。 · `damage` · `stun` · `pull_reveal` (Control) |
| blitzcrank.W | contract | 3/3 | Custom 未登錄加攻速、移速衰減與結束後自我緩速。 |
| blitzcrank.E | plan、selector (knockup) | 2/3 | 擊飛免疫與強化消耗條件必須同時通過。 · `bonus_damage` |
| blitzcrank.R | selector (destroy_shields, lightning, lightning_stack) | 4/6 | `lightning_stack` · `lightning` 缺少被動落雷疊層、延時與消耗的完整案例。 |
| gragas.P | selector (happy_hour_heal) | 1/1 | 需處理技能啟動並且被動冷卻已結束的條件。 |
| gragas.Q | incomplete | 6/7 | `vision` 落地視野半徑未提供，測試移除此項。 |
| gragas.W | plan | 3/4 | 引導完成後產生的強化普攻帶有額外使用限制。 · `bonus_damage` |
| gragas.E | incomplete、plan | 4/4 | `collision_damage` 缺少擊退參數，碰撞傷害與退款的測試移除位移操作。 |
| gragas.R | incomplete | 2/3 | `explosion` 缺少擊退速度，固定飛行時間測試只驗傷害路徑。 · `vision` 爆炸視野半徑未提供。 |
| tristana.P | contract | 1/1 | check_custom 未登錄同時修改普攻與兩個技能射程的被動組合。 |
| tristana.Q | contract | 1/1 | Custom 未登錄保存施放等級的攻速增益。 |
| tristana.W | plan、selector (bomb_reset, takedown_reset) | 4/5 | `jump` 距離與地形對速度的影響尚未完整驗收。 · `takedown_reset` |
| tristana.E | plan、selector (bomb_stacks, passive_explosion) | 5/6 | 定向標記彈、擊殺濺射及普攻疊層仍需正式路由。 · `passive_explosion` 尚需驗證尾刀爆炸及建築目標分支。 |
| tristana.R | plan、selector (knockback) | 2/3 | 指定追蹤彈與周圍擊退分屬不同作用對象，尚須覆蓋控制免疫。 · `primary_damage` · `knockback` 擊退已有案例，仍需控制免疫與落地揭露驗證。 |
| chogath.P | selector (kill_sustain) | 0/1 | `kill_sustain` 需驗證擊殺目標排除、依等級回魔和溢補上限。 |
| chogath.Q | selector (slow) | 0/5 | `impact` · `telegraph_vision` · `damage` · `knockup` · `slow` 需驗證擊飛免疫、淨化與落地緩速的區別。 |
| chogath.W | selector (silence) | 0/3 | `cone` · `damage` · `silence` 缺少英雄與河蟹以外目標不受沉默的案例。 |
| chogath.E | plan、selector (damage, monster_damage) | 0/5 | `spike_attacks` · `launch_spikes` 需驗證穿透彈與體型門檻，最後兩段容差重疊。 · `damage` · `monster_damage` · `slow` |
| chogath.R | selector (feast_stacks, non_champion_damage) | 0/5 | `champion_damage` · `non_champion_damage` · `feast_stacks` 需驗證有限來源共用六層及永久成長。 · `feast_stats` · `lethal_indicator` 確認提示僅讀生命，實際傷害仍須正常結算護盾。 |
| xinzhao.P | selector (determination_damage, determination_from_w, determination_heal, determination_stacks) | 0/4 | `determination_stacks` 傷害與治療獨立計數，需驗證攻擊與命中的不同消耗時點。 · `determination_from_w` · `determination_damage` · `determination_heal` |
| xinzhao.Q | plan、selector (third_hit_knockup) | 0/4 | `three_attacks` · `attack_damage` · `other_cooldowns` 缺少僅減少其他技能冷卻的對局案例。 · `third_hit_knockup` |
| xinzhao.W | plan、selector (reveal_caster, thrust_challenge) | 0/8 | `slash_sequence` 只有四次期限排程測試，尚未驗證每刀查詢、命中與獨立傷害。 · `slash_damage` · `thrust` · `thrust_damage` · `thrust_slow` · `thrust_challenge` 缺少突刺結束選最遠命中者及唯一印記替換的案例。 · `extend_existing_buffs` · `reveal_caster` |
| xinzhao.E | plan、selector (damage, slow) | 0/4 | `dash` 需驗證挑戰印記擴大射程與途中施法。 · `damage` · `slow` · `charge_attack_speed` |
| xinzhao.R | incomplete、selector (basic_attack_challenge, charge_challenge, displace) | 0/6 | `basic_attack_challenge` · `charge_challenge` · `search` · `damage` · `displace` 擊退速度曲線未提供，原始動作被標記為不完整。 · `guard` 需依結算時來源位置分開驗證直擊、持續傷害與召喚物。 |
| jax.P | selector (angling, attack_speed_stacks) | 0/3 | `attack_speed_stacks` · `attack_speed` · `angling` 漁獲分布未提供，只有平均間隔。 |
| jax.Q | incomplete、plan、selector (attack_order, damage) | 0/3 | `leap` 缺少跳躍速度與落地命中距離。 · `damage` · `attack_order` |
| jax.W | plan | 0/2 | `empower_attack_or_leap` 缺少普攻與跳躍同時符合時只消耗一次的案例。 · `bonus_damage` |
| jax.E | selector (counterattack, dodge_stacks) | 0/6 | `evasion` 需驗證普攻閃避、塔彈例外與範圍減傷的分流。 · `end_evasion` 重施和到期已共用圖節點，仍需驗證同 Tick 只反擊一次。 · `dodge_stacks` · `counterattack` · `damage` · `stun` |
| jax.R | selector (attack_counter, empowered_windup, on_hit_damage, resistances) | 0/6 | `attack_counter` · `empowered_windup` · `on_hit_damage` · `search` · `active_damage` · `resistances` 需按實際命中英雄數量驗證雙防、觸發閾值與狀態還原。 |

### 正式技能

| 項目 | 正式驗證 | 單局 | 待驗證路徑 |
|---|---|---:|---|
| ashe.P | 通過 | 2/2 | — |
| ashe.Q | 通過 | 3/3 | — |
| ashe.W | 通過 | 2/2 | — |
| ashe.E | 通過 | 2/3 | `trail` |
| ashe.R | 通過 | 3/4 | `sight` |
| garen.P | 通過 | 1/1 | — |
| garen.Q | 通過 | 3/3 | — |
| garen.W | 通過 | 3/3 | — |
| garen.E | 通過 | 2/2 | — |
| garen.R | 通過 | 1/2 | `reveal` |
| masteryi.P | 通過 | 2/2 | — |
| masteryi.Q | 通過 | 2/2 | — |
| masteryi.W | 通過 | 2/2 | — |
| masteryi.E | 通過 | 1/1 | — |
| masteryi.R | 通過 | 2/2 | — |
| ahri.P | 通過 | 2/2 | — |
| ahri.Q | 通過 | 3/3 | — |
| ahri.W | 通過 | 2/3 | `haste` |
| ahri.E | 通過 | 3/3 | — |
| ahri.R | 通過 | 4/4 | — |
| leona.P | 通過 | 1/1 | — |
| leona.Q | 通過 | 3/3 | — |
| leona.W | 通過 | 4/4 | — |
| leona.E | 通過 | 4/4 | — |
| leona.R | 通過 | 4/5 | `vision` |
| ezreal.P | 通過 | 1/1 | — |
| ezreal.Q | 通過 | 3/3 | — |
| ezreal.W | 通過 | 3/3 | — |
| ezreal.E | 通過 | 3/4 | `reveal` |
| ezreal.R | 通過 | 4/4 | — |
| darius.P | 通過 | 2/2 | — |
| darius.Q | 通過 | 3/4 | `ghost` |
| darius.W | 通過 | 3/4 | `refund` |
| darius.E | 通過 | 2/3 | `vision` |
| darius.R | 通過 | 2/3 | `reveal` |
| vi.P | 通過 | 2/2 | — |
| vi.Q | 通過 | 4/5 | `knock` |
| vi.W | 通過 | 3/4 | `haste` |
| vi.E | 通過 | 2/2 | — |
| vi.R | 通過 | 4/4 | — |
| lux.P | 通過 | 2/2 | — |
| lux.Q | 通過 | 3/3 | — |
| lux.W | 通過 | 2/2 | — |
| lux.E | 通過 | 6/6 | — |
| lux.R | 通過 | 2/3 | `reveal` |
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

### BasicEffect（89）

| 型別 | 系統 | 正式 | 候選 | 裝備 | 單局 | 已發行 | 證據齊 |
|---|---|---:|---:|---:|---:|---:|---:|
| `ActionLock` | SpellSystem | 0 | 1 | 0 | 1 | 0 | 0 |
| `AmplifySlow` | EffectSystem | 1 | 0 | 0 | 1 | 1 | 1 |
| `ApplyMaxStacks` | EffectSystem | 1 | 0 | 0 | 1 | 1 | 1 |
| `Aura` | AreaSystem | 0 | 1 | 0 | 0 | 0 | 0 |
| `BindCompanion` | EffectSystem | 0 | 0 | 3 | 3 | 3 | 3 |
| `Blink` | MovementSystem | 1 | 1 | 0 | 2 | 1 | 1 |
| `BonusHealthAmp` | DamageSystem | 0 | 0 | 1 | 1 | 1 | 1 |
| `Bounce` | ProjectileSystem | 0 | 0 | 1 | 1 | 1 | 1 |
| `CampReward` | EffectSystem | 0 | 0 | 1 | 1 | 1 | 1 |
| `Channel` | SpellSystem | 0 | 1 | 0 | 1 | 0 | 0 |
| `ChargeOnContact` | EffectSystem | 0 | 0 | 1 | 1 | 1 | 1 |
| `CombatDelay` | EffectSystem | 0 | 0 | 1 | 1 | 1 | 1 |
| `CombatGrace` | EffectSystem | 0 | 0 | 1 | 1 | 1 | 1 |
| `CompanionProgress` | EffectSystem | 0 | 0 | 1 | 1 | 1 | 1 |
| `CompanionStrike` | EffectSystem | 0 | 0 | 1 | 1 | 1 | 1 |
| `Control` | EffectSystem | 21 | 25 | 3 | 27 | 24 | 18 |
| `ConvertDamage` | DamageSystem | 1 | 0 | 0 | 1 | 1 | 1 |
| `CooldownRefund` | CooldownSystem | 6 | 5 | 0 | 9 | 6 | 5 |
| `CopyEffect` | EffectSystem | 0 | 1 | 0 | 0 | 0 | 0 |
| `Counter` | EffectSystem | 3 | 0 | 3 | 6 | 6 | 6 |
| `CreateArea` | AreaSystem | 2 | 4 | 0 | 6 | 2 | 2 |
| `CurrentHealthDamage` | DamageSystem | 0 | 0 | 1 | 1 | 1 | 1 |
| `Damage` | DamageSystem | 38 | 55 | 19 | 80 | 57 | 57 |
| `DamageRamp` | DamageSystem | 0 | 0 | 2 | 2 | 2 | 2 |
| `Dash` | MovementSystem | 2 | 6 | 0 | 6 | 2 | 2 |
| `DetonateMark` | EffectSystem | 0 | 1 | 0 | 1 | 0 | 0 |
| `Displace` | MovementSystem | 0 | 5 | 0 | 2 | 0 | 0 |
| `DistanceStun` | EffectSystem | 1 | 0 | 0 | 1 | 1 | 1 |
| `Dodge` | DamageSystem | 0 | 1 | 0 | 0 | 0 | 0 |
| `EmpowerAttack` | SpellSystem | 3 | 8 | 0 | 8 | 3 | 3 |
| `EnableEffect` | EffectSystem | 0 | 2 | 0 | 0 | 0 | 0 |
| `EndArea` | AreaSystem | 1 | 1 | 0 | 2 | 1 | 1 |
| `EndEffect` | EffectSystem | 0 | 1 | 0 | 0 | 0 | 0 |
| `ExtendByCastTime` | EffectSystem | 0 | 1 | 0 | 0 | 0 | 0 |
| `ExtendDuration` | EffectSystem, CooldownSystem | 3 | 0 | 0 | 3 | 3 | 3 |
| `GainResists` | StatSystem | 1 | 0 | 0 | 1 | 1 | 1 |
| `GainStacks` | EffectSystem | 0 | 3 | 0 | 3 | 0 | 0 |
| `GrantRecast` | CooldownSystem | 1 | 0 | 0 | 1 | 1 | 1 |
| `Heal` | EffectSystem | 5 | 6 | 1 | 9 | 6 | 6 |
| `HealthRegen` | EffectSystem | 0 | 0 | 1 | 1 | 1 | 1 |
| `HealthThreshold` | EffectSystem | 0 | 0 | 1 | 1 | 1 | 1 |
| `Hunt` | EffectSystem | 0 | 0 | 1 | 1 | 1 | 1 |
| `IssueAttackOrder` | SpellSystem | 0 | 1 | 0 | 0 | 0 | 0 |
| `LethalIndicator` | StatSystem | 0 | 1 | 0 | 0 | 0 | 0 |
| `LevelDamage` | DamageSystem | 0 | 0 | 1 | 1 | 1 | 1 |
| `LevelShield` | EffectSystem | 0 | 0 | 2 | 2 | 2 | 2 |
| `MaintainMark` | EffectSystem | 0 | 2 | 0 | 1 | 0 | 0 |
| `Mark` | EffectSystem | 0 | 2 | 0 | 2 | 0 | 0 |
| `MinionScale` | EffectSystem | 0 | 0 | 2 | 2 | 2 | 2 |
| `ModifyCooldown` | CooldownSystem | 0 | 1 | 0 | 0 | 0 | 0 |
| `ModifyStat` | EffectSystem | 25 | 31 | 17 | 59 | 42 | 40 |
| `NativeAction` | ProjectileSystem, AreaSystem, MovementSystem | 6 | 0 | 0 | 6 | 6 | 6 |
| `Overheal` | EffectSystem | 0 | 0 | 1 | 1 | 1 | 1 |
| `PlaceWard` | VisionSystem | 0 | 0 | 1 | 1 | 1 | 1 |
| `PreventDamage` | DamageSystem | 0 | 1 | 0 | 0 | 0 | 0 |
| `QueryArea` | AreaSystem | 1 | 14 | 0 | 8 | 1 | 1 |
| `QuerySequence` | AreaSystem | 0 | 1 | 0 | 0 | 0 | 0 |
| `RampMultiplier` | EffectSystem | 0 | 1 | 0 | 1 | 0 | 0 |
| `RandomCatch` | EffectSystem | 0 | 1 | 0 | 0 | 0 | 0 |
| `RangedDuration` | EffectSystem | 0 | 0 | 1 | 1 | 1 | 1 |
| `RangedScale` | EffectSystem | 0 | 0 | 5 | 5 | 5 | 5 |
| `Ray` | AreaSystem | 1 | 0 | 0 | 1 | 1 | 1 |
| `Recharge` | CooldownSystem | 0 | 0 | 1 | 1 | 1 | 1 |
| `ReduceDamage` | DamageSystem | 0 | 1 | 0 | 1 | 0 | 0 |
| `RefreshMark` | EffectSystem | 1 | 0 | 0 | 1 | 1 | 1 |
| `RefundManaFraction` | SpellSystem | 1 | 0 | 0 | 1 | 1 | 1 |
| `RefundOtherCooldowns` | CooldownSystem | 0 | 1 | 0 | 0 | 0 | 0 |
| `RemoveShields` | EffectSystem | 0 | 1 | 0 | 1 | 0 | 0 |
| `ResourceRegen` | EffectSystem | 0 | 0 | 1 | 1 | 1 | 1 |
| `RestartCooldown` | CooldownSystem | 0 | 1 | 0 | 1 | 0 | 0 |
| `RestoreMana` | EffectSystem | 2 | 0 | 0 | 1 | 2 | 1 |
| `RestoreManaByLevel` | SpellSystem | 0 | 1 | 0 | 0 | 0 | 0 |
| `RestoreMissingMana` | SpellSystem | 0 | 1 | 0 | 1 | 0 | 0 |
| `ReturnEffect` | ProjectileSystem | 0 | 1 | 0 | 0 | 0 | 0 |
| `ScaleCooldown` | CooldownSystem | 0 | 1 | 0 | 1 | 0 | 0 |
| `SendProjectile` | ProjectileSystem | 14 | 11 | 0 | 21 | 14 | 14 |
| `SetExclusiveMark` | EffectSystem | 0 | 3 | 0 | 0 | 0 | 0 |
| `Shield` | EffectSystem | 4 | 3 | 2 | 9 | 6 | 6 |
| `SmiteUpgrade` | EffectSystem | 0 | 0 | 1 | 1 | 1 | 1 |
| `SpendHealth` | SpellSystem | 0 | 1 | 0 | 1 | 0 | 0 |
| `StackScaledManaCost` | SpellSystem | 0 | 1 | 0 | 1 | 0 | 0 |
| `StealMovementSpeed` | EffectSystem | 0 | 1 | 0 | 1 | 0 | 0 |
| `TargetCap` | EffectSystem | 1 | 0 | 1 | 2 | 2 | 2 |
| `Threshold` | EffectSystem | 1 | 0 | 0 | 1 | 1 | 1 |
| `Toggle` | SpellSystem | 0 | 1 | 0 | 0 | 0 | 0 |
| `UpdateCounter` | EffectSystem | 0 | 13 | 0 | 3 | 0 | 0 |
| `UseAttackWindup` | SpellSystem | 0 | 1 | 0 | 1 | 0 | 0 |
| `UseLimit` | EffectSystem | 0 | 0 | 2 | 2 | 2 | 2 |
| `Vision` | VisionSystem | 7 | 6 | 1 | 4 | 8 | 4 |

### Condition（43）

| 型別 | 系統 | 正式 | 候選 | 裝備 | 單局 | 已發行 | 證據齊 |
|---|---|---:|---:|---:|---:|---:|---:|
| `AbilityActivation` | 依規則 | 0 | 1 | 0 | 1 | 0 | 0 |
| `ActiveEffect` | 依規則 | 0 | 3 | 0 | 0 | 0 | 0 |
| `AfterDamage` | 依規則 | 0 | 1 | 0 | 1 | 0 | 0 |
| `AppliedControl` | 依規則 | 0 | 1 | 0 | 0 | 0 | 0 |
| `AttackNumber` | 依規則 | 0 | 1 | 0 | 0 | 0 | 0 |
| `AttackPhase` | 依規則 | 0 | 1 | 0 | 0 | 0 | 0 |
| `BasicAttack` | 依規則 | 0 | 5 | 0 | 1 | 0 | 0 |
| `BeforeOnHit` | 依規則 | 0 | 1 | 0 | 1 | 0 | 0 |
| `CooldownReady` | 依規則 | 0 | 3 | 0 | 2 | 0 | 0 |
| `Counter` | 依規則 | 0 | 3 | 0 | 0 | 0 | 0 |
| `CounterReady` | 依規則 | 0 | 1 | 0 | 0 | 0 | 0 |
| `CounterTiming` | 依規則 | 0 | 1 | 0 | 0 | 0 | 0 |
| `CreditWithin` | 依規則 | 1 | 0 | 0 | 1 | 1 | 1 |
| `CrossesHealthThreshold` | 依規則 | 0 | 1 | 0 | 1 | 0 | 0 |
| `EndReasonIn` | 依規則 | 1 | 1 | 0 | 1 | 1 | 1 |
| `Enemy` | 依規則 | 0 | 4 | 0 | 0 | 0 | 0 |
| `ExactStacks` | 依規則 | 0 | 1 | 0 | 1 | 0 | 0 |
| `Exclude` | 依規則 | 0 | 8 | 0 | 5 | 0 | 0 |
| `FromSpell` | 依規則 | 0 | 5 | 0 | 2 | 0 | 0 |
| `HasMark` | 依規則 | 0 | 3 | 0 | 2 | 0 | 0 |
| `HealthLost` | 未使用 | 0 | 0 | 0 | 0 | 0 | 0 |
| `Hero` | 依規則 | 0 | 3 | 0 | 1 | 0 | 0 |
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
| `Select` | 依規則 | 0 | 2 | 0 | 0 | 0 | 0 |
| `SpellLearned` | 依規則 | 0 | 3 | 0 | 0 | 0 | 0 |
| `TargetAlive` | 依規則 | 0 | 1 | 0 | 1 | 0 | 0 |
| `TargetKinds` | 依規則 | 0 | 2 | 0 | 0 | 0 | 0 |
| `UnmarkedAtHit` | 依規則 | 0 | 1 | 0 | 0 | 0 | 0 |

### Trigger（83）

| 型別 | 系統 | 正式 | 候選 | 裝備 | 單局 | 已發行 | 證據齊 |
|---|---|---:|---:|---:|---:|---:|---:|
| `BeforeDamage` | DamageSystem | 0 | 2 | 0 | 2 | 0 | 0 |
| `InBrush` | SpellSystem | 0 | 0 | 1 | 1 | 1 | 1 |
| `OnAbilityDamage` | DamageSystem | 1 | 2 | 3 | 5 | 4 | 4 |
| `OnAreaEnd` | AreaSystem | 1 | 5 | 0 | 6 | 1 | 1 |
| `OnAreaHit` | AreaSystem | 5 | 21 | 0 | 15 | 5 | 5 |
| `OnAreaPulse` | AreaSystem | 1 | 2 | 0 | 2 | 1 | 1 |
| `OnAreaResolved` | AreaSystem | 0 | 1 | 0 | 0 | 0 | 0 |
| `OnAreaStart` | AreaSystem | 1 | 4 | 0 | 3 | 1 | 1 |
| `OnArrival` | MovementSystem | 3 | 11 | 0 | 8 | 3 | 3 |
| `OnBasicAttack` | SpellSystem | 3 | 2 | 0 | 3 | 3 | 3 |
| `OnBeamCast` | SpellSystem | 1 | 0 | 0 | 1 | 1 | 1 |
| `OnBleedHit` | EffectSystem | 1 | 0 | 0 | 1 | 1 | 1 |
| `OnCampKill` | SpellSystem | 0 | 0 | 1 | 1 | 1 | 1 |
| `OnCast` | SpellSystem | 2 | 14 | 2 | 11 | 4 | 2 |
| `OnCenterHit` | AreaSystem | 1 | 0 | 0 | 1 | 1 | 1 |
| `OnChampionHit` | DamageSystem | 0 | 1 | 1 | 1 | 1 | 1 |
| `OnChannel` | SpellSystem | 2 | 0 | 0 | 2 | 2 | 2 |
| `OnChannelComplete` | SpellSystem | 0 | 1 | 0 | 1 | 0 | 0 |
| `OnChargedHit` | SpellSystem | 0 | 0 | 1 | 1 | 1 | 1 |
| `OnCombat` | SpellSystem | 0 | 0 | 2 | 2 | 2 | 2 |
| `OnCooldownReady` | CooldownSystem | 0 | 1 | 0 | 1 | 0 | 0 |
| `OnCounterConsume` | EffectSystem | 0 | 1 | 0 | 0 | 0 | 0 |
| `OnCriticalHit` | DamageSystem | 1 | 0 | 0 | 1 | 1 | 1 |
| `OnDamage` | DamageSystem | 0 | 0 | 3 | 3 | 3 | 3 |
| `OnDamageReceived` | DamageSystem | 0 | 1 | 1 | 2 | 1 | 1 |
| `OnDashHit` | MovementSystem | 3 | 3 | 0 | 5 | 3 | 2 |
| `OnDodge` | DamageSystem | 0 | 1 | 0 | 0 | 0 | 0 |
| `OnEffectEnd` | EffectSystem | 0 | 3 | 0 | 1 | 0 | 0 |
| `OnEffectPulse` | EffectSystem | 0 | 1 | 0 | 0 | 0 | 0 |
| `OnEmpoweredAttack` | SpellSystem | 0 | 2 | 0 | 0 | 0 | 0 |
| `OnEmpoweredHit` | SpellSystem | 2 | 10 | 0 | 7 | 2 | 2 |
| `OnExecution` | DamageSystem | 1 | 0 | 0 | 1 | 1 | 1 |
| `OnFullBleedOrExecution` | EffectSystem | 1 | 0 | 0 | 1 | 1 | 1 |
| `OnHit` | DamageSystem | 4 | 8 | 10 | 16 | 14 | 14 |
| `OnHitReceived` | DamageSystem | 0 | 1 | 3 | 4 | 3 | 3 |
| `OnImpact` | AreaSystem | 1 | 7 | 0 | 4 | 1 | 0 |
| `OnIncomingMagicDamage` | DamageSystem | 0 | 1 | 0 | 1 | 0 | 0 |
| `OnInterrupted` | SpellSystem | 1 | 0 | 0 | 1 | 1 | 1 |
| `OnKill` | DamageSystem | 2 | 5 | 0 | 3 | 2 | 1 |
| `OnLastChampionHit` | ProjectileSystem | 2 | 0 | 0 | 2 | 2 | 2 |
| `OnLifesteal` | DamageSystem | 0 | 0 | 1 | 1 | 1 | 1 |
| `OnLowHealth` | DamageSystem | 0 | 0 | 1 | 1 | 1 | 1 |
| `OnMark` | EffectSystem | 3 | 0 | 0 | 3 | 3 | 3 |
| `OnMarkDetonate` | EffectSystem | 1 | 0 | 0 | 1 | 1 | 1 |
| `OnMarkPulse` | EffectSystem | 0 | 1 | 0 | 0 | 0 | 0 |
| `OnMaxStacks` | EffectSystem | 5 | 2 | 4 | 8 | 9 | 8 |
| `OnMinionOrMonsterKill` | DamageSystem | 1 | 0 | 0 | 1 | 1 | 1 |
| `OnMinorHit` | ProjectileSystem | 1 | 0 | 0 | 1 | 1 | 1 |
| `OnMonsterHit` | SpellSystem | 0 | 0 | 1 | 1 | 1 | 1 |
| `OnNextAttack` | SpellSystem | 4 | 0 | 0 | 4 | 4 | 4 |
| `OnOuterHit` | AreaSystem | 1 | 0 | 0 | 1 | 1 | 1 |
| `OnPathHit` | MovementSystem | 1 | 0 | 0 | 1 | 1 | 1 |
| `OnPhysicalDamage` | DamageSystem | 0 | 0 | 2 | 2 | 2 | 2 |
| `OnProc` | SpellSystem | 0 | 0 | 2 | 2 | 2 | 2 |
| `OnProjectileArrival` | ProjectileSystem | 2 | 1 | 0 | 3 | 2 | 2 |
| `OnProjectileEnd` | ProjectileSystem | 0 | 1 | 0 | 0 | 0 | 0 |
| `OnProjectileHit` | ProjectileSystem | 14 | 21 | 0 | 24 | 14 | 14 |
| `OnPull` | MovementSystem | 1 | 0 | 0 | 1 | 1 | 1 |
| `OnPurchase` | ItemSystem | 0 | 0 | 4 | 4 | 4 | 4 |
| `OnRecast` | SpellSystem | 2 | 2 | 0 | 3 | 2 | 2 |
| `OnRegenPulse` | EffectSystem | 1 | 0 | 3 | 4 | 4 | 4 |
| `OnRelease` | SpellSystem | 40 | 54 | 0 | 67 | 40 | 36 |
| `OnReturnHit` | ProjectileSystem | 1 | 1 | 0 | 1 | 1 | 1 |
| `OnShieldPass` | ProjectileSystem | 1 | 0 | 0 | 1 | 1 | 1 |
| `OnSiphon` | EffectSystem | 1 | 0 | 0 | 1 | 1 | 1 |
| `OnSmite` | SpellSystem | 0 | 0 | 1 | 1 | 1 | 1 |
| `OnSpellDetonate` | SpellSystem | 1 | 2 | 0 | 3 | 1 | 1 |
| `OnSpellHit` | DamageSystem | 9 | 4 | 0 | 9 | 9 | 7 |
| `OnSpinHit` | SpellSystem | 1 | 0 | 0 | 1 | 1 | 1 |
| `OnSpinThreshold` | SpellSystem | 1 | 0 | 0 | 1 | 1 | 1 |
| `OnStats` | StatSystem | 1 | 11 | 1 | 9 | 2 | 2 |
| `OnTakedown` | DamageSystem | 3 | 2 | 0 | 4 | 3 | 3 |
| `OnTetherEnd` | EffectSystem | 1 | 0 | 0 | 1 | 1 | 1 |
| `OnTetherHit` | EffectSystem | 1 | 0 | 0 | 1 | 1 | 1 |
| `OnTrail` | ProjectileSystem | 2 | 0 | 0 | 1 | 2 | 1 |
| `OnUse` | ItemSystem | 0 | 0 | 8 | 8 | 8 | 8 |
| `OutOfCombat` | SpellSystem | 0 | 0 | 2 | 2 | 2 | 2 |
| `WhileChanneling` | SpellSystem | 1 | 0 | 0 | 1 | 1 | 1 |
| `WhileIdle` | SpellSystem | 0 | 1 | 0 | 0 | 0 | 0 |
| `WhileInCombat` | SpellSystem | 0 | 0 | 2 | 2 | 2 | 2 |
| `WhileInsideArea` | AreaSystem | 1 | 2 | 0 | 3 | 1 | 1 |
| `WhileTethered` | EffectSystem | 1 | 0 | 0 | 1 | 1 | 1 |
| `WhileToggled` | SpellSystem | 0 | 1 | 0 | 0 | 0 | 0 |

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
