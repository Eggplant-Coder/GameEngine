# 本機控制介面 LSB 4.0

LSB 4.0 用於原生 `sim-host pipe` 與 Python。兩端預設使用 12 條工作執行緒，可明確指定。瀏覽器單局仍用原本的 Worker 和 WASM，前台多開與觀戰仍透過本機 Gateway 取得單一玩家畫面。完整觀測只交給受信任的本機協調器。

## 4.0 數值矩陣與側表

`schema.json` 的 `sections` 是實際傳輸欄位，`compatibility` 是只在 Python 使用的舊記錄型別。Rust 建置會產生標籤、欄號及欄距，Python 從同一檔建立 `dtype` 和列舉。`observe`、`step_ticks` 與 `submit` 每次只回一批。取用 `batch.raw` 或 [PlayerAdapter.observe_raw()](../player_adapter/README.md) 可直接讀取唯讀矩陣。

| 原欄位 | 4.0 來源 |
| --- | --- |
| `results`、`events`、`receipts`、`ghosts` | 保持原有小端序、時間精度及順序。命令收據依結果中的 `command_count` 按局切片 |
| `seats` | `self_state` 提供位置、戰鬥數值和金錢。`meta_seats` 保留精確 Tick、XP、序號、遮罩、計分與目標。`skills`、`inventory`、`summoners`、`attack_target` 及其有效位元另供直接切片 |
| `teams` | `meta_teams` 的事件、龍與區段，加上每局一份的 `team_kills`，加上 `heroes` 還原的計分板、施法槽及 `ally_r_ready`。英雄矩陣採相對席位，舊表使用絕對席位 |
| `units` | `unit_values` 與 `meta_units` 依列對應。英雄另由 `heroes` 與 `meta_heroes` 取得。`inactive` 只保存舊 API 需要的非存活例外列。由 `ordinal` 還原混合順序，保留同分點選優先權。非英雄無英雄裝備、KDA、CS、英雄編號或席位 |
| `missiles`、`areas` | `shot_values`、`area_values` 各搭配同列的 `meta_projectiles`、`meta_areas`。保留來源、目標、投射物半徑與區域結束 Tick |

`unit_start/count` 對應舊混合表，`live_start/count` 對應存活非英雄。數值列和側表共用同一組偏移。選取時使用完整 ID 與 Generation。舊 `batch.seats`、`batch.teams`、`batch.units`、`batch.missiles`、`batch.areas` 在首次讀取時才建立。

Worker 依請求順序回收每局結果。協調執行緒算好起點後直接寫進最終 Buffer，管線送出成功才回收容量。`merge` 收錄 Worker、區間定位、容量準備、寫入的奈秒數以及目前容量、前次容量和超限旗標。`results.step_ns` 和 `encode_ns` 各自計算單一 World 的耗時，不能加總當整批牆鐘時間。

`mask=0` 的整批只傳結果、收據和 `merge`。若已步進才發現回覆超過上限，Host 保留真實結果與收據並將觀測遮罩歸零。低階呼叫會收到帶有 `.batch` 的 `ObservationOverflow`，只可拆分唯讀 Observe。Adapter 自動拆讀，`event_valid` 標明未返回的事件流。若管線中途斷線，進度可能未確認，不能直接重送。協定、schema 或規則不匹配必須改用相符套件。

## World Shared 和死亡事件

每個有觀測的 World 僅編碼一次 `team_kills`（兩個 u32）、`kill_feed_count`（u8）與 `kill_feed`（十個小端序 `<BBHf` 記錄）。Tick 與勝方沿用 results。公告只保留五秒內最近十次計分。單隊請求能看到相同公開公告，`NONE` 不傳觀測。

`events` 保持 56 bytes 和原始致命來源。`meta_teams.death_start/death_count` 指向 `meta_deaths` 稀疏表，Python 用 `raw.meta.deaths`。每筆 `<IQBBH` 包含本批全局 `event_row`、本局 `death_id`、擊殺席、死亡席、助攻遮罩。無英雄擊殺時，擊殺席為 255。兩隊可能各收到同一死亡，計分以對局實例與 `death_id` 為鍵，並先檢查 `event_valid`、`status`、`dropped` 和 `overflow`。不得把識別碼當作玩家特徵。世界重置或分支必須分開處理。

Death 的死亡前視野、事件順序及 ReplayDigest v2 投影保持不變。LS14 增加結算歸屬、已知死亡、完整畫面和公開人頭窗口。舊 R006 的 .rift 與 LRP3 用原操作和指紋重播，重新建構公開記憶。新舊 LSB 與 HeroF 布局不混搭。

## 歷史格式

2.2 在 `champions` 依序新增 Nasus（10）、Amumu（11）、Kassadin（12）、Blitzcrank（13）、Veigar（14）。舊 ID、每局十席及表格寬度維持原樣。Host 和 Python 必須使用相同協定版本與 schema 摘要。

2.1 在事件表尾端加入 `Channel`（26）和 `ChannelComplete`（27），兩者均以 detail 表示技能槽。原有 0 至 25 的編號與每筆 56 bytes 的長度維持不變。引導與蓄力開啟時發出 `Channel`，普通引導成功才發出 `ChannelComplete`，蓄力實際釋放仍使用 `Release`。主機與讀取端須共用同版 schema。

[Python 程式庫](../python/rift.py) 透過本機二進位管線呼叫 Rust 主機，使用 NumPy 接收資料。從 [引擎建置指南](../README.md#從-git-建置) 安裝執行環境。

## 時鐘與授權範圍

`Host.published(threads=4)` 固定使用 `engine/play` 下的已驗證執行檔。開發時可用 `Host(threads=4)` 優先讀取 `target/release` 的建置結果。一個 `Host` 擁有一個 Rust `sim-host pipe` 程序，建立時指定 1 到 64 條背景工作執行緒。最多登錄 256 個 World。這是通訊上限，實際可同時運行的場數取決於硬體和對局負載。主機的管理管線能重設對局及造訪任一席位，只給受信任的本機協調程式使用。若有其他控制程序，由協調程式分派指定席位的觀測與令牌。請勿將整條管線或管理員存檔介面開放給遠端。

- 藍隊使用 0 至 4，紅隊使用 5 至 9。依序為下路、上路、打野、中路、輔助。
- `host.tick_ms` 為 33。`world.tick` 是下一個待執行刻度。`step_ticks(worlds, 4)` 從 0 開始依序執行 0、1、2、3，回傳時停在 4。單次可推進 1 至 3,600 刻，終局提早停止。`results["advanced"]` 是每局實際推進量。
- `host.create([7001], limit_ms=3_600_000)` 預設一小時，換算成 109,091 刻。時間上限向上取整。`host.ticks_for_ms(500)` 會得到 16。
- `World.command` 建立含當前 matchId、generation、控制權 epoch、應用 tick 和遞增 seq 的指令。可預排最多 3,600 刻，每局最多 4,096 筆等待中的指令。先檢查身分與時序，執行時再驗證技能、資源、距離和目標。收件成功後仍可能在執行刻度發出 `Rejected` 事件。
- `transfer` 將舊席位令牌和它排隊中的操作撤銷。單局重置保留 matchId，更新 generation。分支與還原產生新的 matchId。請勿把某一局取得的 Python 指令物件拿給另一局。
- `mask` 是十席觀測遮罩。個人欄位只包含有請求的席位，未請求的列清零。每一隊的可見單位、飛彈、區域、最後位置、事件各有自己的區段。共享資料中的攻擊範圍 `in_range` 是絕對席位位元遮罩。
- 同一局的兩隊使用相同的 `(slot, generation)`。二進位欄位 `id` 代表 slot，任何關聯都必須比對完整的一對數字。重置或換局後丟棄舊參照。知道編號也不能指定視野外的敵人。原始觀測的欄位和排列可能透露槽位分配資訊，僅供可信任的控制程式使用。按玩家權限挑選特徵，保持數值、標籤與遮罩的列映射一致。
- 可省略任一席位，也可只送未來指令。`mask` 只選擇回傳資料。Step 中排給截止刻度或更晚的正常延遲指令會被略過。獨立的 `submit` 仍嚴格驗證期限。單局指令入列失敗時該局整批都不提交，其他局照常。發生 `BatchError` 時先看 `exc.batch.results["status"]`，避免成功的局重複推進。
- 事件先依視野過濾，再分配連續隊內序號。每隊保留最近 1,024 筆。每批 `first_event` 和 `next_event` 可檢查缺口。Python 端 `Batch.dropped` 回報落後太久而超過保留量的事件數。`observe` 不推進對局或消費 Python 的事件游標。
- 每份回覆都持有自己的不可變 bytes。NumPy 的唯讀檢視可跨下一次呼叫保留。請在消費完畢後釋放舊 Batch 的參照，特別是長時間多開。

## 常用呼叫

在倉庫的 `python/` 目錄執行下列範例。目標指令必須用同隊可見的 `id` 及 `generation`。

```python
from rift import Host

with Host.published(threads=1) as host:
    game = host.create([7001])[0]
    commands = [game.command(0, "Learn", slot="W"),
                game.command(0, "Move", point=(-3600, -470))]
    batch = host.step_ticks([game], 4, [commands], mask=1)
    own = batch.seats[0, 0]
    visible = batch.entities(0, 0)
    events = batch.since(0, 0)
    cast = game.command(0, "Cast", slot="W", point=(1000, -1100))
    result = host.step_ticks([game], 4, [[cast]], mask=1)
    print(game.tick, result.seats[0, 0]["mana"])
```

原生 `hello` 和 WebAssembly `describe` 都回傳 `catalog_size`（數值資料列總數）、`champions`（依協定 ID 排列的可玩英雄）、`roster`（預設十席）與 `seats`（固定 10）。`config.roster` 的線上格式仍為 10 個 u8，各欄為英雄 ID，沒有用席位數限制英雄 ID。只收錄數值的資料列不分配 ID。無效的 ID 或錯誤席位數會在建局前被拒絕。

| 操作 | 傳入 | 傳回 |
| --- | --- | --- |
| `create` | 種子清單、可選十人陣容與時限 | World 物件清單 |
| `submit`、`step_ticks` | World 清單、等長指令清單、觀測遮罩 | 批次結果、逐筆收件、席位和可見資料 |
| `observe` | World 清單、遮罩 | 唯讀 Batch |
| `render` | 一局、一席、事件游標 | 單一畫面快照，供本機觀戰 |
| `pause`、`transfer`、`reset`、`release` | 一局及控制參數 | 原局暫停、更新 epoch、重建或釋放 |
| `snapshot`、`restore`、`fork` | 受信任的主機狀態 | 快照 bytes 或新分支 |
| `digest`、`inspect` | 一局 | 全戰鬥 SHA-256 或受信任的用量統計 |
| `record`、`tape`、`replay` | 全新對局啟動錄製，匯出或重播 | LRP3 二進位回放和截止狀態校驗 |
| `foreground`、`detach` | 一局 | 獨立 33 ms / Tick 本機控制通道。交還時取得狀態雜湊與統計 |

座標使用 Web-LOL 置中平面，地圖寬高各 14,850。X 向右、Y 向下，中心為 (0, 0)。命令使用 f64。批次顯示欄位使用 f32，權威狀態和重播保留 f64。不要將顯示位置寫回物理狀態。

## 封包

### 普攻與尾刀事件

| 事件 | 時機 | 用途 |
| --- | --- | --- |
| `Basic` | 普攻前搖開始 | 起手動畫。這時還可能取消普攻 |
| `BasicRelease` | 英雄普攻完成前搖 | 出手音效。遠程彈道可繼續飛行，近戰在同刻進入結算 |
| `Hit` | 傷害結算 | 判讀實際傷害。遠程普攻的目標可能在命中前死亡 |
| `LastHit` | 英雄取得兵線小兵的補兵歸屬 | 只發給獲獎一方，`source` 是獲獎者，`value` 是金額。金錢統計仍使用 `Gold`，不可重複加總 |

### 隊伍觀測

舊版相容視圖 `batch.teams` 仍是每列 404 bytes，由 4.0 數值與側表按需還原。每隊的 `tab_champions` 從 Tick 0 起依絕對席位公開十位英雄的類型。身分來自本局陣容，視野與歷史畫面仍由各隊獨立判定。`tab_items` 依絕對席位排列十組六格 u16 裝備編號，0 表示空格。Python 用 `batch.teams[row, seat // 5]["tab_items"].reshape(10, 6)` 讀取。WASM 與原生前台的對應欄位為 `frame.tab[i].items`。

每隊的 `cast_slot` 有 10 個 u32，按絕對席位排列。0 表示未見施法動作，1 至 4 對應 QWER。`cast_facing` 有 20 個 f32，每席一組 x、y 朝向，無方向或不可見時為零。這兩欄取自隊伍當前畫面中的 `cast_pose`，不帶時間。前端與 Adapter 共用 [abilities.json](../content/abilities.json) 的 `indicator` 顯示設定。

`units.casting` 反映引擎的 CastState，原始資料用 0 至 3 表示 QWER，未施法用 u32 最大值。達瑞斯 Q 允許移動，會有 `cast_pose` 而無阻擋移動的 CastState。請勿將管理管線的原始 `casting`、`release` 或施法計時直接提供給模型。

`ally_ultimate_ready` 是 u32 遮罩，位元 i 表示己方席位 i 已學習 R 且冷卻完成，包含可再次施放的狀態。敵方位元固定為零。這個燈號不檢查魔力、控制效果或目標。前台只顯示隊友的燈號。可信任協調端若請求多席資料，須依觀看角色分開傳遞個人冷卻資訊。

己方和可見敵人使用目前裝備。敵人離開視野時保留最後一次被己方看見的裝備，尚未看見時六格皆為 0。Rust 在每個 Tick 結束時更新，讀取觀測不改變紀錄。迷霧中的死亡與復活均不更新或清除最後已知位置和裝備，重置對局才清除記憶。

[機器可讀格式](schema.json) 列出操作碼、各欄順序、步幅、遮罩及列舉。均採小端序，沒有額外對齊填補。讀寫參考 [Rust 解碼](../sim-host/src/wire.rs)和[分隊編碼](../sim-host/src/encode.rs)。

固定 96 bytes 標頭依序為 `LSB4`、兩個 u16 版本、32 bytes 格式 SHA-256、32 bytes 規則 SHA-256、u64 請求編號、u32 payload 長度、u32 局數、u16 操作、u16 區段數、u32 狀態。首包 hello 可用全零雜湊。上限 64 MiB。超過上限會回錯後關閉串流，避免依不可信長度配置。其他可界定大小的錯誤封包會回傳代碼。

每個區段目錄占 16 bytes，為四個 u32，依序是類型、相對 payload 起點的 byte 位移、列數與每列 bytes。區段必須連續且不能重複。內容表中指向其他表的 start、count 則以列數計。不可用 0 表示未知實體，因為第一個英雄的 slot 就是 0。可選欄位使用 u32 最大值及 generation 0。

`tasks` 每列 44 bytes，格式 `<IIIIIIIQQ`。七個 u32 依序是 match_id、generation、當前 Tick、推進刻數、觀測遮罩、指令起始列與筆數，兩個 u64 是藍、紅事件游標。`results` 每列 56 bytes。握手回傳 `tick_ms` 與 `max_future_ticks`。

## 存檔與版本

- LDB17 是打包內容，收錄扁平技能規則、選填的首跳時間及區域跳數上限，支援未知普攻彈速、非魔力資源和射程成長。檔頭保留四位元組 `LDB\0` 及獨立的 u32 版本號。Rust 建置會驗證 JSON 並產生唯讀表。內容輸入、地形或核心規則更動後，舊雜湊可能失效。
- `LS14` 是受信任主機目前寫入的快照格式。72 bytes 標頭依序保存 magic、R（小端 u32）、32 bytes 規則指紋及 32 bytes 資料 SHA-256。本版保存效果的終止來源、獨立排程、執行階段及防重送所需的事件序號。載入時檢查格式、長度、規則、資料完整性和內部引用。校驗碼不能證明外部檔案來源。
- `LRP3` 是原生回放。標頭保存 magic、R、規則指紋、A、B、摘要版本、截止 Tick、32 bytes 摘要。後接對局設定和帶時間的指令，數字為小端。從全新對局錄製，保留送出與預定執行時間。錄製中禁止轉交席位。
- `.rift` V3 是離線 UI 的 JSON 操作紀錄。可用 `sim-host audit 1 FILE.rift` 驗證，或在選角畫面載入。新制回放須有相同 R 和規則指紋、支援的格式與摘要版本，並重現完整的指令時序、截止 Tick 和摘要。A、B 只供追蹤。
- LSB 4.0 的握手與觀測布局獨立於存檔格式演進。傳送快照與回放時只傳 bytes，內層格式另行核對。新套件只讀取 LS14，LS12 和 LS13 交由舊版配套讀取，回放使用 ReplayDigest v2。兩者均需相同 R 與規則指紋。舊版樣本保留在各自的發行目錄。`host.digest(w)` 是同建置除錯用，`host.recording_digest(w)` 則取出錄製中對局的 ReplayDigest v2，會匯出目前的整份錄製，適合在檢查點使用。

## 多席觀測與指令範例

下例在同一場把藍方下路、藍方輔助及紅方中路交給外部。送單和觀測範圍可分開指定。沒下新指令的席位會保留上一個長期命令。這個範例不會自動替其他席位決策。

```python
from rift import Host

seats = [0, 4, 8]
mask = sum(1 << i for i in seats)
with Host.published(threads=1) as h:
    game = h.create([7421])[0]
    inputs = [game.command(i, "Move", point=(0.0, 0.0)) for i in seats]
    frame = h.step_ticks([game], 4, [inputs], mask=mask)
    blue = frame.entities(0, 0)
    red = frame.entities(0, 8)
    print(game.tick, len(blue), len(red))
```

`mask` 是這批要讀的十席位元遮罩。管理端能同時取得兩隊資訊，分發時要按控制權拆開。讀同隊兩席的單位陣列會得到同一段隊伍資料。行動旗標與個人狀態按席位各自保存。未選席位的個人欄位為零，透過該席存取隊內區段會得到 `PermissionError`。空遮罩可只推進時間。
