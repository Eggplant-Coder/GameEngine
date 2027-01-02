# PlayerAdapter A003 與 Trusted Observation

`PlayerAdapter` 將本機 [Python Host](../python/rift.py) 的授權資料轉成玩家視角，並把操作與 2D 座標轉成 Rust 命令。先依 [Engine 建置說明](../README.md#從-git-建置) 打包，以下範例從 Engine 倉庫根目錄執行。

## 讀取與操作

```python
from player_adapter import PlayerAdapter
from python.rift import Host

with Host.published(threads=1) as host:
    world = host.create([7001], limit_ms=3_600_000)[0]
    player = PlayerAdapter(host, world, action_delay_ticks=1)
    blue = player.observe(seat=0)
    red = player.observe(seat=5)
    result = player.step({
        0: {"op": "Move", "point": [-300, 300]},
        5: {"op": "Learn", "slot": "Q"},
    })
    print(blue["tick"], red["tick"], result["tick"])  # 0 0 4
    print(player.observe(seat=5)["me"]["ranks"])
```

| 席位 | 上路 | 打野 | 中路 | 下路 | 輔助 |
|---|---:|---:|---:|---:|---:|
| 藍方 | 0 | 1 | 2 | 3 | 4 |
| 紅方 | 5 | 6 | 7 | 8 | 9 |

- `observe(seat=i)` 每次指定一席，只回傳自己的完整 `me`。隊友的大絕就緒燈在 `scoreboard["ally"][role]["ultimate_ready"]`。觀測不推進時間。
- `step(actions, ticks=4, observe=ALL)` 一次送出所有新操作，推進 1～3,600 Tick。每席只收一個操作，省略和 `Hold` 都不送指令。`{}` 可直接空推。
- 在 T 用目前可見的位置選人。指定性操作和施法需要當前隊伍快取，第一次可先呼叫 `observe`。Rust 儲存已選好的對象，在執行時重查合法性。目標消失時不會自動選另一個。
- 延遲在初始化時固定，預設 1 Tick，範圍為 0 到 `host.info["max_future_ticks"]`。T 送單後，推進 1 Tick 只會完成 T，預設命令在執行 T+1 時處理。若超過遊戲時限就略過。
- 每 Tick 固定 33 ms，遊戲秒數為 `world.tick * host.tick_ms / 1000`，本步秒數為 `result["advanced_ticks"] * host.tick_ms / 1000`。

## 多局與快取

```python
from player_adapter import PlayerAdapter, ALL, BLUE, RED, NONE
from python.rift import Host

with Host.published(threads=4) as host:
    worlds = host.create(range(32))
    adapter = PlayerAdapter(host, worlds)
    views = adapter.observe(seat=0)
    actions = [{} for _ in worlds]
    actions[0] = {0: {"op": "Move", "point": [100, 200]}}
    actions[1] = {6: {"op": "Stop"}}
    results = adapter.step(actions)
    red = adapter.observe(seat=5)
    assert len(views) == len(results) == len(red) == 32
```

單一 World 回傳一份字典。傳入清單則操作、結果和觀測都是等長、固定順序的清單，即使只有一局也一樣。每個結果包含 `tick`、`advanced_ticks`、`terminated`、`truncated`、`winner`（`"Blue"`、`"Red"` 或 `None`）、`skipped`、`status`。`status=0` 表示該局步進成功，技能仍可能因 CD、失去視野等原因失敗。若只有部分局失敗，請勿重送已前進的局。

剛結束時保留實際推進量，`skipped=False`。下一步起固定留在原位，`advanced_ticks=0`、`skipped=True`，該局輸入會被忽略。全部結束就不送 Step 請求。需要新一批時明確建立新局。

第一次讀取預設一次取得兩隊資料。`step` 預設預取 `ALL`，當刻的席位共用這份回覆。可改用 `BLUE` 或 `RED`，另一方等到實際讀取才補取。`NONE` 只回報狀態，下次觀測再取新資料。末幀仍可在釋放 World 前讀取。

## 一次取得多局矩陣

`Host()` 與 `Host.published()` 預設使用 12 條執行緒，手動指定的 `threads` 優先。`PlayerAdapter.observe_raw()` 支援單一 World 或固定順序的清單。即使只有一局，矩陣也保留第一個維度。下例以同一個批次讀取藍上、紅上和第一局紅方可見的非英雄單位。

```python
from player_adapter import PlayerAdapter, SelfF, HeroF
from python.rift import Host

with Host.published() as host:
    adapter = PlayerAdapter(host, host.create(range(7001, 7033)))
    obs = adapter.observe_raw()
    assert obs.layout == "trusted_v2"
    top_hp = obs.self_state[:, 0::5, SelfF.HP]      # [32, 2]
    enemy_top = obs.heroes[0, 1, 5]                 # 紅方眼中的藍上
    if enemy_top[HeroF.VISIBLE]:
        print(enemy_top[HeroF.HP])
    start, count = obs.units_start[0,1], obs.units_count[0,1]
    red_visible = obs.units[start:start+count]       # [count, 12]
    results = adapter.step([{} for _ in range(32)], ticks=4)
    following = adapter.observe_raw()                # ALL 已預取，不再送請求
    assert following.tick[0] == results[0]["tick"]
```

| 唯讀欄位 | 形狀 | 取用規則 |
| --- | --- | --- |
| `heroes` | `[W,2,10,36]` | 本隊五席在前，敵隊五席在後，各依下、上、野、中、輔排序。座標不鏡射。有效隊伍的 `current` 可由同隊或 `VISIBLE` 推得 |
| `ally_r_ready` | `[W,2,5]` | 只公開隊友 R 是否可重施或就緒，本人用 `skills` |
| `units`、`projectiles`、`areas` | `[U,12]`、`[J,7]`、`[A,4]` | 分別搭配 `*_start` 與 `*_count` 的 `[W,2]` 切片。存活非英雄才進 `units`。同一動態物件的附加欄位和數值共用列索引 |
| `self_state`、`skills`、`inventory` | `[W,10,28]`、`[W,10,4,2]`、`[W,10,6,2]` | 絕對席位 0–9。等級、裝備、CD 秒數和本人倒數 |
| `summoners`、`attack_target`、`attack_target_mask` | `[W,10,2,4]`、`[W,10,8]`、`[W,10]` | 攻擊優先取前搖鎖定目標，必須為當前可見且可指定的存活單位 |
| `meta` | 依表而定 | 可信任程式用於選取、回放與計分。保留精確時間、XP、物件識別、命令收據與事件。不可直接傳給模型 |

欄號可匯入 `SelfF`、`HeroF`、`UnitF`、`ProjectileF`、`AreaF`、`SkillF`、`ItemF`、`SummonerF`、`TargetF`。`CATEGORY_NAMES` 可查各分類，索引 0 代表未提供。隊伍為 1 友、2 敵、3 中立。敵方 `VISIBLE=0` 且 `AGE_SECONDS>=0` 才有歷史。從未看見時年齡為 −1，隱藏的歷史資料不能用來指定目標。舊字典保持公開排序，新矩陣保留引擎原序。特徵、遮罩與標籤應一起重排，不沿用舊資料列號。

先檢查 `valid`、`status`、`done` 和 `active_world_indices`。終局保留末幀，後續跳過時不會再送事件。部分失敗局保持原索引且標成無效。外部 Step、重置、交接及釋放會讓舊視圖失去送單資格。手上已取得的觀測仍然可讀。

需要連續計分時使用 `ALL`，檢查 `event_valid[W,2]`、`dropped` 和 `overflow`。若要在 `BLUE`、`RED` 或 `NONE` 後呼叫 `observe_raw()`，Adapter 會補讀缺隊的狀態。補讀不補發事件。封包超限僅拆分讀取，已推進的局不能重送命令。相容視圖與二進位格式見 [協定](../protocol/README.md)。

## V7 公開資訊與遷移

A003 使用 `trusted_v2` 和 `observe_raw_trusted_v2`，只搭配 LSB 5.0。讀取前核對能力與布局，禁止把舊 33 欄張量直接補零或換標籤。原始操作、Self 及非英雄物件的欄序不變。

| HeroF | 意義 |
| --- | --- |
| 0–27 | `CHAMPION`、`TEAM` 從 Tick 0 公開。角色分路由相對列索引對 5 取餘數決定，順序為 top、jungle、mid、bot、support。`observe(seat=...)` 的 `scoreboard[ally/enemy][role].champion` 提供相同陣容。位置、生命、魔力、裝備和施法依視野或最後可見畫面提供。開局得知身分不建立 Last Seen 或點擊目標。 |
| 28–31 | `KILLS, DEATHS, ASSISTS, CS`。公開人頭即時更新已知 KDA，不帶出霧中的 CS、裝備或位置 |
| 32–33 | `DEAD, RESPAWN_SECONDS`。已知死亡及向上取整的倒數。倒數到期不會刷新歷史位置 |
| 34–35 | `VISIBLE, AGE_SECONDS`。年齡只反映畫面，不因公告刷新。己方年齡固定為 0，死亡時可見旗標為 0 |

`obs.team_kills[w]` 固定為藍、紅比分，`obs.winner[w]` 沿用結果碼。`obs.kill_feed[w, :obs.kill_feed_count[w]]` 是同一局共用的近期公告。每筆有 `killer_seat`、`victim_seat`、`assist_mask` 和 `age_seconds`，座位從 0 起算。第 s 位為 1 代表絕對席位 s 得到助攻。對齊英雄列時先解出各席，再用 `(s + 5 * side) % 10` 轉換。

`observe(seat=i)` 的 `team_kills` 為己方、敵方。`kill_feed` 直接提供相對的 `killer_row`、`victim_row`、`assist_rows` 及 `age_seconds`。`scoreboard` 每列另含等級、KDA、CS、可見性、畫面年齡和已知死亡倒數。即使敵方助攻者未現身，也只更新其已知助攻數。隱藏的普通野怪處決不向敵方更新。目擊的處決與史詩野怪處決會顯示死亡與倒數，無擊殺者就不增加隊伍比分或寫入人頭公告。

公告保留 5 秒，最多 10 筆，同一筆會跨次觀測出現。一次性計分讀取 `obs.meta.deaths` 對應的事件，不能用公告列數累加。[傳輸格式](../protocol/README.md) 說明去重與缺口處理。

## 從舊接口遷移

如果將倉庫放在工作區的 `engine/` 下，並從工作區根目錄執行，請使用同一個套件前綴。

```python
from engine.player_adapter import PlayerAdapter
from engine.python.rift import Host
```

| 舊呼叫 | V2 呼叫 |
|---|---|
| `PlayerAdapter(host, world, seat=1)` | `p = PlayerAdapter(host, world)`，讀取時用 `p.observe(seat=1)` |
| `MirrorAdapter` 分開讀兩隊 | 同一個 `p` 依序呼叫 `p.observe(seat=1)` 與 `p.observe(seat=6)` |
| `match.step(blue, red)` | 兩位上路各有一筆操作時用 `p.step({0: blue_action, 5: red_action})` |
| 從 Step 回傳值取 HUD | `result = p.step(actions)` 後讀 `p.observe(seat=i)["me"]` |
| `host.step_decision(worlds, commands, mask=..., required=...)` | 直接使用原始 Host 的呼叫端改用 `host.step_ticks(worlds, 4, commands, mask=...)` |
| 以 `advanced / 60` 計算秒數 | `result["advanced_ticks"] * host.tick_ms / 1000`。Host 原始欄位仍為 `batch.results[i]["advanced"]` |

直接使用 Host 的程式用 `world.command(..., tick=world.tick + 1)` 指定執行刻度。省略 `tick` 時會排在目前可執行的刻度。PlayerAdapter 已負責加上延遲，操作字典不接受額外的 `tick`。

## 動作格式

`point` 是世界平面座標 `[x, y]`，各軸範圍為 -7425 到 7425。右鍵、指定技和重擊使用當前可見單位的 2D 選取圓，含邊界。多個合格目標重疊時，優先選離點擊座標最近的中心。沒有額外吸附、隨機偏移或 3D 投影。

Adapter 透過 Host 從 `play/player-data.json` 讀取 `selection_radius`。這張表與 Chrome 使用相同的來源資料，無須讀取前端 JS。近戰兵、遠程兵為 115，砲車 140，超級兵 145，防禦塔 130，英雄按角色設定。未設定的單位沿用觀測中的戰鬥半徑。這些距離以地圖單位計算，忽略選取高度。調整設定後須重新打包，開啟新 Host 才會讀到新資料。

公開契約為 A003。建立 World 前可查詢 `PlayerAdapter.API_VERSION` 與 `PlayerAdapter.CAPABILITIES`。`Host.published()` 會檢查 LSB 5.0、執行檔與玩家資料表，並將配套資料保留至 Host 關閉。用 `host.release_version` 取得 R、A、B 整數，用 `host.rules_fingerprint` 取得規則指紋。既有的 `host.release(world)` 仍用來釋放對局。

| op | 其他欄位 | 行為 |
| --- | --- | --- |
| RightClick | point | 點中可攻擊單位就指定攻擊，射程外會追擊。其餘地方為移動 |
| AttackMove | point | 原樣送入引擎，由引擎依普攻範圍與座標選敵 |
| Move | point | 純移動 |
| Q、W、E、R | point | 按所選英雄的技能設定篩選。敵方指定技未點中就 Hold，友方英雄護盾依 GUI 規則可回退到自己。方向技可瞄準空地 |
| D、F | point | 打野使用重擊、閃現，其他席位使用閃現、治癒 |
| Ward、Flash、Heal、Smite | point | 直接使用對應操作，重擊未點中時 Hold |
| Hold、Stop、Recall | 無 | 維持原指令、停止或回城 |
| Learn | slot | Q、W、E 或 R |
| Buy | item | 裝備編號 |
| Sell、UseItem | slot | 背包位置 0 到 5，UseItem 可另外提供 point |

直接傳入 Attack、目標 ID、世代、席位或多餘欄位會被拒絕，不推進模擬。合法動作送入 Rust 後仍會檢查視野、存活、距離及資源。

## 觀測欄位

觀測包含 tick、己方受控英雄的 HUD 資訊、隊伍視野內的單位、飛行物、區域效果、勝負與截斷狀態。雙方關係以 ally、enemy、neutral 表示。這是全隊可見的世界座標資料，沒有按攝影機裁切。模型拿到獨立的 Python 資料，不含實體 ID、generation、敵方鎖定目標、隱藏單位的即時狀態、指令回執或內部事件。裝備編號屬於商店資料。

| 個人欄位 | 內容 |
| --- | --- |
| `ad`、`bonus_ad`、`ap`、`armor`、`mr`、`crit` | 物攻、額外物攻、魔攻、物防、魔防、暴擊 |
| `attack_speed`、`attack_range`、`ms` | 每秒普攻次數、射程、當下跑速 |
| `xp_percent` | 當級經驗條進度，範圍 0 到 100，滿級為 100 |
| `kills`、`deaths`、`assists`、`cs` | 擊殺、死亡、助攻、補兵 |
| `summoners` | D 和 F 各有技能名稱及冷卻剩餘秒數，重擊另附 charges |
| `cooldowns`、`item_cooldowns`、`ward_cooldown` | QWER、六格裝備、守衛的冷卻剩餘秒數 |
| `respawn_seconds`、`recall_seconds` | 復活、回城的剩餘秒數，未進行時為 0 |
| `attack_target` | 描述該英雄當前可見的普攻目標，包含類別、英雄或野怪名稱、位置、血量。沒有目標時為 null |

`attack_target.source` 為 `windup` 時代表普攻正在前搖，為 `order` 時代表有指定攻擊指令，可能仍在追擊或等待下一次普攻。前搖優先。AttackMove 在兩次普攻之間可能沒有鎖定目標。這項資料不能用來直接指定目標。

`obs["last_seen"]` 列出離開視野的敵人，保留位置、生命與上限、資源與上限、護盾、等級、裝備、英雄、最後可見施法提示及 `age_seconds`。Rust 每 33 ms 更新一次記憶，可能記下兩次觀測之間的接觸。舊位置不參與選取。

### 當前畫面的施法與飛行物

每個可見英雄的 `cast_pose` 表示這次取樣看見的施法動作，沒有動作時為 `None`。它不含開始刻度、結束刻度、進度、指定目標或游標位置。英雄消失時，`last_seen` 的 `last_cast_pose` 保存當時姿勢，不會視為當前施法。一般普攻不會新增施法提示。

```json
{"slot":"E","indicator":{"shape":"cone","direction":[-0.8,0.6],"radius":535,"angle_deg":50}}
```

`slot` 是技能鍵。只有 GUI 在戰場上畫出範圍時才有 `indicator`，其餘為 `None`。原點取該英雄當下的 `x`、`y`。區域參數由技能資料表讀取。

| 例子 | 畫面形狀 | 可見資訊 |
| --- | --- | --- |
| 達瑞斯 Q | `ring` | 隨英雄移動，內圈半徑 240，外圈半徑 460 |
| 達瑞斯 E | `cone` | 朝向、半徑 535、完整夾角 50 度 |
| 拉克絲 R | `line` | 朝向、長度 3400、全寬 200 |
| 拉克絲 Q、艾希 W | 無地面範圍 | 施法動作期間只有技能鍵，出手後觀察可見飛行物 |

- `projectiles` 每個飛行物一筆，含 `kind`、`team`、`x`、`y`、`dx`、`dy`、`speed`。方向是飛行方向。拉克絲 Q、W、E 在飛行中屬於 `Spell`，不附施法者或技能鍵。艾希 W 屬於 `Volley`，每支箭獨立列出。
- `areas` 提供區域中心、半徑和陣營。例如拉克絲 E 的光球抵達後，留在地面的有效範圍會出現在這裡。

觀測只取當下狀態。飛行物若在兩次觀測間產生並消失，模型可能看不到。拉克絲 R 在施法期間有直線提示，釋放時直接結算，不會生成飛行物。

### TAB 裝備

單席、全隊與對練觀測都有十個固定位置。先依 `ally`、`enemy` 分隊，再用 `top`、`jungle`、`mid`、`bot`、`support` 查詢。每個位置包含 `champion`、`items` 和 `current`。裝備 ID 可直接對照商店。當前可見的英雄在 `units` 裡也有 `items`。

```python
bot = obs["scoreboard"]["enemy"]["bot"]
print(bot["champion"], bot["items"], bot["current"])
```

- `items` 固定六格，0 代表空格。尚未觀測到裝備時預設為 `[0, 0, 0, 0, 0, 0]`。
- `current=True` 表示本次觀測已更新裝備。`current=False` 時保留最後觀測到的裝備。
- Rust 引擎每個 Tick 更新裝備記憶。即使兩次讀取之間只出現一個 Tick，也能保留當時的裝備。敵人死亡或 Adapter 重新連接時紀錄保留，重置對局時清除。

### 資料與控制權

模型可使用相應角色的公開字典，或由受信任程式按相同授權取出的特徵。`Host`、`World`、原始 `Batch` 和 Adapter 都由可信任的協調程式保管。若外部程式重置對局、推進遊戲或轉交控制權，送出下一組動作前請重新讀取觀測。
