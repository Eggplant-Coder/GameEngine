# 本機控制介面 LSB1

[Python 程式庫](../python/rift.py) 只依賴 Python 3.10 以上與 NumPy。量測及多開啟動器另用 psutil。可參考[十席操作範例](../python/example.py)和[失敗與重播測試](../python/test_batch.py)。

## 時鐘與授權範圍

`Host.published(threads=4)` 固定使用 `engine/play` 下的已驗證執行檔。開發時可用 `Host(threads=4)` 優先讀取 `target/release` 的建置結果。一個 `Host` 擁有一個 Rust `sim-host pipe` 程序，建立時指定 1 到 64 條背景工作執行緒。最多登錄 256 個 World。這是通訊上限，實際可承受場數看量測結果。主機的管理管線能重設對局及造訪任一席位，只給受信任的本機協調程式使用。若有其他控制程序，由協調程式分派指定席位的觀測與令牌。請勿將整條管線或管理員存檔介面開放給遠端。

- 藍隊使用 0 至 4，紅隊使用 5 至 9。依序為下路、上路、打野、中路、輔助。
- `World.tick` 是下一個待執行刻度。從 0 開始一次 `step_decision` 推進至 8、15、23、30、38、45、53、60。使用 `step_ticks` 時一次可指定 1 至 3,600 刻。
- `World.command` 建立含當前 matchId、generation、控制權 epoch、應用 tick 和遞增 seq 的指令。可預排最多 3,600 刻，每局最多 4,096 筆等待中的指令。先檢查身分與時序，執行時再驗證技能、資源、距離和目標。收件成功後仍可能在執行刻度發出 `Rejected` 事件。
- `transfer` 將舊席位令牌和它排隊中的操作撤銷。單局重置保留 matchId，更新 generation。分支與還原產生新的 matchId。請勿把某一局取得的 Python 指令物件拿給另一局。
- `mask` 是十席觀測遮罩。個人欄位只包含有請求的席位，未請求的列清零。每一隊的可見單位、飛彈、區域、最後位置、事件各有自己的區段。共享資料中的攻擊範圍 `in_range` 是絕對席位位元遮罩。隱藏單位不能由公開編號反查。動態物件使用每隊獨立的公開編號，不可跨隊重用。
- `required` 是必須送出當刻指令的席位遮罩。預設 0，適用非同步控制。嚴格同步用 `ALL`，無操作時傳 `Hold`。一局的入列驗證失敗時整局這一批都不提交，其他局照常。讀取 `BatchError.batch` 及其 `results['status']` 後只重試失敗的局。
- 事件先依視野過濾，再分配連續隊內序號。每隊保留最近 1,024 筆。每批 `first_event` 和 `next_event` 可檢查缺口。Python 端 `Batch.dropped` 回報落後太久而超過保留量的事件數。`observe` 不推進對局或消費 Python 的事件游標。
- 每份回覆都持有自己的不可變 bytes。NumPy 的唯讀檢視可跨下一次呼叫保留。請在消費完畢後釋放舊 Batch 的參照，特別是長時間多開。

## 常用呼叫

以下範例從 `engine/python` 引入模組。目標指令必須用同隊可見的 `id` 及 `generation`。

```python
from rift import Host

with Host(threads=4) as host:
    game = host.create([7001])[0]
    commands = [game.command(0, "Learn", slot="W"),
                game.command(0, "Move", point=(-3600, -470))]
    batch = host.step_ticks([game], 1, [commands], mask=1)
    own = batch.seats[0, 0]
    visible = batch.entities(0, 0)
    events = batch.since(0, 0)
    cast = game.command(0, "Cast", slot="W", point=(1000, -1100))
    host.submit([game], [[cast]])
    host.step_decision([game])
```

| 操作 | 傳入 | 傳回 |
| --- | --- | --- |
| `create` | 種子清單、可選十人陣容與時限 | World 物件清單 |
| `submit`、`step_ticks`、`step_decision` | World 清單、等長指令清單、觀測與必要輸入遮罩 | 批次結果、逐筆收件、席位和可見資料 |
| `observe` | World 清單、遮罩 | 唯讀 Batch |
| `render` | 一局、一席、事件游標 | 單一畫面快照，供本機觀戰 |
| `pause`、`transfer`、`reset`、`release` | 一局及控制參數 | 原局暫停、更新 epoch、重建或釋放 |
| `snapshot`、`restore`、`fork` | 受信任的主機狀態 | 快照 bytes 或新分支 |
| `digest`、`inspect` | 一局 | 全戰鬥 SHA-256 或受信任的用量統計 |
| `record`、`tape`、`replay` | 全新對局啟動錄製，匯出或重播 | LRP1 二進位回放和終局校驗 |
| `foreground`、`detach` | 一局 | 獨立 60 Hz 本機控制通道。交還時取得狀態雜湊與統計 |

座標使用 Web-LOL 置中平面，地圖寬高各 14,850。X 向右、Y 向下，中心為 (0, 0)。命令使用 f64。批次顯示欄位使用 f32，權威狀態和重播保留 f64。不要將顯示位置寫回物理狀態。

## 封包

[機器可讀格式](schema.json) 列出操作碼、各欄順序、步幅、遮罩及列舉。均採小端序，沒有額外對齊填補。讀寫參考 [Rust 解碼](../sim-host/src/wire.rs)和[分隊編碼](../sim-host/src/encode.rs)。

固定 96 bytes 標頭依序為 LSB1、兩個 u16 版本、32 bytes 格式 SHA-256、32 bytes 規則 SHA-256、u64 請求編號、u32 payload 長度、u32 局數、u16 操作、u16 區段數、u32 狀態。首包 hello 可用全零雜湊。上限 64 MiB。超過上限會回錯後關閉串流，避免依不可信長度配置。其他可界定大小的錯誤封包會回傳代碼。

每個區段目錄占 16 bytes，為四個 u32，依序是類型、相對 payload 起點的 byte 位移、列數與每列 bytes。區段必須連續且不能重複。內容表中指向其他表的 start、count 則以列數計。不可用 0 表示未知實體，因為第一個英雄的 slot 就是 0。可選欄位使用 u32 最大值及 generation 0。

## 存檔與版本

- LDB3 是打包內容，包含資料來源和版本。Rust 建置會驗證 JSON 並產生唯讀表。內容輸入、地形或核心規則更動後，舊雜湊可能失效。
- LSS1 是受信任主機的對局快照。驗證版本、長度、校驗碼和內部引用。校驗碼不能證明外部檔案來源。
- LRP1 是原生二進位輸入紀錄。從新對局開始，結束時檢查終局狀態。錄製中的席位轉交會被拒絕。
- `.rift` 是離線 UI 匯出的操作紀錄。可用 `sim-host audit 4 FILE.rift` 重播，或在選角畫面載入。控制器的輸出已經被記錄，不需要重新作決定。測試檔還包含逐 30 秒的狀態雜湊。

## 多席觀測與指令範例

下例在同一場把藍方下路、藍方輔助及紅方中路交給外部。三席的同步條件與觀測範圍可分開指定。沒下新指令的席位會保留上一個長期命令。這個範例不會自動替其他席位決策。

```python
from rift import Host

seats = [0, 4, 8]
mask = sum(1 << i for i in seats)
with Host(threads=4) as h:
    game = h.create([7421])[0]
    inputs = [game.command(i, "Move", point=(0.0, 0.0)) for i in seats]
    frame = h.step_decision([game], [inputs], mask=mask, required=mask)
    assert game.tick == 8 and len(frame.receipts) == 3
    blue = frame.entities(0, 0)
    red = frame.entities(0, 8)
    assert frame.dropped == 0
```

`mask` 代表這批要讀的席位，`required` 是必須在這批收到命令的席位。兩者都是十位元整數。管理端能同時取得兩隊資訊，分發時要按控制權拆開。讀同隊兩席的單位陣列會得到同一段隊伍資料。行動旗標與個人狀態按席位各自保存。未選席位的個人欄位為零，透過該席存取隊內區段會得到 `PermissionError`。空遮罩可只推進時間。

[permissions.py](../python/permissions.py) 枚舉全部 1,024 種組合，從同一刻的 10 席觀測建立基準，逐欄比對部分觀測、普攻範圍遮罩、事件、飛彈、區域與最後可見位置。另用每種必要輸入組合推進下一個決策窗口。

## 對照重播

可信任的測試工具可以在 JSON 診斷介面用 `trace` 於第 0 刻開始追蹤。這個動作不會改變戰鬥狀態。後續每次讀取取得累計刻度、接觸數、兩隊事件數及 SHA-256。每個刻度依次寫入刻度、帶長度的結算明細、兩隊事件數及依隊內序號排列的事件。摘要包括歸屬、來源、目標、反應鏈、吸收量、過量傷害、死亡與子刻度。若事件在讀取之前超出單刻保留量，驗證直接失敗。一般控制、觀測及畫面路徑不開這項追蹤。

在 `engine` 目錄執行以下診斷。第一個指令驗證刻意做出不同輸入時能否定位第一個欄位。第二個指令讓 Windows 原生與 WASM 讀取相同的短回放。也可以傳入兩份種子、規則相同的本機錄製檔進行診斷。

```powershell
..\.cuda\Scripts\python.exe -B tools\first_diff.py --self-test
..\.cuda\Scripts\python.exe -B tools\first_diff.py reports\player-sample.rift
```

跨版本的規則識別碼不同，不能直接載入舊存檔。只做版本演進檢查時，可用 [compare_runs.py](../tools/compare_runs.py) 核對相同控制來源和相同種子組的命令、命中摘要、終局刻度和勝方。
