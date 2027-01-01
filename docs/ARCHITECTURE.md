# 峽谷對戰引擎架構

**Chrome GUI 和 PlayerAdapter 都能控制英雄。兩者共用 Rust 遊戲規則，是否在同一局取決於它們連到哪個 World。** 一個 World 保存一場 5v5 的時間、十位英雄、地圖物件、待執行指令和兩隊各自的視野紀錄。

[執行架構](#1-執行架構) · [操作與選敵](#2-操作與選敵) · [對練時序](#3-對練時序) · [觀測與權限](#4-觀測與權限) · [程式位置](#5-程式位置)

本文對應 LSB 4.0、LDB17、LS14 和 [PlayerAdapter A002](../player_adapter/README.md)。瀏覽器、原生主機與玩家介面都在本倉庫內。

## 1. 執行架構

![三條執行路徑，瀏覽器單局使用 WASM，原生前台經本機 Gateway，Python 對練經 LSB 4.0 管線](diagrams/runtime.svg)

| 入口 | 誰持有並推進 World | 指令與觀測如何往返 |
| --- | --- | --- |
| [瀏覽器單局](../啟動峽谷對戰.cmd) | 每個遊戲頁面的專用 Worker 執行一個 `sim-web` WASM 實例。進場建立一局，重新開局時關閉舊局 | 主執行緒以 `postMessage` 非同步送指令。Worker 透過 WASM 線性記憶體同步讀寫 JSON，並推送玩家畫面 |
| [原生即時前台](../前台對戰與20場背景.cmd) | `sim-host.exe` 把前台 World 交給獨立執行緒。其他 World 由批次排程器推進 | Chrome 經本機 WebSocket 與 Python Gateway 溝通。Gateway 透過 TCP 傳送逐行 JSON 給 Rust 前台 |
| [原生觀戰](../觀戰32場.cmd) | 原生主機的批次排程器繼續推進各局 | Python 透過 `Host.render()` 讀選定對局與席位的畫面資料，再透過 Gateway 傳給 Chrome。觀戰不接管英雄 |
| Python 單席、全隊或雙方對練 | `Host.published()` 啟動一個原生子程序。每個種子建立一個 World。呼叫步進 API 才推進遊戲時間 | Python 在本機 stdin/stdout 管線送出 LSB 4.0 二進位請求，Rust 平行編碼各局後回傳一個批次。Python 可直接取用矩陣或按席位還原字典 |

### 真人與模型能否進入同一局？

一般 Chrome 單局與另行啟動的 Python Host 各自持有狀態。即使用相同種子與陣容，也會建立兩場獨立的遊戲。

要讓真人與模型交手，可從**原生即時前台**接入。現有前台由真人控制選定席位，其餘席位預設交給瀏覽器內的規則控制器。若要替換其中一席，需要把模型接到該局的觀測與輸入通道，並移除該席原有的控制權。這個接線尚未實作。現有 `PlayerAdapter.step()` 用於同步步進，無法再推進已交給前台執行緒的 World。

### 電腦玩家如何操作

[V2 規則控制器](../rule_based_ai/controller.js) 在每場為藍紅各建一份 [TeamPlan](../rule_based_ai/team.js)。同隊的電腦玩家共用可見戰況、集結邀請與守家安排。每席獨立保存自己的目標、戰術選擇與亂數狀態。每次從同隊可見單位、飛行物和自身 HUD 選擇一個動作，包含 `{"op":"RightClick","point":[125,-310]}`、`{"op":"Q","point":[210,-310]}` 或 `{"op":"Buy","item":1036}`。決策函式無法取得內部 ID 或視野外敵人的即時位置。

席位 0 到 4 與 5 到 9 分別依序是下路、上路、打野、中路、輔助。[PlayerSeats](../client/player-input.js) 將角色位置附在可見英雄上，團隊支援以陣營與位置辨認目標。[英雄策略](../rule_based_ai/champions/index.js) 負責出裝、升技和專屬動作。相同英雄可以在不同位置使用同一份策略，各自採用所屬席位的路線與工作。標準選角與練習場依 [分路清單](../client/roster.js) 從 15 位正式英雄中選出十人。原生 Host 仍支援實驗用的自訂陣容。

[交戰評估](../rule_based_ai/evaluation.js) 依目前可見的敵人、友軍趕到時間、等級、裝備與防禦塔風險，分開判斷追擊、換血、遠程消耗與撤退。每個席位獨立保留上一個交戰決定。同隊只共用當次觀測的單位強度和隊伍計畫。

離線 Worker 與原生前台 Worker 都從 `play/runtime.js` 載入 V2。修改策略後執行 `.\run.ps1 package` 重建本機包。控制器摘要涵蓋打包後的策略與共用程式。舊版 [V1](../reference/v1.cjs) 供既有 Node 比對工具使用，正式對戰無需外部策略資料夾。練習與回放不建立電腦玩家。

[玩家輸入層](../client/player-input.js) 在同一張觀測上解讀座標、選取半徑、陣營和技能允許的種類。未命中的右鍵轉成移動，Hold 保留上一個動作。只有轉換後的引擎命令會使用目標 ID。每邊只提交自己持有控制權的席位。真人接手後，控制器停止對該席送單。Rust 會再次檢查合法性。

瀏覽器單局和原生前台共用上述兩個模組。本機規則控制器預設每 4 Tick 接收一次可見資料。真人鍵鼠直接提交到可用的 Tick。原生前台允許觀測延遲，收到的動作在下一個可用刻度處理。回放直接執行當時記錄的指令。

### 英雄與席位

[英雄數值表](../content/README.md#英雄資料庫與陣容)由所有 World 共用。[Rules](../sim-core/src/rules.rs) 載入時按穩定 ID 排列可玩英雄和技能，其他數值列按鍵排序。戰鬥時使用陣列索引。新增純數值資料不會增加每局的英雄、座位、輸入佇列或觀測列。

[可玩名錄與預設陣容](../sim-core/src/roster.rs)分別由 `Champion::ALL` 和 `DEFAULT_ROSTER` 表示。每局使用獨立的 `Roster`，共 `SEATS = 2 × TEAM_SIZE = 10` 席。原生主機與 WebAssembly 會回報相同的名錄、預設陣容與數值表大小。瀏覽器依名錄辨認角色，依席位決定隊伍與分路。

### 三個時鐘

| 時鐘 | 誰控制 | 如果處理變慢 |
| --- | --- | --- |
| 模擬約 30.303 Hz | Rust 每 Tick 推進 33 ms。瀏覽器由 Worker 排程，原生前台由 Rust 排程 | 瀏覽器 Worker 單次更新最多補 12 Tick，補完一批後發送最新狀態 |
| 畫面 FPS | Chrome 主執行緒的 `requestAnimationFrame` 驅動 Three.js 與 HUD | 主執行緒可以在兩次繪製間收到多份狀態。位置插值保留最多 5 份樣本，預設延後 1.25 Tick。這個上限不限制尚未處理的訊息佇列 |
| 到下一次決策 | 協調程式呼叫 `adapter.step(actions, ticks=4)` | 預設推進 132 ms，呼叫端可指定刻數。離線等待期間 World 暫停在當前邊界，真人前台持續推進 |

## 2. 操作與選敵

![兩種點擊方式都產生 Rust 指令，再由引擎驗證、執行和結算](diagrams/input.svg)

| 動作 | Chrome GUI | PlayerAdapter | Rust 收到的指令 |
| --- | --- | --- | --- |
| 右鍵點中敵人 | 對最近繪製的英雄、小兵和防禦塔測試[選取圓柱](../content/README.md#滑鼠點選範圍)，其餘單位用螢幕橢圓 | 共用選取半徑，以 2D 世界座標測試選取圓，未設定者沿用戰鬥半徑 | `Attack(EntityId)`，超出射程時追擊 |
| 右鍵點空地 | 由攝影機射線與地形求交點 | 直接採用輸入的世界座標 | `Move(point)` |
| 攻擊移動 | A 再按左鍵 | `AttackMove` 加上座標 | `AttackMove(point)`，由 Rust 在普攻射程內選敵 |
| 指定技能 | 依陣營與技能允許的類型篩選，再用滑鼠點選 | 按鍵與座標轉換成技能和內部目標 | `Cast`，含技能欄、座標及目標 |
| 方向技、地面技 | 游標位置轉世界座標 | 直接使用世界座標 | `Cast`，目標欄為空，飛行及碰撞由引擎判定 |

例如可攻擊的近戰兵位於 `(1000, 1000)`，選取半徑 115，附近沒有其他單位。Adapter 的 `RightClick` 點在 `(1115, 1000)` 會指定攻擊，點在 `(1116, 1000)` 會移動。多個可選目標重疊時，Adapter 比較點擊位置到各中心的平面距離。GUI 另考慮高度和鏡頭投影，兩者的邊界可能不同。

**指令入列、執行成功、造成傷害是三個不同的時間點。** 指定攻擊使用局內的 `(slot, generation)`。如果舊小兵死亡而槽位被重用，或目標在執行前失去視野，引擎會拒絕失效目標。施法已經開始後，釋放與命中還會依個別技能規則處理。

## 3. 對練時序

![兩隊分開讀取同一刻的觀測，合併動作後只呼叫一次 step_ticks](diagrams/decision.svg)

協調程式可以先讀藍方或紅方。第一個讀取會取得當前 Batch，第二個讀取重用它。完成一步後，下一輪可以直接讀取這次步進的回覆。一般玩家只取得經過過濾的字典或特徵。受信任的協調程式可使用 `observe_raw()`，直接讀兩份隊伍視野和十份個人資料。

Rust 的 [矩陣編碼](../sim-host/src/matrix.rs) 在各局工作執行緒內完成。[組包](../sim-host/src/assemble.rs) 依原 World 順序計算偏移，寫入單一可重用的回覆。Python 每次讀取保留獨立 bytes，舊觀測不會因為下一次步進而改寫。終局保留原索引，遇到部分失敗時依局檢查狀態與事件缺口。詳見 [LSB 4.0](../protocol/README.md)。

### 一局、兩份觀測、一次步進

打包後，在 Engine 倉庫根目錄執行。此例使用相同陣容，藍紅兩隊都採用原始世界座標。種子相同不會消除地圖差異。

```python
from player_adapter import PlayerAdapter
from python.rift import Host

with Host.published(threads=1) as host:
    lineup = ["Ashe", "Garen", "Master_Yi", "Ahri", "Leona"]
    world = host.create([42], roster=lineup * 2)[0]
    match = PlayerAdapter(host, world)
    blue = match.observe(seat=3)
    red = match.observe(seat=8)
    result = match.step({
        3: {"op": "Move", "point": [-300, 300]},
        8: {"op": "Move", "point": [300, -300]},
    })
    print(blue["tick"], red["tick"], result["tick"])  # 0 0 4
```

`world.tick` 指下一個待執行刻度。預設在 Tick 0 讀取並解析，兩筆操作都指定在 Tick 1 執行。Rust 的佇列保存已解析的目標，執行時重新驗證。從 0 推進 1 Tick 只完成 Tick 0，推進 4 Tick 則完成 0 到 3。每席一次最多提交一筆新操作，空缺或 `Hold` 不占指令序號。原生 Host 仍可送出同席多筆命令。

`step` 只回傳摘要，觀測存在 Adapter 的隊伍快取。`observe=ALL` 預取雙方，`BLUE` 或 `RED` 只預取一方，`NONE` 只取狀態。再次 `observe(seat=i)` 只解析所需玩家。若傳入 World 清單，觀測、操作與結果的索引固定。已結束的局保留末幀，後續跳過，全部結束就不再送出 Step 請求。

指令預設依 `(tick, seat, seq)` 排序，互相指定的施法另經同刻仲裁。先執行的技能若讓角色進入不可指定狀態，稍後執行的對手可能會收到 `InvalidTarget`。雙方同時讀取與提交並不保證技能同時生效。

## 4. 觀測與權限

![World 完成一刻後更新視野，GUI 與 Adapter 再分別產生玩家畫面與模型輸入](diagrams/world.svg)

Rust 更新完狀態後，讀取觀測不會推進時鐘。管理端可以要求雙方資料，分發前要依隊伍與觀看角色拆開。只有可信任的協調程式應持有 Host、原始 Batch 及可切換角色的 Adapter。

| 資料 | Rust 保存或判定 | 交到玩家或模型手上 |
| --- | --- | --- |
| 現在的位置 | 全圖所有物件與兩隊的視野 | GUI 收到全隊可見資料，主畫面再依鏡頭裁切。Adapter 提供己方視野內的 2D 世界座標 |
| 最後已知位置 | 每 Tick 以當前視野保存完整英雄公開畫面與刻度 | `last_seen` 另列經過秒數。舊位置不會成為點擊候選 |
| 公開人頭 | [計分](../sim-core/src/economy.rs) 只結算一次，[觀測記憶](../sim-core/src/public.rs) 同步已知 KDA，保留原致命傷害來源 | 每局一份雙方比分及最近 5 秒的十筆擊殺。敵方死亡倒數按資訊授權更新，與地圖視野分開 |
| TAB 裝備 | 記住敵人最後可見的六格物品。死亡保留，重置對局清除 | GUI 與 `scoreboard` 共用同一份紀錄。未看過時六格都是 0，迷霧中購物不會更新敵方紀錄 |
| 冷卻 | 個人資料與己方大絕就緒遮罩分開 | 自己有剩餘秒數，其他四個隊友只顯示 `ultimate_ready`。敵人沒有此訊號 |
| 動作與飛行物 | GUI 依可見英雄的施法姿勢播放動畫，Rust 依隊伍視野篩選飛行物 | Adapter 的 `units[].cast_pose` 只含當下技能與公開範圍，不含進度。飛行物在 `projectiles`，地面效果在 `areas` |
| 物件身分 | 兩隊共用局內槽位與世代，指令需要有效控制權 | GUI 和 Adapter 內部用於選敵。模型輸出座標，無法直接指定物件 ID |

### 技能和裝備的效果

[資料定義](../sim-core/src/definitions.rs)綁定在 [SpellDefinition 與 ItemDefinition](../sim-core/src/catalog.rs) 下。每一份 `EffectDefinition` 都有自己的觸發事件、作用對象、生命週期與 `BasicEffect` 清單。靜態資料由 World 共用。`EffectInstance`、印記、週期傷害、藥水計時器各自依機制放在每局的 EffectSystem。複雜英雄的施法進度仍在專用狀態中。十位英雄共 50 個欄位的效果由[技能規則驗證](../sim-core/src/spell_contracts.rs)檢查傳遞、參數、作用對象與公式輸入。詳見[效果定義](../content/README.md#效果定義)和[遷移結果](EFFECT_MIGRATION.md)。

同一個事件可有多份效果。單一事件只對應一份定義時，可以依 `trigger` 取用。多份定義時，執行端需再依狀態或操作選擇。例如蓋倫 W 在 `OnRelease` 同時套用護盾、韌性和減傷，各自保留所屬的期限。飛行物不指定傷害類型，由命中效果的 `Damage.damage_type` 決定，返程改變類型可用 `ConvertDamage`。


地面區域決定掃描時機。魔甘娜 W 每跳搜尋當時的目標，拉克絲 E 到達落點後維持緩速並在引爆時結算一次。附著於單位的流血、灼燒及藥水另有獨立排程。共用 `PulseSchedule` 的時間換算，不共用進度。同一施法者的重疊 W 在交集取最早仍有效的區域，其他區域繼續走自己的時鐘。未建立額外 Area Entity。

### 從碰撞到扣血

每個 Tick 由 [World::progress](../sim-core/src/combat.rs) 收集普攻、飛行物、技能與週期效果的命中。下圖以一批傷害為單位，反傷及後續觸發效果另行處理。

```mermaid
flowchart TD
    A["普攻、技能、範圍、持續效果"] --> B["檢查有效目標與接觸時間"]
    B --> C["套用阻擋、穿透和單段接觸規則"]
    C --> D["Impact 依 Tick 內接觸時間排序"]
    D --> E{"相同 HitKey 是否已結算？"}
    E -->|是| F["略過重複效果，保留碰撞結果"]
    E -->|否| S["先套用同一接觸時間的飛行護盾"]
    S --> G["計算傷害類型、加成、抗性和減傷"]
    G --> H["同一接觸時間的 Proposal 共用結算前狀態"]
    H --> I["格擋、護盾、生命值、吸血與反傷"]
    I --> J["Applied 取得 World 內的 event_id，記錄吸收量、實際損血和致死歸屬"]
    J --> K["寫回世界，處理控制、裝備效果及擊殺獎勵"]
```

實體傷害套用有效物防，魔法傷害套用有效魔防。抗性為正時，乘數為 `100 / (100 + 抗性)`。真實傷害略過物防和魔防，仍可由一般護盾吸收。控制效果獨立判定。像魔法護盾即使在這次命中被耗盡，仍能擋下同次控制。

命中次數由[技能設定](../content/README.md#同一招能命中幾次)決定。每段飛行或衝刺有自己的 `HitHistory`。選用 `OncePerCast` 時，[CastHits](../sim-core/src/hit_history.rs) 另外記住同一發技能已命中的物件，直到最後的飛行物消失且結算結束。底層 [resolve](../sim-core/src/resolution.rs) 的 `Proposal.once` 只在單次呼叫內有效，不能取代跨 Tick 的紀錄。

### 裝備與打野夥伴

[裝備表](../content/items.json) 內的 35 件特殊道具共用技能的 `EffectDefinition`。載入時由 [item_contracts.rs](../sim-core/src/item_contracts.rs) 核對觸發、作用對象、計時、公式及疊層。[item_runtime.rs](../sim-core/src/item_runtime.rs) 依觸發與作用對象選取定義。[economy.rs](../sim-core/src/economy.rs) 在屬性刷新時合併常用的命中、反傷、咒刃和減傷參數。

三種打野裝備共用 [jungle.json](../content/jungle.json) 中的 `companion_effects`。[equipment.rs](../sim-core/src/equipment.rs) 處理使用、命中及定時事件。[jungle.rs](../sim-core/src/jungle.rs) 和 [trinkets.rs](../sim-core/src/trinkets.rs) 處理獎勵與重擊。進化後仍以 `Gear.jungle` 追蹤原來的購買項目。各局的裝備狀態、目標、期限及特殊命中次數都包含在快照內。詳見[裝備設定與驗證](ITEM_EFFECTS.md)。

### World 內的 EffectSystem

每個 [State](../sim-core/src/state.rs) 各自擁有一個 [EffectSystem](../sim-core/src/effects.rs)。所有有效資料與編號一起存檔。Hero 透過 EntityId 連到戰場單位，沒有另一份狀態清單。技能前搖、位移過程、引導和裝備冷卻仍由各自的執行邏輯管理。

| 資料 | 儲存與更新 |
| --- | --- |
| 定時效果 | 以目標 EntityId 為鍵，保存該目標的 EffectInstance。每份有獨立 ID、來源、目標生命輪次、種類、開始與截止 tick、數值。新增、清除、耗用或到期時更新 Unit 快取。多個緩速同時生效且有衰減時，依當刻強度重新選擇有效來源 |
| 控制與數值 | 暈眩、定身、沉默各自獨立計時。魅惑、恐懼也會限制行動。重疊的控制以最後截止時間判斷，較強的緩速結束時回到仍有效的較弱緩速。韌性在套用控制時處理 |
| 護盾 | 普通護盾分別到期，先消耗最早到期的盾，同期限依效果 ID。魔法盾採替換。相同接觸時間的飛行盾先於傷害，較晚抵達的盾不追溯吸收 |
| 印記 | 目標索引下的 Mark 依來源、種類及生命輪次查詢。流血保留跳傷時間，重疊時刷新層數與期限，消耗型印記取出後移除 |
| [共用疊層](../content/README.md#多位持有者共用的疊層) | `SharedStackRule` 指定上限、時間和每層數值。同一目標、生命輪次與狀態種類共用一個 EffectInstance，保留原 ID 和起始時間。最後貢獻者只供歸屬查詢，移除單一來源不會清除整組。黑切的有效降防和期限快取在 Unit |
| 週期傷害 | 集中在連續的 Periodic 陣列，按來源、目標、生命輪次及種類刷新。刷新時保留 ID 和下一次預定毫秒時間 |

### 單次與週期時間

[時鐘](../sim-core/src/clock.rs) 以整數毫秒表示週期截止時間。攻擊間隔、技能前搖和冷卻各自向上取整，攻速 2.0 對應 16 Tick（528 ms）。每次普攻都重新計時。

[持續效果](../sim-core/src/periodic.rs) 在原始時間軸上推進。3 秒每 500 ms 一跳，從施加刻度起算，依序在第 16、31、46、61、76、91 Tick 結算。先產生到期傷害，再結算當刻命中，處理新效果的立即跳傷，最後移除未刷新的效果。同一截止時間只消耗一次。立即起跳的持續地面區域採左閉右開區間，持續 5 秒、每 500 ms 一跳共 10 次。

**命中與事件編號。** HitKey 由窗口、來源、目標與目標生命輪次構成。窗口可為施法與段落、飛行物單程、區域跳次或週期效果跳次。相同數值的合法多段仍會分開扣血。沒有窗口的普通命中不按傷害值合併。每筆 [World 結算結果](../sim-core/src/settle.rs) 的 `Applied.event_id` 從 1 遞增，涵蓋反傷、額外觸發與被吸收的命中。獨立呼叫底層 resolve 時只有批內序號。舊 root 和 parent 仍是局部帳本欄位。內部 ID 不進入隊伍觀測，trace 只保留當刻。

**同刻互相指定。** [arbitrate_casts](../sim-core/src/world.rs) 只對互相指定施法的席位，依對局種子和 tick 排出先後，保留同席位的 seq 順序。後手仍須通過當下的指定檢查。完全相同來源、目標、時間、類型與傷害的命中若只有一次格擋，目前由較長暈眩優先消耗，再比較沉默等欄位。這些是本引擎的裁決規則。

## 5. 程式位置

| 要改的行為 | 從這裡讀起 |
| --- | --- |
| 引擎指令、每 Tick 執行順序 | [world.rs](../sim-core/src/world.rs) 的 `submit`、`advance` → [commands.rs](../sim-core/src/commands.rs) → [combat.rs](../sim-core/src/combat.rs) 的 `progress` → [settle.rs](../sim-core/src/settle.rs) |
| 技能與物件可否交互 | [技能設定](../content/abilities.json) → [類型分組](../sim-core/src/catalog.rs) → [施法檢查](../sim-core/src/abilities.rs) |
| 視野、裝備記憶及輸出欄位 | [sight.rs](../sim-core/src/sight.rs) → [world.rs](../sim-core/src/world.rs) 的 `observe_since`、`team_frame` → [encode.rs](../sim-host/src/encode.rs) 和 [schema.json](../protocol/schema.json) |
| 滑鼠、3D 畫面與 HUD | [app.js](../client/app.js) → [view.js](../client/view.js) 的 `hit`、`ground`、`render` → [interpolate.js](../client/interpolate.js)、[hud.js](../client/hud.js) |
| 瀏覽器單局 | [worker.js](../client/worker.js) → [core.js](../client/core.js) → [sim-web](../sim-web/src/lib.rs) → [JSON 請求](../sim-core/src/api.rs) |
| 原生前台和觀戰 | [live.js](../client/live.js) → [gateway.py](../python/gateway.py) → [即時執行緒](../sim-host/src/live.rs) 或 [觀戰轉送](../python/multiplay.py) |
| Python 主機與通訊 | [rift.py](../python/rift.py) → [wire.rs](../sim-host/src/wire.rs) → [對局管理](../sim-core/src/host.rs)。參閱 [LSB 4.0 介面](../protocol/README.md) |
| 玩家輸入輸出 | [player_adapter/__init__.py](../player_adapter/__init__.py)。查 `_read`、`_hud`、`_pick`、`_resolve` 和 `PlayerAdapter.step` |

[回到引擎首頁](../README.md) · [遊戲數值設定](../content/README.md)
