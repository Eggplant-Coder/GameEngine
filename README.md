# 峽谷對戰

這是 Windows 本機的 5v5 模擬器。對局由 Rust 執行，原生主機和瀏覽器使用同一份規則與資料。地圖、角色模型、圖示、動作和既有控制器來自專案中提供的 Web-LOL。玩法資料使用英文版 [League of Legends Wiki](https://wiki.leagueoflegends.com/en-us/Ashe) 的召喚峽谷條目。

[第一版驗收報告](reports/ACCEPTANCE.md) · [測試方法和重跑命令](reports/PROTOCOL.md) · [數值與玩法差異](content/README.md)

## 直接玩

| 入口 | 執行內容 |
| --- | --- |
| [啟動峽谷對戰.cmd](../啟動峽谷對戰.cmd) | 在獨立瀏覽器設定檔開啟單局，保留 GPU 加速，關閉此次 Chromium 程序的 DirectComposition。關閉視窗即結束。 |
| [峽谷對戰.html](../峽谷對戰.html) | 直接在本機開啟 5v5 選角。需要 WebGL 2、S3TC、WASM 和 Worker。首次載入會預熱模型與地圖。 |
| [前台對戰與20場背景.cmd](../前台對戰與20場背景.cmd) | 一個原生程序執行 21 場。一席用鍵鼠，其他九席沿用提供的控制器。背景 20 場使用固定指令做負載。 |
| [觀戰32場.cmd](../觀戰32場.cmd) | 同一程序執行 32 場，在左下角切換觀戰場次。可用 Tab 切換觀察席，保留所選隊伍的視野限制。 |
| [引擎數值.html](../引擎數值.html) | 查詢英雄、分級技能、裝備配方、野怪和建築的數值與來源。 |
| [上路對練.html](../上路對練.html) | 舊 1v1 入口，獨立保留。 |

建議從專用啟動器開始。直接開 HTML 的成績會受瀏覽器合成設定影響。三次全新設定檔的測量中，專用設定的出生點中位數為 60 FPS，瀏覽器預設設定約為 56 FPS。測量條件和初測偶發長幀已列在驗收報告。

多開啟動器會先比對發行版的執行檔、規則和協議，使用 `engine/play/sim-host.exe`。整個專案請維持原有相對路徑。直接開 HTML 會從 `engine/play`、`engine/client` 與 `practice` 讀取本機檔案。原生多開另需專案現有的 `.cuda` Python、NumPy 與 psutil。執行模擬不需要編譯器、網路、CUDA 或模型權重。

| 操作 | 鍵鼠 |
| --- | --- |
| 移動、指定普攻 | 右鍵點地或敵人。按住右鍵移動可更新目的地 |
| 攻擊移動、停止 | A 再按左鍵，S 停止 |
| 升級與施法 | Ctrl 加 Q、W、E、R。直接按技能鍵朝游標施放。指定技先把游標移到目標。Shift 加技能鍵預覽 |
| 蓄力、再施放 | 菲艾 Q 按住蓄力並放開。拉克絲 E、阿璃 R 等可再按一次 |
| 召喚師技能 | 一般為 D 閃現、F 治癒。打野為 D 重擊、F 閃現 |
| 守衛與道具 | 4 放置守衛或使用預示者之眼。1、2、3、5、6、7 使用背包欄位。P 購買與出售 |
| 鏡頭 | Y 切換鎖定，空白鍵回到英雄，中鍵拖曳。小地圖左鍵看位置、右鍵移動 |
| 回城、暫停、接手 | B 回城，Esc 開啟選單，按住 Tab 點選其他席位 |
| 儲存與載入 | 單局選單儲存 `.rift`，回選角頁後載入。回放可換視角和速度。版本不符時拒絕播放 |

## 原生主機與批次操作

從工作區根目錄執行以下 PowerShell 指令。第一行是 20 場、200 席的短範例。第二行跑 32 場無畫面 60 秒。第三行從第 6 席開始操作紅隊達瑞斯，並在背景推進 20 場。

```powershell
.\.cuda\Scripts\python.exe -B engine\python\example.py
.\.cuda\Scripts\python.exe -B engine\python\multiplay.py headless --worlds 32 --threads 4 --seconds 60
.\.cuda\Scripts\python.exe -B engine\python\multiplay.py play --worlds 20 --seat 6
```

每局每秒遊戲時間固定 60 刻。背景 `--rate` 只設定每秒牆鐘推進多少秒遊戲時間。預設 1.06，0 表示不限制加速。前台保持原速。32 場的 1,920 刻、256 決策步與 2,560 席位觀測分別是 32 × 60、32 × 8、32 × 8 × 10。

## 檔案位置

| 要做的事 | 從這裡開始 |
| --- | --- |
| 查閱或修改英雄、技能和裝備 | [內容編輯與已知差異](content/README.md) 和 [資料包版本](play/version.json) |
| 修改移動、視野、戰鬥或多方結算 | [World](sim-core/src/world.rs)、[視野](sim-core/src/sight.rs)、[戰鬥](sim-core/src/combat.rs)、[結算](sim-core/src/resolution.rs) |
| 多開、控制席位、取得觀測 | [單程序主機](sim-host/src/lib.rs)、[原生應用](play/sim-host.exe)、[Python 範例](python/example.py)、[批次介面](protocol/README.md) |
| 調整 WebGL、輸入或顯示 | [玩家介面](client/app.js)、[鏡頭和場景](client/view.js)、[WASM 工作執行緒](client/worker.js)、[原生連線](client/live.js) |
| 查閱正確性和效能 | [案例索引](reports/EVIDENCE.md)、[量測程序](reports/PROTOCOL.md)、[進度](../docs/engine/STATUS.md)、[原始目標](../GOAL.md) |

## 存檔與回放

單局按 Esc 暫停後儲存指令，從選角頁載入同版本的 `.rift`。可以先用 [短回放](reports/player-sample.rift) 看鍵鼠操作，或選 [7001 完整對局](reports/v3-dev/7001.rift)。透過 Tab 切換觀察席，左下角可以調速。混合多開的原生前台用 Esc 控制前台暫停，背景不受影響。原生的批次快照和錄製檔屬於主機管理 API，格式見[資料介面](protocol/README.md)。

## 建置

Git 儲存庫的根目錄是 `engine`。單獨複製這個儲存庫時，請保留上層工作區的下列檔案與相對位置。

- Rust 編譯會讀取 `../docs/engine/examples/ashe.ldb` 及 `../practice/web-lol-main/public/assets/maps/` 下的 `rift-nav.bin`、`rift-nav.json`。
- `run.ps1` 使用 `../.cuda/Scripts/python.exe` 和 `../tools/storage.py`。首次在新環境建置時，請先在 `engine` 目錄執行下列命令，填入腳本離線使用的 Cargo 快取。

  ```powershell
  $env:CARGO_HOME = Join-Path $PWD '.cargo-cache'
  cargo fetch --locked
  ```

- 完整發行還需要上層的 `practice/web-lol-main`、`practice/vendor` 及遊戲入口檔。Git 不追蹤 `play/`、`target/`、依賴快取及測試產物，驗收文件保留在 `reports/`。

只在修改引擎、資料或前端後才需要建置。用專案內的相對位置存取 Cargo 快取和已固定的 JavaScript 依賴。在工作區根目錄執行以下 PowerShell 命令。

```powershell
.\engine\run.ps1 check
.\engine\run.ps1 test
.\engine\run.ps1 release
```

`check` 檢查 Rust 格式、Clippy、前端語法與插值。`test` 執行一般測例。`release` 還會建置 Windows x64 和 WASM、核對原始模組、執行兩個長測和跨後端比較，再產生 `engine/play`。可以用 `.\.cuda\Scripts\python.exe -B engine\tools\verify_content.py` 離線核對目前的資料和檔案。
